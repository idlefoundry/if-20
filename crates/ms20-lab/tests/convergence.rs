use ms20_lab::{
    audio,
    convergence::{self, Case, LADDER},
    voice,
};

fn waveform(frequency: f64, phase: f64, amplitude: f64) -> Vec<f32> {
    (0..48_000)
        .map(|i| {
            let angle =
                std::f64::consts::TAU * frequency * i as f64 / f64::from(audio::RATE) + phase;
            (amplitude
                * (1..=10)
                    .map(|h| (h as f64 * angle).sin() / h as f64)
                    .sum::<f64>()) as f32
        })
        .collect()
}

#[test]
fn rejected_fraction_uses_all_attempts_and_rejects_missing_or_invalid_counts() {
    let counts = |accepted: f64, rejected: f64| {
        serde_json::json!({
            "Accepted timepoints":accepted,"Rejected timepoints":rejected
        })
    };
    let fraction = convergence::rejected_step_fraction(&counts(450_221., 87_484.))
        .expect("JFET task accounting");
    assert!((fraction - 87_484. / 537_705.).abs() < 1e-15);
    assert_eq!(convergence::rejected_step_fraction(&counts(2., 0.)), Ok(0.));
    for bad in [
        serde_json::json!({}),
        serde_json::json!({"Accepted timepoints":2}),
        counts(f64::NAN, 1.),
        counts(2., f64::NAN),
        counts(1., 0.),
        counts(2., -1.),
        counts(2.5, 1.),
    ] {
        assert!(convergence::rejected_step_fraction(&bad).is_err());
    }
}

#[test]
fn study_cases_keep_the_connected_voice_and_d28_start() {
    for case in Case::ALL {
        let setup = case.setup();
        let deck = convergence::deck(case, LADDER[0]).expect("deck");
        assert_eq!(voice::sections(&[]).expect("sections").len(), 13);
        assert!(deck.contains("v_note_key key_pressed 0 PWL(0 5 20m 5 20.01m 0"));
        assert!(!deck.contains(".ic ") && !deck.contains("uic") && !deck.contains("kick"));
        assert_eq!(setup.key_duration_seconds, 0.12);
        assert!(setup.key_on_seconds > voice::PREVIOUS_NOTE_RELEASED);
    }
    let setup = Case::SelfOscillating.setup();
    assert_eq!(
        (setup.panel.low_pass.peak, setup.panel.low_pass.cutoff),
        (1., 0.5)
    );
    assert_eq!((setup.panel.mixer_one, setup.panel.mixer_two), (0., 0.));
    let factory = ms20_lab::calibrate::panel(ms20_lab::calibrate::Procedure::LowPass);
    assert_eq!(setup.panel.high_pass, factory.high_pass);
    assert_eq!(setup.panel.low_pass, factory.low_pass);
    assert_eq!(setup.panel, factory);
    let single = Case::SingleVco.setup();
    assert_eq!((single.panel.mixer_one, single.panel.mixer_two), (1., 0.));
    assert_eq!(single.trims, ms20_circuit::Trims::FACTORY);
    let setup = Case::Bright.setup();
    assert_eq!((setup.panel.range_one, setup.panel.range_two), (1, 1));
}

