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
    let setup = Case::DrivenLowPass.setup();
    assert_eq!(
        (setup.panel.low_pass.peak, setup.panel.low_pass.cutoff),
        (1., 0.5)
    );
    assert_eq!((setup.panel.mixer_one, setup.panel.mixer_two), (1., 0.));
    assert_eq!(
        setup.panel.waveform_one,
        ms20_circuit::panel::WaveformOne::Saw
    );
    assert_eq!(setup.panel.high_pass.cutoff, 0.);
    let setup = Case::Bright.setup();
    assert_eq!((setup.panel.range_one, setup.panel.range_two), (1, 1));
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

#[test]
fn comparisons_enforce_each_target_and_reject_invalid_measures() {
    let samples = waveform(500., 0., 1.);
    let measures = convergence::Measures {
        vco_periods_seconds: [0.002; 2],
        output_period_seconds: None,
        output_primary_period_seconds: 0.002,
        envelope: serde_json::json!({"attack_10_to_90_seconds":0.003,"decay_to_within_10_percent_of_sustain_seconds":0.05,"release_90_to_10_seconds":0.002}),
        harmonics_db_volts: convergence::harmonics(&samples, 0.13, 500.).expect("levels"),
    };
    let reference = (measures, samples);
    assert!(
        convergence::compare(&reference, &reference, Case::Plain)
            .expect("self")
            .meets_reference_targets
    );
    for changed in 0..4 {
        let mut candidate = reference.clone();
        match changed {
            0 => candidate.0.vco_periods_seconds[1] *= 1.00002,
            1 => candidate.0.envelope["attack_10_to_90_seconds"] = serde_json::json!(0.003006),
            2 => candidate.0.harmonics_db_volts[9] += 0.2,
            _ => {
                for v in &mut candidate.1 {
                    *v *= 1.01;
                }
            }
        }
        assert!(
            !convergence::compare(&reference, &candidate, Case::Plain)
                .expect("changed")
                .meets_reference_targets,
            "target {changed}"
        );
    }
    assert!(convergence::compare(&reference, &reference, Case::DrivenLowPass).is_err());
    let mut driven = reference.clone();
    driven.0.output_period_seconds = Some(0.002);
    let mut candidate = driven.clone();
    candidate.0.output_period_seconds = Some(0.002 * 1.00002);
    assert!(
        !convergence::compare(&driven, &candidate, Case::DrivenLowPass)
            .expect("output target")
            .meets_reference_targets
    );
    candidate.0.output_period_seconds = Some(f64::NAN);
    assert!(convergence::compare(&driven, &candidate, Case::DrivenLowPass).is_err());
    let mut candidate = reference.clone();
    candidate.0.vco_periods_seconds[0] = f64::NAN;
    assert!(convergence::compare(&reference, &candidate, Case::Plain).is_err());
    let mut candidate = reference.clone();
    candidate.0.harmonics_db_volts[0] = f64::NAN;
    assert!(convergence::compare(&reference, &candidate, Case::Plain).is_err());
    let mut candidate = reference.clone();
    candidate.1.truncate(1000);
    assert!(convergence::compare(&reference, &candidate, Case::Plain).is_err());
    let mut candidate = reference.clone();
    candidate.0.envelope = serde_json::json!({});
    assert!(convergence::compare(&reference, &candidate, Case::Plain).is_err());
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
    };
    assert!(!run.qualifies(&comparison, false) && !run.qualifies(&comparison, true));
    run.startup = Ok(serde_json::json!({}));
    assert!(run.qualifies(&comparison, false));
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
