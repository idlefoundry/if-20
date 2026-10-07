use ms20_lab::{
    block_chain::{self, Group, Measured, Measures},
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
    let source = block_chain::replay(&p, "input", 2e-6).expect("replay");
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
            block_chain::replay(&p, "input", 2e-6).is_err(),
            "mutation {bad}"
        );
    }
    assert!(block_chain::replay(&plot(), "input", f64::NAN).is_err());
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
    let path = work.join("circuit.cir");
    let original = std::fs::read(&path).expect("deck");
    std::fs::write(&path, b"changed").expect("corrupt");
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