#[test]
fn initial_timepoint_collapse_is_a_failed_rung_with_exact_zero_point_accounting() {
    let log = include_str!("../../../docs/work/convergence-d33-study/L6-bright/ngspice.log");
    let evidence = convergence::collapse_diagnostic(log)
        .expect("classified")
        .expect("collapse");
    assert_eq!(evidence["initial_timepoint"], true);
    assert_eq!(evidence["time_seconds"], 0.);
    assert!(evidence["attempted_step_seconds"].is_null());
    assert_eq!(evidence["element"], "j2sk30ao-instance j_mg_q17");
    assert!(voice::validate_log(log).is_err());
    let stats = ms20_lab::note::statistics(log);
    assert_eq!(
        convergence::collapse_rejected_step_fraction(log, &stats),
        Ok(1.)
    );
    assert!(convergence::rejected_step_fraction(&stats).is_err());
    for bad in [
        log.replace("tran simulation(s) aborted", ""),
        log.replace("Error: Transient op failed, timestep too small", ""),
        log.replace(
            "ngspice-47 done",
            "Warning: singular matrix\nngspice-47 done",
        ),
        log.replace("ngspice-47 done", "Error: unknown model\nngspice-47 done"),
        log.replace(
            "ngspice-47 done",
            "Initial Transient Solution\nngspice-47 done",
        ),
        log.replace("No. of Data Rows : 0", "No. of Data Rows : 1"),
        log.replace("ngspice-47 done", "NaN\nngspice-47 done"),
        log.replace("ngspice-47 done", ""),
    ] {
        assert!(convergence::collapse_diagnostic(&bad).is_err());
    }
    for (key, value) in [
        ("Accepted timepoints", 1.),
        ("Transient timepoints", 1.),
        ("Transient iterations", 1.),
        ("Rejected timepoints", 0.),
        ("Rejected timepoints", f64::NAN),
        ("Rejected timepoints", 0.5),
    ] {
        let mut bad = stats.clone();
        bad[key] = serde_json::json!(value);
        assert!(convergence::collapse_rejected_step_fraction(log, &bad).is_err());
    }
}

#[test]
fn harmonic_measurement_recovers_ten_independent_known_levels() {
    let samples = waveform(500., 0.2, 1.);
    let levels = convergence::harmonics(&samples, 0.13, 500.).expect("harmonics");
    for (h, level) in levels.iter().enumerate() {
        assert!(
            (level + 20. * ((h + 1) as f64).log10()).abs() < 0.001,
            "harmonic {}: {level}",
            h + 1
        );
    }
}

#[test]
fn period_alignment_removes_frequency_and_phase_but_preserves_amplitude_error() {
    let reference = waveform(500., 0., 1.);
    let candidate = waveform(500.001, 0.2, 1.);
    let (db, scale, _) =
        convergence::aligned_residual(&reference, &candidate, 0.13, 0.185, 1. / 500., 1. / 500.001)
            .expect("aligned");
    assert!(db < -80., "residual {db}");
    assert!((scale - 500. / 500.001).abs() < 1e-12);
    let louder = waveform(500., 0., 1.01);
    let (db, _, _) =
        convergence::aligned_residual(&reference, &louder, 0.13, 0.185, 1. / 500., 1. / 500.)
            .expect("amplitude error");
    assert!((db + 40.).abs() < 0.001, "amplitude residual {db}");
}

#[test]
fn convergence_measurements_reject_nan_short_missing_and_invalid_inputs() {
    let samples = waveform(500., 0., 1.);
    let mut bad = samples.clone();
    bad[500] = f32::NAN;
    assert!(convergence::harmonics(&bad, 0.13, 500.).is_err());
    assert!(convergence::harmonics(&samples[..1000], 0.13, 500.).is_err());
    assert!(convergence::harmonics(&samples, 0.13, f64::NAN).is_err());
    assert!(convergence::aligned_residual(&samples, &bad, 0.13, 0.185, 0.002, 0.002).is_err());
    assert!(
        convergence::aligned_residual(&samples, &samples[..1000], 0.13, 0.185, 0.002, 0.002)
            .is_err()
    );
    assert!(
        convergence::aligned_residual(&samples, &samples, 0.13, 0.185, f64::NAN, 0.002).is_err()
    );
    assert!(convergence::aligned_residual(&samples, &samples, 0.13, 0.131, 0.002, 0.002).is_err());
    assert!(
        convergence::aligned_residual(&vec![0.; 48_000], &samples, 0.13, 0.185, 0.002, 0.002)
            .is_err()
    );
    let mut options = LADDER[0];
    options.reltol = f64::NAN;
    assert!(options.statement().is_err());
    let mut names = vec!["time".into()];
    names.extend(voice::SAVED.iter().map(|s| format!("v({s})")));
    let time: Vec<_> = (0..=75_000).map(|i| i as f64 * 4e-6).collect();
    let mut real = vec![time];
    real.extend(voice::SAVED.iter().map(|s| {
        vec![
            match *s {
                "vp" => 15.,
                "vn" => -15.,
                "raw" => 18.,
                _ => 0.,
            };
            75_001
        ]
    }));
    let plot = plugin_kit_spice::Plot {
        name: "guards".into(),
        names,
        real,
        complex: vec![],
    };
    assert!(voice::validate_with_step(&plot, 0.3, 4e-6).is_ok());
    assert!(voice::validate_with_step(&plot, 0.3, 2e-6).is_err());
    assert!(
        convergence::measure(&plot, Case::Plain, LADDER[0]).is_err(),
        "stopped oscillators"
    );
    let mut bad = plot.clone();
    bad.real[3][100] = f64::NAN;
    assert!(convergence::measure(&bad, Case::Plain, LADDER[0]).is_err());
    let mut bad = plot.clone();
    bad.real[3].pop();
    assert!(convergence::measure(&bad, Case::Plain, LADDER[0]).is_err());
    let mut bad = plot.clone();
    bad.names[3] = "missing".into();
    assert!(convergence::measure(&bad, Case::Plain, LADDER[0]).is_err());
    let mut bad = plot;
    for v in &mut bad.real {
        v.truncate(1000);
    }
    assert!(convergence::measure(&bad, Case::Plain, LADDER[0]).is_err());
    assert!(audio::validate_with_step(&bad, 0.3, f64::NAN).is_err());
}

