use ms20_lab::{
    block_chain::{self, Group, InputStage, Measured, Measures, RunOptions},
    convergence, voice,
};
use plugin_kit_spice::{Ngspice, Plot};
use serde_json::json;

fn plot() -> Plot {
    let time = vec![0., 1e-12, 2e-12, 1e-6, 2e-6];
    let names = vec![
        "time".into(),
        "v(input)".into(),
        "v(vp)".into(),
        "v(vn)".into(),
        "v(raw)".into(),
    ];
    Plot {
        name: "native replay".into(),
        names,
        real: vec![
            time,
            vec![0., 1., 2., 3., 4.],
            vec![15.; 5],
            vec![-15.; 5],
            vec![18.; 5],
        ],
        complex: vec![],
    }
}
#[test]
fn replay_retains_every_native_knot_at_round_trip_precision_and_rejects_bad_input() {
    let p = plot();
    let source = block_chain::replay_native(&p, "input", 2e-6).expect("replay");
    let knots = source
        .lines()
        .filter_map(|s| s.strip_prefix("+ "))
        .filter(|s| *s != ")")
        .map(|s| {
            s.split_whitespace()
                .map(|v| v.parse::<f64>().expect("number"))
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    assert_eq!(knots.len(), 5);
    for (i, knot) in knots.iter().enumerate() {
        assert_eq!(knot.as_slice(), &[p.real[0][i], p.real[1][i]]);
    }
    for bad in 0..6 {
        let mut p = plot();
        match bad {
            0 => p.real[1][1] = f64::NAN,
            1 => {
                p.real[1].pop();
            }
            2 => p.names[1] = "missing".into(),
            3 => p.real[0][1] = 0.,
            4 => {
                for v in &mut p.real {
                    v.pop();
                }
            }
            _ => p.complex = vec![vec![(0., 0.); 5]],
        }
        assert!(
            block_chain::replay_native(&p, "input", 2e-6).is_err(),
            "mutation {bad}"
        );
    }
    assert!(block_chain::replay_native(&plot(), "input", f64::NAN).is_err());
}
#[test]
fn uniform_replay_integrates_irregular_native_traces_without_tiny_breakpoints() {
    let mut p = plot();
    p.real[1] = p.real[0].iter().map(|t| t * 1e6).collect();
    let points = block_chain::uniform_points(&p, "input", 2e-6, 8e6).expect("linear average");
    assert_eq!(points.len(), 17);
    for (i, (time, value)) in points.iter().enumerate() {
        assert!((*time - i as f64 / 8e6).abs() < 1e-20);
        let expected = match i {
            0 => 0.03125,
            16 => 1.96875,
            _ => i as f64 / 8.,
        };
        assert!((*value - expected).abs() < 1e-12);
    }
    p.real[1] = vec![0., 1., 0., 0., 0.];
    let points = block_chain::uniform_points(&p, "input", 2e-6, 8e6).expect("narrow pulse");
    assert!((points[0].1 * 62.5e-9 - 1e-12).abs() < 1e-25);
    assert!(points[1..].iter().all(|(_, v)| *v == 0.));
    let source = block_chain::replay_at(&p, "input", 2e-6, 8e6).expect("source");
    assert_eq!(
        source
            .lines()
            .filter(|l| l.starts_with("+ ") && *l != "+ )")
            .count(),
        17
    );
    for hz in [0., -1., f64::NAN, f64::INFINITY, 1e20] {
        assert!(block_chain::uniform_points(&p, "input", 2e-6, hz).is_err());
    }
    for bad in 0..4 {
        let mut bad_plot = p.clone();
        match bad {
            0 => bad_plot.real[1][1] = f64::NAN,
            1 => {
                bad_plot.real[1].pop();
            }
            2 => bad_plot.real[0][1] = 0.,
            _ => bad_plot.names[1] = "missing".into(),
        }
        assert!(block_chain::uniform_points(&bad_plot, "input", 2e-6, 8e6).is_err());
    }
}
#[test]
fn linear_base_current_and_actual_input_fixtures_keep_the_drawn_feedback_paths() {
    let setup = voice::Setup::default();
    let gm = block_chain::base_current_conductance(&setup).expect("base conductance");
    assert!((gm * 4.1921 - 55.15921052631579e-9).abs() < 1e-20);
    let model = block_chain::loads(Group::Control, &setup).expect("model");
    assert!(model.contains("g_load_exponential exp_control 0 vco1_cv 0"));
    let actual = block_chain::loads_with_stage(Group::Control, &setup, Some(InputStage::Pitch))
        .expect("actual pitch");
    assert!(
        actual.contains("q_vco1_q6_a")
            && actual.contains("x_vco1_ic3")
            && actual.contains("c_vco1_c5")
            && actual.contains("r_vco1_r28")
    );
    assert!(actual.contains("q_vco2_q7_a") && actual.contains("x_vco2_ic7"));
    assert!(!actual.contains("v_load_vco1_sum") && !actual.contains("g_load_exponential"));
    let actual =
        block_chain::loads_with_stage(Group::Control, &setup, Some(InputStage::FilterControl))
            .expect("cutoff amplifiers");
    assert!(
        actual.contains("x_hp_ic12_a")
            && actual.contains("r_hp_r93")
            && actual.contains("r_hp_r98")
            && actual.contains("x_lp_ic12_b")
    );
    let actual = block_chain::loads_with_stage(Group::Oscillators, &setup, Some(InputStage::Mixer))
        .expect("HP input");
    assert!(
        actual.contains("c_hp_c15")
            && actual.contains("q_hp_ic9_q3")
            && actual.contains("r_hp_r110")
            && actual.contains("c_hp_c25")
    );
    let actual = block_chain::loads_with_stage(Group::Filters, &setup, Some(InputStage::VcaSignal))
        .expect("VCA signal");
    assert!(
        actual.contains("q_vca_q19")
            && actual.contains("x_vca_ic11_b")
            && actual.contains("c_vca_c35")
            && actual.contains("r_vca_r42")
    );
    assert!(block_chain::loads_with_stage(Group::Output, &setup, Some(InputStage::Pitch)).is_err());
}
#[test]
fn groups_keep_reciprocal_connections_and_each_drawn_passive_load() {
    let mut sections = Group::ALL
        .into_iter()
        .flat_map(|g| g.sections().iter().copied())
        .collect::<Vec<_>>();
    sections.sort_by_key(|s| s.id());
    let mut expected = voice::SECTIONS.to_vec();
    expected.sort_by_key(|s| s.id());
    assert_eq!(sections, expected);
    let setup = voice::Setup::default();
    let control = block_chain::deck(Group::Control, &setup, 0.3, convergence::LADDER[1], &[])
        .expect("control");
    assert!(control.contains("v_note_key key_pressed 0 PWL(0 5 20m 5 20.01m 0"));
    assert!(control.contains("x_mvca_") && control.contains("r_eg1_r20"));
    assert!(
        control.contains("r_vco1_r25")
            && control.contains("r_vco2_r41")
            && control.contains("r_vco2_j24_normal")
    );
    assert!(!control.contains("q_vco1_q6_a") && !control.contains("j_vco1_q5"));
    assert!(!control.contains(".ic ") && !control.contains("uic"));
    let filters = block_chain::loads(Group::Filters, &setup).expect("load");
    assert!(
        filters.contains("r_vca_r123 lp_out vca_collector 6.2e3")
            && filters.contains("r_vca_r121 vca_collector 0 2.2e2")
    );
    let oscillators = block_chain::loads(Group::Oscillators, &setup).expect("load");
    assert!(
        oscillators.contains("r_hp_r100 mixed hp_atten 2e4")
            && oscillators.contains("r_hp_r104 hp_atten 0 4.7e1")
    );
    assert!(block_chain::deck(Group::Filters, &setup, 0.3, convergence::BASELINE, &[]).is_err());
}
#[test]
fn group_transient_gate_rejects_nan_short_missing_tool_coarse_and_wrong_rails() {
    let p = plot();
    assert!(voice::validate_nodes_with_step(&p, 2e-6, 1e-6, &["input"]).is_ok());
    for bad in 0..4 {
        let mut p = plot();
        match bad {
            0 => p.real[1][1] = f64::NAN,
            1 => {
                for v in &mut p.real {
                    v.pop();
                }
            }
            2 => p.real[2][1] = 14.,
            _ => p.real[0][2] = 1e-12,
        }
        assert!(voice::validate_nodes_with_step(&p, 2e-6, 1e-6, &["input"]).is_err());
    }
    assert!(voice::validate_nodes_with_step(&p, 2e-6, 0.1e-6, &["input"]).is_err());
    assert!(voice::validate_nodes_with_step(&p, 2e-6, 1e-6, &["missing"]).is_err());
    let dir = tempfile::tempdir().expect("cache");
    let ng = Ngspice {
        path: dir.path().join("missing"),
        version: plugin_kit_spice::REFERENCE.into(),
    };
    assert!(
        block_chain::run(
            &ng,
            Group::Control,
            &voice::Setup::default(),
            0.3,
            convergence::BASELINE,
            &[],
            dir.path()
        )
        .is_err()
    );
}
fn envelopes() -> serde_json::Value {
    convergence::ENVELOPE_NODES.into_iter().map(|node|(node.into(),json!({"attack_10_to_90_seconds":0.003,"decay_to_within_10_percent_of_sustain_seconds":null,"release_90_to_10_seconds":0.002}))).collect::<serde_json::Map<_,_>>().into()
}
fn measured(group: Group) -> Measured {
    let samples = (0..28800)
        .map(|i| {
            let a = std::f64::consts::TAU * 500. * i as f64 / 96000.;
            (1..=10)
                .map(|h| (h as f64 * a).sin() / h as f64)
                .sum::<f64>() as f32
        })
        .collect::<Vec<_>>();
    Measured {
        values: Measures {
            periods_seconds: if group == Group::Oscillators {
                vec![0.002; 2]
            } else {
                vec![]
            },
            envelopes: envelopes(),
            harmonics_db_volts: if group == Group::Control {
                None
            } else {
                Some(convergence::harmonics(&samples, 0.13, 500.).expect("harmonics"))
            },
            frequency_hz: if group == Group::Control {
                None
            } else {
                Some(500.)
            },
        },
        samples,
    }
}
#[test]
fn group_comparisons_enforce_every_d40_target_and_reject_nan_short_and_missing_measures() {
    let setup = convergence::Case::SingleVco.setup();
    for group in Group::ALL {
        let a = measured(group);
        assert!(
            block_chain::compare(&a, &a, group, &setup)
                .expect("self")
                .reference_pass
        );
        let mut b = a.clone();
        if group == Group::Control {
            b.values.envelopes["eg1_vco"]["attack_10_to_90_seconds"] = json!(0.003 * 1.002);
        } else {
            b.values.harmonics_db_volts.as_mut().expect("levels")[9] += 0.2;
        }
        assert!(
            !block_chain::compare(&a, &b, group, &setup)
                .expect("target")
                .reference_pass
        );
        b = a.clone();
        if group == Group::Control {
            b.values.envelopes = json!({});
        } else {
            b.samples.truncate(1000);
        }
        assert!(block_chain::compare(&a, &b, group, &setup).is_err());
    }
    let a = measured(Group::Oscillators);
    let mut b = a.clone();
    b.values.periods_seconds[1] *= 1.00006;
    assert!(
        !block_chain::compare(&a, &b, Group::Oscillators, &setup)
            .expect("pitch")
            .reference_pass
    );
    b = a.clone();
    b.values.periods_seconds[1] = f64::NAN;
    assert!(block_chain::compare(&a, &b, Group::Oscillators, &setup).is_err());
    b = a.clone();
    for s in &mut b.samples {
        *s *= 1.002;
    }
    assert!(
        !block_chain::compare(&a, &b, Group::Oscillators, &setup)
            .expect("residual")
            .reference_pass
    );
    b = a.clone();
    b.values.harmonics_db_volts.as_mut().expect("levels")[0] = f64::NAN;
    assert!(block_chain::compare(&a, &b, Group::Oscillators, &setup).is_err());
}
#[test]
fn provisional_d47_applies_only_to_vco_residuals_with_other_budgets_unchanged() {
    let setup = convergence::Case::SingleVco.setup();
    assert_eq!(block_chain::residual_target_db(Group::Control), -60.);
    for group in [Group::Oscillators, Group::Filters, Group::Output] {
        let a = measured(group);
        let mut b = a.clone();
        for sample in &mut b.samples {
            *sample *= 1.0015;
        }
        b.values.harmonics_db_volts =
            Some(convergence::harmonics(&b.samples, 0.13, 500.).expect("candidate harmonics"));
        let result = block_chain::compare(&a, &b, group, &setup).expect("D47 residual");
        let residual = result.residual_db.expect("audio residual");
        assert!(residual > -60. && residual <= -55.);
        assert_eq!(result.residual_limit_db, -55.);
        assert!(result.reference_pass);
        b.values.harmonics_db_volts.as_mut().expect("harmonics")[9] += 0.2;
        assert!(
            !block_chain::compare(&a, &b, group, &setup)
                .expect("unchanged harmonic budget")
                .reference_pass
        );
    }
}
// Runs ngspice through the Unix child CPU-limit wrapper.
#[cfg(unix)]
#[test]
fn native_chain_round_trip_cache_revalidates_tool_log_plot_and_hashes() {
    let Some(ng) = plugin_kit_spice::for_test("block chain native replay and cache") else {
        return;
    };
    let dir = tempfile::tempdir().expect("cache");
    let setup = voice::Setup::default();
    // A finite D28 prefix exercises the real groups, not a mocked runner.
    let duration = 0.002;
    let first = block_chain::chain(
        &ng,
        &setup,
        duration,
        [convergence::LADDER[1]; 4],
        dir.path(),
    )
    .unwrap_or_else(|e| panic!("{e}; {}", dir.path().display()));
    let separate = block_chain::deck_with(
        Group::Filters,
        &setup,
        duration,
        convergence::LADDER[1],
        &first[..2],
        RunOptions {
            replay_hz: 1_000_000.,
            control_replay_hz: Some(100_000.),
            ..Default::default()
        },
    )
    .expect("independent replay rates");
    for (node, count) in [("mixed", 2001), ("to_vcf", 201), ("eg2_vcf", 201)] {
        let start = separate.find(&format!("v_replay_{node} ")).expect("source");
        let source = separate[start..].split("+ )").next().expect("PWL");
        assert_eq!(
            source.lines().filter(|line| line.starts_with("+ ")).count(),
            count
        );
    }
    for run in &first {
        eprintln!(
            "uniform smoke {}: {} analysis CPU s, {} accepted",
            run.group.id(),
            run.record["statistics"]["Total analysis time (seconds)"],
            run.record["statistics"]["Accepted timepoints"]
        );
    }
    for stage in [
        InputStage::Pitch,
        InputStage::FilterControl,
        InputStage::Mixer,
        InputStage::VcaControl,
        InputStage::VcaSignal,
    ] {
        block_chain::run_with(
            &ng,
            stage.group(),
            &setup,
            duration,
            convergence::LADDER[1],
            &first,
            dir.path(),
            RunOptions {
                input_stage: Some(stage),
                ..Default::default()
            },
        )
        .expect("native attached input stage");
    }
    let second = block_chain::chain(
        &ng,
        &setup,
        duration,
        [convergence::LADDER[1]; 4],
        dir.path(),
    )
    .expect("cache read");
    for (a, b) in first.iter().zip(&second) {
        assert_eq!(a.plot.real, b.plot.real);
        assert_eq!(a.record["identity"], b.record["identity"]);
    }
    let work = &first[0].work;
    let recorded = work.join("complete.json");
    let loaded = block_chain::load_recorded(&ng, &recorded, dir.path()).expect("recorded source");
    assert_eq!(loaded.plot.real, first[0].plot.real);
    let missing = Ngspice {
        path: dir.path().join("missing"),
        version: ng.version.clone(),
    };
    assert!(block_chain::load_recorded(&missing, &recorded, dir.path()).is_err());
    let unlimited = block_chain::run_with(
        &ng,
        Group::Control,
        &setup,
        duration,
        convergence::LADDER[1],
        &[],
        &dir.path().join("inherited-limits"),
        RunOptions {
            cpu_limit_seconds: 0,
            ..Default::default()
        },
    )
    .expect("native run with inherited limits");
    assert_eq!(unlimited.plot.real, first[0].plot.real);
    assert_eq!(
        unlimited.record["identity"]["execution_cpu_limit_seconds"],
        0
    );
    let warm = block_chain::run_with(
        &ng,
        Group::Control,
        &setup,
        duration,
        convergence::LADDER[1],
        &[],
        dir.path(),
        RunOptions {
            cpu_limit_seconds: 0,
            ..Default::default()
        },
    )
    .expect("reuse complete bounded evidence");
    assert_eq!(warm.work, *work);
    std::fs::rename(&recorded, work.join("complete-backup.json")).expect("hide complete");
    let mut failed = first[0].record.clone();
    failed["status"] = json!("failed");
    failed["error"] = json!("controlled numerical failure");
    let failed_path = work.join("failed.json");
    std::fs::write(&failed_path, serde_json::to_vec(&failed).expect("failure"))
        .expect("write failure");
    assert!(
        block_chain::run_with(
            &ng,
            Group::Control,
            &setup,
            duration,
            convergence::LADDER[1],
            &[],
            dir.path(),
            RunOptions {
                cpu_limit_seconds: 0,
                ..Default::default()
            }
        )
        .expect_err("numerical failure remains blocked")
        .contains("controlled numerical failure")
    );
    failed["identified_execution_limit"] = json!(true);
    std::fs::write(
        &failed_path,
        serde_json::to_vec(&failed).expect("limit failure"),
    )
    .expect("write identified limit");
    let recovered = block_chain::run_with(
        &ng,
        Group::Control,
        &setup,
        duration,
        convergence::LADDER[1],
        &[],
        dir.path(),
        RunOptions {
            cpu_limit_seconds: 0,
            ..Default::default()
        },
    )
    .expect("identified execution limit can complete");
    assert_eq!(recovered.plot.real, first[0].plot.real);
    assert_ne!(recovered.work, *work);
    std::fs::rename(
        recovered.work.join("complete.json"),
        recovered.work.join("complete-backup.json"),
    )
    .expect("hide inherited completion");
    std::fs::write(recovered.work.join("terminated.json"), b"{}").expect("retain lead termination");
    assert!(
        block_chain::run_with(
            &ng,
            Group::Control,
            &setup,
            duration,
            convergence::LADDER[1],
            &[],
            dir.path(),
            RunOptions {
                cpu_limit_seconds: 0,
                ..Default::default()
            }
        )
        .expect_err("terminated replay remains blocked")
        .contains("lead-terminated")
    );
    std::fs::remove_file(recovered.work.join("terminated.json")).expect("restore termination");
    std::fs::rename(
        recovered.work.join("complete-backup.json"),
        recovered.work.join("complete.json"),
    )
    .expect("restore inherited completion");
    std::fs::remove_file(failed_path).expect("restore no failure");
    std::fs::rename(work.join("complete-backup.json"), &recorded).expect("restore complete");
    let path = work.join("circuit.cir");
    let original = std::fs::read(&path).expect("deck");
    std::fs::write(&path, b"changed").expect("corrupt");
    assert!(block_chain::load_recorded(&ng, &recorded, dir.path()).is_err());
    assert!(
        block_chain::chain(
            &ng,
            &setup,
            duration,
            [convergence::LADDER[1]; 4],
            dir.path()
        )
        .is_err()
    );
    std::fs::write(&path, &original).expect("restore");
    let path = work.join("ngspice.log");
    let original = std::fs::read(&path).expect("log");
    std::fs::write(&path, b"Error: corrupt cache").expect("corrupt");
    assert!(block_chain::load_recorded(&ng, &recorded, dir.path()).is_err());
    assert!(
        block_chain::chain(
            &ng,
            &setup,
            duration,
            [convergence::LADDER[1]; 4],
            dir.path()
        )
        .is_err()
    );
    std::fs::write(&path, &original).expect("restore");
    std::fs::write(work.join("plot0.raw"), b"short").expect("corrupt raw");
    assert!(block_chain::load_recorded(&ng, &recorded, dir.path()).is_err());
    assert!(
        block_chain::chain(
            &ng,
            &setup,
            duration,
            [convergence::LADDER[1]; 4],
            dir.path()
        )
        .is_err()
    );
}

#[test]
fn translated_group_readiness_matches_the_public_d28_gate_in_absolute_time() {
    let time = (0..=25000).map(|i| i as f64 * 4e-6).collect::<Vec<_>>();
    let mut names = vec!["time".into()];
    names.extend(voice::SAVED.iter().map(|n| format!("v({n})")));
    let mut real = vec![time.clone()];
    for node in voice::SAVED {
        real.push(
            time.iter()
                .map(|t| match *node {
                    "vp" => 15.,
                    "vn" => -15.,
                    "raw" => 18.,
                    "vco1_ramp" | "vco2_ramp" => 6. * (500. * t).fract(),
                    "eg1_negative" | "eg1_reverse" | "eg1_vco" | "eg1_j12" | "eg1_mvca"
                    | "eg2_vca" | "eg2_vcf" | "eg2_reverse" => {
                        if *t < voice::PREVIOUS_NOTE_RELEASED {
                            1.
                        } else {
                            (-(t - voice::PREVIOUS_NOTE_RELEASED) / 0.001).exp()
                        }
                    }
                    _ => 0.,
                })
                .collect(),
        );
    }
    let plot = Plot {
        name: "D28 prefix".into(),
        names,
        real,
        complex: vec![],
    };
    let whole = ms20_lab::measurements::readiness(&plot, 0.070014).expect("whole D28");
    for (group, expected) in [
        (Group::Control, "envelopes"),
        (Group::Oscillators, "oscillators"),
    ] {
        let measured = block_chain::readiness(group, &plot, 0.070014).expect("group D28");
        for node in whole[expected].as_object().expect("nodes").keys() {
            let a = whole[expected][node]["condition_met_at_seconds"]
                .as_f64()
                .expect("whole time");
            let b = measured[node]["condition_met_at_seconds"]
                .as_f64()
                .expect("group time");
            assert!((a - b).abs() < 1e-12, "{node}: {a} != {b}");
        }
    }
    assert!(block_chain::readiness(Group::Control, &plot, 0.021).is_err());
}

#[test]
fn invalid_control_times_and_overflowing_harmonic_errors_never_qualify_preview() {
    let setup = convergence::Case::SingleVco.setup();
    let a = measured(Group::Control);
    let mut b = a.clone();
    b.values.envelopes["eg1_vco"]["attack_10_to_90_seconds"] = json!(null);
    let compared = block_chain::compare(&a, &b, Group::Control, &setup).expect("unresolved time");
    assert!(!compared.reference_pass && !compared.preview_pass);
    let mut a = measured(Group::Oscillators);
    let mut b = a.clone();
    a.values.harmonics_db_volts.as_mut().expect("harmonics")[0] = f64::MAX;
    b.values.harmonics_db_volts.as_mut().expect("harmonics")[0] = -f64::MAX;
    assert!(block_chain::compare(&a, &b, Group::Oscillators, &setup).is_err());
}

#[test]
fn local_pitch_cut_gate_rejects_excess_bias_nan_short_and_missing_nodes() {
    let time = (0..=100).map(|i| i as f64 * 2e-6).collect::<Vec<_>>();
    let actual = Plot {
        name: "constant controls".into(),
        names: vec!["time".into(), "v(vco1_cv)".into(), "v(exp_control)".into()],
        real: vec![
            time.clone(),
            vec![4.1921; time.len()],
            vec![-10e-6; time.len()],
        ],
        complex: vec![],
    };
    let compare = |model: &Plot| {
        block_chain::continuation::pitch_cut_comparison(model, &actual, 40e-6, 160e-6)
    };
    assert_eq!(compare(&actual).expect("self")["passes"], true);
    let mut model = actual.clone();
    model.real[2].fill(-4.6587576e-6);
    let result = compare(&model).expect("missing base load");
    assert_eq!(result["passes"], false);
    assert!(
        result["exp_control_equivalent_period_ppm"]
            .as_f64()
            .expect("projection")
            > 200.
    );
    model = actual.clone();
    model.real[1].fill(4.1921 * 1.0001);
    assert_eq!(compare(&model).expect("CV error")["passes"], false);
    model.real[1].fill(4.1921 * (1. - 57.999e-6));
    assert_eq!(
        compare(&model).expect("reciprocal period exceeds 58 ppm")["passes"],
        false
    );
    model.real[1].fill(4.1921 * (1. + 57.999e-6));
    assert_eq!(
        compare(&model).expect("reciprocal period inside 58 ppm")["passes"],
        true
    );
    model.real[1].fill(0.);
    assert!(compare(&model).is_err());
    for bad in 0..3 {
        let mut model = actual.clone();
        match bad {
            0 => model.real[1][1] = f64::NAN,
            1 => {
                model.real[2].pop();
            }
            _ => model.names[1] = "missing".into(),
        };
        assert!(compare(&model).is_err());
    }
}

#[test]
fn local_envelope_cut_gate_scores_its_own_node_and_enforces_point_one_percent() {
    let setup = voice::Setup {
        key_on_seconds: 0.07,
        key_duration_seconds: 0.12,
        ..Default::default()
    };
    let time = (0..=15000).map(|i| i as f64 * 20e-6).collect::<Vec<_>>();
    let make = |attack: f64| {
        let values = time
            .iter()
            .map(|t| {
                let excursion = if *t < 0.07 {
                    0.
                } else if *t < 0.07 + attack {
                    4. * (t - 0.07) / attack
                } else if *t < 0.13 {
                    4. - 2. * (t - 0.07 - attack) / (0.06 - attack)
                } else if *t < 0.19 {
                    2.
                } else {
                    2. * (1. - (t - 0.19) / 0.02).max(0.)
                };
                5. - excursion
            })
            .collect();
        Plot {
            name: "local envelope".into(),
            names: vec!["time".into(), "v(eg2_vcf)".into()],
            real: vec![time.clone(), values],
            complex: vec![],
        }
    };
    let actual = make(0.01);
    assert_eq!(
        block_chain::continuation::envelope_cut_comparison(&actual, &actual, "eg2_vcf", &setup)
            .expect("self")["passes"],
        true
    );
    assert_eq!(
        block_chain::continuation::envelope_cut_comparison(
            &make(0.01002),
            &actual,
            "eg2_vcf",
            &setup
        )
        .expect("changed attack")["passes"],
        false
    );
    assert!(
        block_chain::continuation::envelope_cut_comparison(&actual, &actual, "missing", &setup)
            .is_err()
    );
    let mut bad = actual.clone();
    bad.real[1][1] = f64::NAN;
    assert!(
        block_chain::continuation::envelope_cut_comparison(&bad, &actual, "eg2_vcf", &setup)
            .is_err()
    );
}

#[test]
fn every_cut_retains_connected_loads_for_both_filters_and_both_vcas() {
    use ms20_circuit::{
        circuit::{Build, Filters, Vca},
        part::Section,
    };
    for filters in [Filters::Korg35, Filters::Klm307] {
        for vca in [Vca::Early, Vca::Klm307] {
            let setup = voice::Setup {
                build: Build {
                    filters,
                    vca,
                    ..Build::DRAWING
                },
                ..Default::default()
            };
            let upstream: Vec<_> = Group::ALL
                .into_iter()
                .map(|group| {
                    let nodes = block_chain::saved(group);
                    let mut names = vec!["time".into()];
                    names.extend(nodes.iter().map(|n| format!("v({n})")));
                    let mut real = vec![vec![0., 0.0005, 0.001, 0.002]];
                    real.extend(nodes.iter().map(|_| vec![1.; 4]));
                    block_chain::Run {
                        group,
                        plot: Plot {
                            name: "deck construction inputs".into(),
                            names,
                            real,
                            complex: vec![],
                        },
                        record: json!({}),
                        work: std::path::PathBuf::new(),
                    }
                })
                .collect();
            for stage in [
                None,
                Some(InputStage::Pitch),
                Some(InputStage::FilterControl),
                Some(InputStage::Mixer),
                Some(InputStage::VcaControl),
                Some(InputStage::VcaSignal),
            ] {
                let groups = stage.map_or_else(|| Group::ALL.to_vec(), |s| vec![s.group()]);
                for group in groups {
                    let deck =
                        block_chain::loads_with_stage(group, &setup, stage).expect("complete cut");
                    let full = block_chain::deck_with(
                        group,
                        &setup,
                        0.002,
                        convergence::LADDER[1],
                        &upstream,
                        RunOptions {
                            input_stage: stage,
                            ..Default::default()
                        },
                    )
                    .expect("complete executable cut deck");
                    if filters == Filters::Klm307 && stage == Some(InputStage::FilterControl) {
                        let source = full
                            .split("v_replay_mixed mixed 0 PWL(")
                            .nth(1)
                            .expect("native cutoff receiver audio")
                            .split("+ )")
                            .next()
                            .expect("source end");
                        assert_eq!(
                            source.lines().filter(|line| line.starts_with("+ ")).count(),
                            2001
                        );
                    }
                    let mut global_ids = std::collections::HashSet::new();
                    let mut in_subcircuit = false;
                    for line in full.lines() {
                        if line.starts_with(".subckt") {
                            in_subcircuit = true;
                        }
                        if line.starts_with(".ends") {
                            in_subcircuit = false;
                            continue;
                        }
                        if in_subcircuit
                            || line.starts_with(['.', '*', '+'])
                            || line.starts_with("MS-20")
                        {
                            continue;
                        }
                        if let Some(id) = line.split_whitespace().next() {
                            assert!(
                                global_ids.insert(id),
                                "duplicate {id} in {filters:?}/{vca:?}/{group:?}/{stage:?}"
                            );
                        }
                    }
                    if filters == Filters::Klm307 && group == Group::Oscillators {
                        for node in ["to_vcf", "eg2_vcf"] {
                            assert!(full.contains(&format!("v_replay_{node} {node} 0 PWL(")));
                        }
                    }
                    let mut expected: Vec<(Section, Vec<&str>)> = vec![];
                    if group == Group::Control {
                        expected.push((
                            Section::Vco1,
                            vec![
                                "R25",
                                "R27",
                                "R26",
                                "R24",
                                "R23",
                                "R22",
                                "R21",
                                "R20",
                                "SW-2.contact",
                            ],
                        ));
                        expected.push((
                            Section::Vco2,
                            vec![
                                "R41",
                                "R54",
                                "R52",
                                "R53",
                                "R48",
                                "R49",
                                "R50",
                                "R51",
                                "SCALE2.contact",
                                "J24.normal",
                            ],
                        ));
                        if filters == Filters::Korg35 {
                            expected.push((
                                Section::HighPass,
                                vec![
                                    "R96",
                                    "VR20",
                                    "R91",
                                    "VR7",
                                    "R76",
                                    "VR17",
                                    "R78",
                                    "VR18",
                                    "R79",
                                    "J14.normal",
                                ],
                            ));
                            expected.push((
                                Section::LowPass,
                                vec![
                                    "R95",
                                    "VR21",
                                    "R129",
                                    "VR8",
                                    "R128",
                                    "VR24",
                                    "R130",
                                    "VR23",
                                    "R131",
                                    "J21.normal",
                                ],
                            ));
                            if stage == Some(InputStage::FilterControl) {
                                expected.push((Section::HighPass, vec!["IC12.a", "R93", "R98"]));
                                expected.push((Section::LowPass, vec!["IC12.b", "R94", "R97"]));
                            }
                        } else {
                            expected.push((
                                Section::HighPass,
                                vec![
                                    "RFCA_SUM",
                                    "RMG_SUM",
                                    "RCUT_SUM",
                                    "REG_SUM",
                                    "R15",
                                    "VR7",
                                    "VR18",
                                    "VR20",
                                    "VR17",
                                    "J14.normal",
                                ],
                            ));
                            expected.push((
                                Section::LowPass,
                                vec![
                                    "RFCA_SUM",
                                    "RMG_SUM",
                                    "RCUT_SUM",
                                    "REG_SUM",
                                    "R34",
                                    "VR8",
                                    "VR23",
                                    "VR21",
                                    "VR24",
                                    "J21.normal",
                                ],
                            ));
                            if stage == Some(InputStage::FilterControl) {
                                expected.push((
                                    Section::HighPass,
                                    vec!["Q1.B", "IC2.b", "R14", "R16", "C3"],
                                ));
                                expected.push((
                                    Section::LowPass,
                                    vec!["Q2.B", "IC4.b", "R33", "R35", "C6"],
                                ));
                            }
                        }
                        expected.push((
                            Section::VcaOutput,
                            if vca == Vca::Early {
                                vec!["R125", "R122"]
                            } else {
                                vec!["R47.KLM307", "R48"]
                            },
                        ));
                    }
                    if group == Group::Oscillators {
                        expected.push((
                            Section::HighPass,
                            if filters == Filters::Korg35 {
                                vec!["R100", "R104"]
                            } else {
                                vec!["C2", "R9", "C11"]
                            },
                        ));
                        if filters == Filters::Klm307 {
                            expected.push((Section::LowPass, vec!["R19", "R21", "R22", "R23"]));
                        }
                    }
                    if group == Group::Filters || stage == Some(InputStage::VcaControl) {
                        expected.push((
                            Section::VcaOutput,
                            if vca == Vca::Early {
                                vec!["R123", "R121"]
                            } else {
                                vec!["R38", "R39"]
                            },
                        ));
                    }
                    if matches!(stage, Some(InputStage::VcaControl | InputStage::VcaSignal)) {
                        expected.push((
                            Section::VcaOutput,
                            if vca == Vca::Early {
                                vec!["Q19", "IC11.b", "VOLUME_UNNUMBERED", "R42", "R47"]
                            } else {
                                vec!["Q3", "Q4", "IC5.b", "VOLUME_UNNUMBERED", "R42", "R47"]
                            },
                        ));
                    }
                    for (section, ids) in expected {
                        let all = ms20_circuit::circuit::section_with(
                            section,
                            &setup.panel,
                            &setup.trims,
                            setup.build,
                        )
                        .expect("typed section");
                        for id in ids {
                            let part = all
                                .iter()
                                .find(|p| p.refdes == id && p.instance.is_empty())
                                .expect("explicit expected part exists");
                            let written = ms20_lab::netlist::elements(std::slice::from_ref(part))
                                .expect("element");
                            assert!(
                                written
                                    .lines()
                                    .all(|line| deck.lines().any(|actual| line == actual)),
                                "{filters:?}/{vca:?}/{stage:?}/{group:?}: {written}"
                            );
                            for node in &part.nodes {
                                if [
                                    "0",
                                    "vp",
                                    "vn",
                                    "filter_negative",
                                    "initial",
                                    "lp_out",
                                    "to_vcf",
                                    "eg2_vcf",
                                    "eg2_vca",
                                ]
                                .contains(&node.as_str())
                                    || group.outputs().contains(&node.as_str())
                                {
                                    continue;
                                }
                                let connections = deck
                                    .lines()
                                    .filter(|line| !line.starts_with('*'))
                                    .filter(|line| {
                                        line.split_whitespace()
                                            .skip(1)
                                            .take_while(|s| *s != "$")
                                            .any(|s| s == node)
                                    })
                                    .count();
                                assert!(
                                    connections >= 2,
                                    "disconnected {id} {node} in {group:?}/{stage:?}"
                                );
                            }
                        }
                    }
                }
            }
        }
    }
}