fn envelope_measures() -> serde_json::Value {
    convergence::ENVELOPE_NODES
        .into_iter()
        .map(|node| {
            (
                node.into(),
                serde_json::json!({
        "attack_10_to_90_seconds":0.003,"decay_to_within_10_percent_of_sustain_seconds":null,
        "release_90_to_10_seconds":0.002}),
            )
        })
        .collect::<serde_json::Map<_, _>>()
        .into()
}

#[test]
fn comparisons_enforce_node_times_audio_and_pitch_targets_independently() {
    let samples = waveform(500., 0., 1.);
    let measures = convergence::Measures {
        vco_periods_seconds: [0.002; 2],
        output_period_seconds: None,
        output_period_check: None,
        output_primary_period_seconds: 0.002,
        envelope: envelope_measures(),
        harmonics_db_volts: Some(convergence::harmonics(&samples, 0.13, 500.).expect("levels")),
    };
    let reference = (measures, samples);
    for case in [Case::Plain, Case::SingleVco, Case::Bright] {
        assert!(
            convergence::compare(&reference, &reference, case)
                .expect("self")
                .meets_reference_targets
        );
    }
    for node in convergence::ENVELOPE_NODES {
        for key in ["attack_10_to_90_seconds", "release_90_to_10_seconds"] {
            let mut candidate = reference.clone();
            candidate.0.envelope[node][key] =
                serde_json::json!(reference.0.envelope[node][key].as_f64().expect("time") * 1.002);
            assert!(
                !convergence::compare(&reference, &candidate, Case::Plain)
                    .expect("time target")
                    .meets_reference_targets
            );
        }
    }
    let mut candidate = reference.clone();
    candidate.0.vco_periods_seconds[1] *= 1.00006;
    assert!(
        !convergence::compare(&reference, &candidate, Case::SingleVco)
            .expect("pitch target")
            .meets_reference_targets
    );
    assert!(
        convergence::compare(&reference, &candidate, Case::SingleVco)
            .expect("preview pitch")
            .meets_preview_residual
    );
    candidate.0.vco_periods_seconds[1] = 0.002 * 1.0006;
    assert!(
        !convergence::compare(&reference, &candidate, Case::SingleVco)
            .expect("preview pitch target")
            .meets_preview_residual
    );
    candidate = reference.clone();
    candidate.0.harmonics_db_volts.as_mut().expect("harmonics")[9] += 0.2;
    assert!(
        !convergence::compare(&reference, &candidate, Case::SingleVco)
            .expect("harmonic target")
            .meets_reference_targets
    );
    candidate = reference.clone();
    for v in &mut candidate.1 {
        *v *= 1.002;
    }
    assert!(
        !convergence::compare(&reference, &candidate, Case::SingleVco)
            .expect("residual target")
            .meets_reference_targets
    );
    assert!(
        convergence::compare(&reference, &candidate, Case::SingleVco)
            .expect("preview residual")
            .meets_preview_residual
    );
    assert!(convergence::compare(&reference, &reference, Case::SelfOscillating).is_err());
    let mut oscillator = reference.clone();
    oscillator.0.output_period_seconds = Some(0.002);
    candidate = oscillator.clone();
    candidate.0.output_period_seconds = Some(0.002 * 1.00006);
    assert!(
        !convergence::compare(&oscillator, &candidate, Case::SelfOscillating)
            .expect("filter pitch")
            .meets_reference_targets
    );
    for bad in 0..6 {
        candidate = reference.clone();
        match bad {
            0 => candidate.0.vco_periods_seconds[0] = f64::NAN,
            1 => candidate.0.harmonics_db_volts.as_mut().expect("harmonics")[0] = f64::NAN,
            2 => candidate.1.truncate(1000),
            3 => candidate.0.envelope = serde_json::json!({}),
            4 => candidate.0.harmonics_db_volts = None,
            _ => candidate.0.output_primary_period_seconds = f64::NAN,
        }
        let case = if bad == 3 {
            Case::Plain
        } else {
            Case::SingleVco
        };
        assert!(
            convergence::compare(&reference, &candidate, case).is_err(),
            "invalid measure {bad}"
        );
    }
    candidate = reference.clone();
    candidate.0.envelope["eg2_vca"]["decay_to_within_10_percent_of_sustain_seconds"] =
        serde_json::json!(0.01);
    assert!(
        !convergence::compare(&reference, &candidate, Case::Plain)
            .expect("resolution mismatch")
            .meets_reference_targets
    );
}

#[test]
fn generator_crossings_measure_signed_dc_offset_envelopes_and_reject_invalid_data() {
    let time: Vec<f64> = (0..=15_000).map(|i| i as f64 * 20e-6).collect();
    let envelope: Vec<f64> = time
        .iter()
        .map(|t| {
            let excursion = if *t < 0.07 {
                0.
            } else if *t < 0.08 {
                4. * (t - 0.07) / 0.01
            } else if *t < 0.13 {
                4. - 2. * (t - 0.08) / 0.05
            } else if *t < 0.19 {
                2.
            } else {
                2. * (1. - (t - 0.19) / 0.02).max(0.)
            };
            5. - excursion
        })
        .collect();
    let plot = plugin_kit_spice::Plot {
        name: "signed envelope".into(),
        names: vec!["time".into(), "v(eg2_vca)".into()],
        real: vec![time, envelope],
        complex: vec![],
    };
    let measured =
        convergence::generator_envelope(&plot, "eg2_vca", 0.07, 0.19).expect("known envelope");
    for (key, expected) in [
        ("attack_10_to_90_seconds", 0.008),
        ("decay_to_within_10_percent_of_sustain_seconds", 0.045),
        ("release_90_to_10_seconds", 0.016),
    ] {
        assert!(
            (measured[key].as_f64().expect("crossing") - expected).abs() < 1e-10,
            "{key}: {measured}"
        );
    }
    assert_eq!(measured["baseline_volts"], 5.);
    let mut overshoot = plot.clone();
    overshoot.real[1] = overshoot.real[0]
        .iter()
        .map(|t| {
            let excursion = if *t < 0.07 {
                0.
            } else if *t < 0.08 {
                4. * (t - 0.07) / 0.01
            } else if *t < 0.13 {
                4. - 0.1 * (t - 0.08) / 0.05
            } else if *t < 0.19 {
                3.9
            } else {
                3.9 * (1. - (t - 0.19) / 0.02).max(0.)
            };
            5. - excursion
        })
        .collect();
    let small = convergence::generator_envelope(&overshoot, "eg2_vca", 0.07, 0.19)
        .expect("small overshoot");
    assert!(
        (small["decay_to_within_10_percent_of_sustain_seconds"]
            .as_f64()
            .expect("resolved decay")
            - 0.045)
            .abs()
            < 1e-10
    );

    for bad in 0..5 {
        let mut candidate = plot.clone();
        match bad {
            0 => candidate.real[1][100] = f64::NAN,
            1 => {
                candidate.real[1].pop();
            }
            2 => candidate.names[1] = "missing".into(),
            3 => {
                for v in &mut candidate.real {
                    v.truncate(100);
                }
            }
            _ => candidate.real[0][100] = candidate.real[0][99],
        }
        assert!(convergence::generator_envelope(&candidate, "eg2_vca", 0.07, 0.19).is_err());
    }
    assert!(convergence::generator_envelope(&plot, "eg2_vca", f64::NAN, 0.19).is_err());
}

#[test]
fn output_period_is_measured_independently_through_dc_drift() {
    let mut samples = waveform(503.7, 0.2, 0.001);
    for (i, value) in samples.iter_mut().enumerate() {
        *value += (0.3 * (-(i as f64) / f64::from(audio::RATE) / 0.1).exp()) as f32;
    }
    let period = convergence::output_period(&samples, 0.13, 0.185, 500.).expect("output period");
    assert!((period * 503.7 - 1.).abs() < 5e-6, "period {period}");
    assert!(convergence::output_period(&samples[..1000], 0.13, 0.185, 500.).is_err());
    assert!(convergence::output_period(&samples, 0.13, 0.131, 500.).is_err());
    assert!(convergence::output_period(&samples, 0.13, 0.185, f64::NAN).is_err());
    assert!(convergence::output_period(&vec![0.; 48_000], 0.13, 0.185, 500.).is_err());
    samples[10] = f32::NAN;
    assert!(convergence::output_period(&samples, 0.13, 0.185, 500.).is_err());
}

#[test]
fn output_spectrum_recovers_a_resonant_line_independently_of_the_drive() {
    let drive = 551.731;
    let resonant = 805.271;
    let samples: Vec<f32> = (0..48_000)
        .map(|i| {
            let t = i as f64 / f64::from(audio::RATE);
            (0.001
                * ((std::f64::consts::TAU * resonant * t + 0.7).sin()
                    + 0.1 * (std::f64::consts::TAU * 2. * resonant * t - 0.3).sin()
                    + 0.05 * (std::f64::consts::TAU * drive * t).sin())
                + 0.3 * (-t / 0.1).exp()) as f32
        })
        .collect();
    let p =
        convergence::output_period_measure(&samples, 0.13, 0.185, drive).expect("resonant line");
    assert!(
        (p.frequency_hz / resonant - 1.).abs() < 5e-6,
        "frequency {}",
        p.frequency_hz
    );
    assert!((p.frequency_over_vco1 - resonant / drive).abs() < 1e-5);
    assert!(
        (p.frequency_over_vco1 - 1.).abs() > 0.1,
        "the drive must not substitute for the output"
    );
}

#[test]
fn collapse_classification_keeps_other_errors_fatal_and_checks_the_abort() {
    let line = "doAnalyses: TRAN:  Timestep too small; time = 0.00242679, timestep = 2.5e-18: trouble with j2sk30ao-instance j_vco1_q5";
    let log = format!(
        "Initial Transient Solution\n{line}\ntran simulation(s) aborted\nngspice-47 done\n"
    );
    let c = convergence::collapse_diagnostic(&log)
        .expect("classified")
        .expect("collapse");
    assert_eq!(c["element"], "j2sk30ao-instance j_vco1_q5");
    assert_eq!(c["time_seconds"], 0.00242679);
    assert!(
        voice::validate_log(&log).is_err(),
        "the note gate still rejects a collapse"
    );
    for bad in [
        log.replace("tran simulation(s) aborted\n", ""),
        log.replace("0.00242679", "NaN"),
        log.replace(
            "ngspice-47 done",
            "Warning: singular matrix\nngspice-47 done",
        ),
        log.replace("ngspice-47 done", "Error: unknown model\nngspice-47 done"),
        log.replace("ngspice-47 done", ""),
        log.replace(line, &format!("{line}\n{line}")),
    ] {
        assert!(convergence::collapse_diagnostic(&bad).is_err());
    }
    assert!(
        convergence::collapse_diagnostic("ordinary log")
            .expect("no collapse")
            .is_none()
    );
    assert_eq!(convergence::L3H.half_step(), convergence::L3Q);
    assert_eq!(LADDER[3].half_step(), convergence::L3H);
}

#[test]
fn choice_excludes_baseline_self_comparison_and_requires_every_case_guard() {
    let samples = waveform(500., 0., 1.);
    let m = convergence::Measures {
        vco_periods_seconds: [0.002; 2],
        output_period_seconds: None,
        output_period_check: None,
        output_primary_period_seconds: 0.002,
        envelope: envelope_measures(),
        harmonics_db_volts: Some(convergence::harmonics(&samples, 0.13, 500.).expect("levels")),
    };
    let measured = (m, samples);
    let c = convergence::compare(&measured, &measured, Case::Plain).expect("self comparison");
    let valid = convergence::StudyRun {
        startup: Ok(serde_json::json!({})),
        measured: Ok(measured.clone()),
        cpu_seconds: 1.,
        timed_out: false,
        collapsed: false,
    };
    let mut invalid = valid.clone();
    invalid.measured = Err("missing measures".into());
    let mut runs = vec![vec![invalid; Case::ALL.len()]; convergence::RUNGS.len()];
    let comparisons = vec![vec![Ok(c); Case::ALL.len()]; convergence::RUNGS.len()];
    runs[5] = vec![valid.clone(); Case::ALL.len()];
    assert!(
        convergence::eligible_candidates(&runs, &comparisons)
            .expect("selection")
            .is_empty()
    );
    runs[3] = vec![valid; Case::ALL.len()];
    assert_eq!(
        convergence::eligible_candidates(&runs, &comparisons).expect("selection"),
        vec![3]
    );
    runs[3][1].startup = Err("bright startup jitter".into());
    assert!(
        convergence::eligible_candidates(&runs, &comparisons)
            .expect("selection")
            .is_empty()
    );
    assert!(convergence::eligible_candidates(&runs[..5], &comparisons).is_err());
}

#[test]
fn a_completed_rung_can_be_measured_despite_a_failed_start_guard() {
    let setup = Case::Plain.setup();
    let time: Vec<f64> = (0..=75_000).map(|i| i as f64 * 4e-6).collect();
    let mut names = vec!["time".into()];
    names.extend(voice::SAVED.iter().map(|s| format!("v({s})")));
    let mut real = vec![time.clone()];
    for node in voice::SAVED {
        real.push(
            time.iter()
                .map(|t| match *node {
                    "vp" => 15.,
                    "vn" => -15.,
                    "raw" => 18.,
                    "keyboard_key_storage" => 4.19,
                    "vco1_ramp" => 6. * (500. * t).fract(),
                    "vco2_ramp" => {
                        let jitter = if (0.06..0.07).contains(t) {
                            0.008 * (std::f64::consts::TAU * (t - 0.06) / 0.01).sin()
                        } else {
                            0.
                        };
                        6. * (500. * t + jitter).fract()
                    }
                    "eg2_vca" | "eg2_vcf" | "eg1_vco" => {
                        if *t < setup.key_on_seconds {
                            0.
                        } else if *t < setup.key_on_seconds + 0.01 {
                            (t - setup.key_on_seconds) / 0.01
                        } else if *t < setup.key_on_seconds + setup.key_duration_seconds {
                            1.
                        } else {
                            (1. - (t - setup.key_on_seconds - setup.key_duration_seconds) / 0.02)
                                .max(0.)
                        }
                    }
                    "signal_output" => {
                        let envelope = if *t < setup.key_on_seconds + setup.key_duration_seconds {
                            ((t - setup.key_on_seconds) / 0.01).clamp(0., 1.)
                        } else {
                            (-(t - setup.key_on_seconds - setup.key_duration_seconds) / 0.015).exp()
                        };
                        envelope * (std::f64::consts::TAU * 500. * t).sin()
                    }
                    _ => 0.,
                })
                .collect(),
        );
    }
    let plot = plugin_kit_spice::Plot {
        name: "guard miss".into(),
        names,
        real,
        complex: vec![],
    };
    let startup = ms20_lab::measurements::readiness(&plot, setup.key_on_seconds);
    assert!(startup.is_err(), "pre-key jitter must reject the start");
    let measured =
        convergence::measure(&plot, Case::Plain, LADDER[0]).expect("independent measures");
    let comparison =
        convergence::compare(&measured, &measured, Case::Plain).expect("self comparison");
    assert!(comparison.meets_reference_targets);
    let mut run = convergence::StudyRun {
        startup,
        measured: Ok(measured),
        cpu_seconds: 1.,
        timed_out: false,
        collapsed: false,
    };
    assert!(!run.qualifies(&comparison, false) && !run.qualifies(&comparison, true));
    run.startup = Ok(serde_json::json!({}));
    assert!(run.qualifies(&comparison, false));
    run.collapsed = true;
    assert!(!run.qualifies(&comparison, false) && !run.qualifies(&comparison, true));
    run.collapsed = false;
    run.measured = Err("unresolved output period".into());
    assert!(!run.qualifies(&comparison, false));
}

#[test]
fn a_cpu_limited_rung_requires_cpu_and_exit_evidence_and_no_simulator_error() {
    assert!(convergence::cpu_limit_reached(137, 1200., 1200, ""));
    assert!(convergence::cpu_limit_reached(
        152,
        1200.,
        1200,
        "Warning: Dynamic gmin stepping failed"
    ));
    for (status, cpu, log) in [
        (0, 1200., ""),
        (137, 10., ""),
        (137, f64::NAN, ""),
        (137, 1200., "Timestep too small"),
        (137, 1200., "Warning: singular matrix"),
        (137, 1200., "Error: invalid model"),
        (137, 1200., "Warning: unexpected warning"),
        (137, 1200., "voltage NaN"),
    ] {
        assert!(!convergence::cpu_limit_reached(status, cpu, 1200, log));
    }
}

#[test]
fn filter_period_requires_twenty_native_cycles_and_rejects_drift_nan_short_and_missing_data() {
    let time: Vec<f64> = (0..=150_000).map(|i| i as f64 * 2e-6).collect();
    let values: Vec<f64> = time
        .iter()
        .map(|t| 0.3 + 0.02 * (std::f64::consts::TAU * 500. * t).sin())
        .collect();
    let plot = plugin_kit_spice::Plot {
        name: "low-pass period".into(),
        names: vec!["time".into(), "v(lp_out)".into()],
        real: vec![time, values],
        complex: vec![],
    };
    let reading =
        convergence::filter_period_measure(&plot, 0.13, 0.185, 523.25).expect("native cycles");
    assert!((reading.frequency_hz - 500.).abs() < 1e-8);
    for bad in 0..7 {
        let mut candidate = plot.clone();
        match bad {
            0 => {
                candidate.real[1] = candidate.real[0]
                    .iter()
                    .map(|t| 0.3 * (-t / 0.1).exp())
                    .collect()
            }
            1 => candidate.real[1][100] = f64::NAN,
            2 => {
                candidate.real[1].pop();
            }
            3 => candidate.names[1] = "missing".into(),
            4 => {
                for v in &mut candidate.real {
                    v.truncate(1000);
                }
            }
            5 => candidate.real[0][100] = candidate.real[0][99],
            _ => candidate.complex = vec![vec![(f64::NAN, 0.)]; 2],
        }
        assert!(
            convergence::filter_period_measure(&candidate, 0.13, 0.185, 523.25).is_err(),
            "guard {bad}"
        );
    }
    assert!(convergence::filter_period_measure(&plot, 0.13, 0.15, 523.25).is_err());
    assert!(convergence::filter_period_measure(&plot, 0.13, 0.185, f64::NAN).is_err());
}

#[test]
fn note_defaults_require_proved_reference_and_preview_choices_before_creating_output() {
    assert!(convergence::REFERENCE_OPTIONS.is_none());
    assert!(convergence::PREVIEW_OPTIONS.is_none());
    let root = tempfile::tempdir().expect("note guard");
    let output = root.path().join("note");
    assert!(
        ms20_lab::note::execute(&output)
            .expect_err("unproved reference")
            .contains("no reference solver is proved")
    );
    assert!(
        ms20_lab::note::execute_preview(&output)
            .expect_err("unproved preview")
            .contains("no preview solver is proved")
    );
    assert!(!output.exists());
}
