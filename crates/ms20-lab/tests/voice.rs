use ms20_circuit::part::Section;
use ms20_lab::{audio, measurements, voice};
use plugin_kit_spice::Plot;

fn synthetic() -> Plot {
    let n = 2501;
    let mut names = vec!["time".into()];
    names.extend(voice::SAVED.iter().map(|s| format!("v({s})")));
    let mut real = vec![(0..n).map(|i| i as f64 * 2e-6).collect()];
    real.extend(voice::SAVED.iter().map(|s| {
        vec![
            match *s {
                "vp" => 15.,
                "vn" => -15.,
                "raw" => 18.,
                _ => 0.,
            };
            n
        ]
    }));
    Plot {
        name: "synthetic transient".into(),
        names,
        real,
        complex: vec![],
    }
}

const FALLBACK_LOG: &str =
    include_str!("../../../docs/work/convergence-d30-norton/voice-gates/C/ngspice.log");

#[test]
fn voice_homotopy_gate_accepts_only_ordered_completed_stages() {
    assert_eq!(
        voice::validate_log(FALLBACK_LOG).expect("D31 fallback"),
        "transient operating-point fallback"
    );
    let sequence = "Note: Starting dynamic gmin stepping\nWarning: Dynamic gmin stepping failed\nNote: Starting true gmin stepping\nWarning: True gmin stepping failed\nNote: Starting source stepping\nWarning: source stepping failed\nNote: Transient op started\nNote: Transient op finished successfully";
    assert!(FALLBACK_LOG.contains(sequence));
    for (notes, path) in [
        ("", "direct"),
        (
            "Note: Starting dynamic gmin stepping\nNote: Dynamic gmin stepping completed",
            "dynamic gmin stepping",
        ),
        (
            "Note: Starting dynamic gmin stepping\nWarning: Dynamic gmin stepping failed\nNote: Starting true gmin stepping\nNote: True gmin stepping completed",
            "true gmin stepping",
        ),
        (
            "Note: Starting dynamic gmin stepping\nWarning: Dynamic gmin stepping failed\nNote: Starting true gmin stepping\nWarning: True gmin stepping failed\nNote: Starting source stepping\nNote: Source stepping completed",
            "source stepping",
        ),
    ] {
        assert_eq!(
            voice::validate_log(&FALLBACK_LOG.replace(sequence, notes)).expect("completed stage"),
            path
        );
    }
    let wrong_order = FALLBACK_LOG.replace(
        "Note: Starting source stepping",
        "Note: Starting true gmin stepping",
    );
    assert!(voice::validate_log(&wrong_order).is_err());
    for added in [
        "Warning: another warning",
        "Error: failed",
        "Timestep too small",
        "v(light) NaN",
        "Note: Unknown stepping completed",
    ] {
        assert!(
            voice::validate_log(&format!("{FALLBACK_LOG}\n{added}\n")).is_err(),
            "{added}"
        );
    }
    assert!(voice::validate_log("").is_err());
    assert!(voice::validate_log(&FALLBACK_LOG.replace("ngspice-47 done", "")).is_err());
}

#[test]
fn voice_homotopy_gate_rejects_added_singular_matrix() {
    assert!(
        voice::validate_log(&format!(
            "{FALLBACK_LOG}\nWarning: singular matrix: check node x_mvca_photo.light\n"
        ))
        .is_err()
    );
}

#[test]
fn voice_homotopy_gate_rejects_missing_fallback_completion() {
    assert!(
        voice::validate_log(&FALLBACK_LOG.replace("Note: Transient op finished successfully", ""))
            .is_err()
    );
}

#[test]
#[cfg_attr(not(unix), ignore = "Requires the Unix ngspice child CPU limit")]
fn typed_voice_joins_and_runs_five_ms_after_previous_note_release() {
    let Some(ng) =
        plugin_kit_spice::for_test("typed whole voice, five milliseconds after D28 release")
    else {
        return;
    };
    let root = tempfile::tempdir().expect("voice run directory");
    let plot = match voice::five_ms(&ng, root.path()) {
        Ok(plot) => plot,
        Err(error) => panic!(
            "typed voice did not converge: {error}; retained run at {}",
            root.keep().display()
        ),
    };
    assert!(plot.vec("time").len() > (voice::GATE_DURATION / 2e-6).floor() as usize);
    assert!(
        measurements::voltage_at(&plot, "keyboard_key_storage", voice::PREVIOUS_NOTE_HOLD).is_ok()
    );
}

#[test]
fn voice_validation_rejects_nan_short_missing_coarse_and_wrong_rails() {
    let clean = synthetic();
    assert!(voice::validate(&clean, 0.005).is_ok());
    for mutation in 0..7 {
        let mut bad = clean.clone();
        match mutation {
            0 => bad.real[5][5] = f64::NAN,
            1 => {
                for v in &mut bad.real {
                    v.pop();
                }
            }
            2 => {
                bad.real[5].pop();
            }
            3 => bad.names[5] = "missing".into(),
            4 => bad.real[0][5] = bad.real[0][4],
            5 => bad.real[0][5] += 1e-6,
            _ => bad.real[1][5] = 14.9,
        }
        assert!(voice::validate(&bad, 0.005).is_err(), "mutation {mutation}");
    }
    assert!(voice::validate(&clean, f64::NAN).is_err());
}

#[test]
fn voice_runner_fails_on_missing_ngspice() {
    let root = tempfile::tempdir().expect("directory");
    let ng = plugin_kit_spice::Ngspice {
        path: root.path().join("missing-ngspice"),
        version: plugin_kit_spice::REFERENCE.into(),
    };
    assert!(
        voice::run(
            &ng,
            &voice::Setup::default(),
            voice::GATE_DURATION,
            root.path(),
            0
        )
        .is_err()
    );
}

#[test]
fn voice_is_typed_once_and_has_only_the_drawn_normals_and_loads() {
    let deck = voice::deck(&voice::Setup::default()).expect("deck");
    assert!(deck.contains("v_note_key key_pressed 0 PWL(0 5 20m 5 20.01m 0"));
    assert!(voice::Setup::default().key_on_seconds > voice::PREVIOUS_NOTE_RELEASED);
    assert!(
        !deck.contains("i_note_vco1_kick")
            && !deck.contains("i_note_vco2_kick")
            && !deck.contains("i_note_mg_kick")
    );
    assert!(
        !deck.contains(".ic")
            && !deck.contains("uic")
            && !deck.contains("reltol")
            && !deck.contains("trtol")
    );
    for name in ["r_hp_r110 ", "c_hp_c25 ", "r_vca_r42 ", "r_vca_r47 "] {
        assert_eq!(
            deck.lines().filter(|l| l.starts_with(name)).count(),
            1,
            "{name}"
        );
    }
    for normal in ["J9.normal", "J15.normal", "J22.normal"] {
        assert!(!deck.contains(normal));
    }
    assert!(deck.lines().any(|line| line.starts_with("r_mvca_r22 ")));
    for name in ["v_noise_series ", "r_noise_", "r_sh_", "r_wheel_"] {
        assert!(!deck.lines().any(|line| line.starts_with(name)), "{name}");
    }
    assert!(!deck.contains("v_absent_white"));
    assert!(!deck.contains("fixture") && !deck.contains("rload") && !deck.contains("vsecondary"));
}

#[test]
fn plain_voice_contains_exactly_the_twelve_sections_and_modulation_vca() {
    let expected = vec![
        Section::Keyboard,
        Section::Vco1,
        Section::Vco2,
        Section::Ring,
        Section::Mixer,
        Section::TotalModulation,
        Section::HighPass,
        Section::LowPass,
        Section::VcaOutput,
        Section::Eg1,
        Section::Eg2,
        Section::ModulationGenerator,
        Section::ModulationVca,
    ];
    assert_eq!(
        voice::sections(&[]).expect("plain connected sections"),
        expected
    );
}

#[test]
fn cable_reachability_adds_connected_modules_transitively_without_rail_connections() {
    use ms20_lab::patches::Jack::*;
    use voice::Cable;
    let isolated = Cable::new(J19, J2);
    assert_eq!(
        voice::sections(&[isolated]).expect("disconnected cable"),
        voice::sections(&[]).expect("plain")
    );
    let connected = voice::sections(&[isolated, Cable::new(J8, J4), Cable::new(J5, J28)])
        .expect("connected cables");
    assert!(
        connected.contains(&Section::Noise)
            && connected.contains(&Section::SampleHold)
            && connected.contains(&Section::Wheel)
    );
    assert_eq!(connected.len(), 16);
    assert!(voice::sections(&[Cable::new(J34, J26)]).is_err());
}

#[test]
fn audio_conversion_and_wav_fail_on_invalid_data() {
    let clean = synthetic();
    let samples = audio::from_plot(&clean, "signal_output", 0.005).expect("resampling");
    assert_eq!(samples.len(), 480);
    let root = tempfile::tempdir().expect("directory");
    let path = root.path().join("audio.wav");
    audio::write_wav(&path, &samples).expect("write WAV");
    let bytes = std::fs::read(&path).expect("WAV");
    assert_eq!(&bytes[20..24], &[3, 0, 1, 0]);
    assert_eq!(
        u32::from_le_bytes(bytes[24..28].try_into().expect("rate")),
        96_000
    );
    assert_eq!(bytes.len(), 56 + 480 * 4);
    assert!(audio::write_wav(&path, &[f32::NAN]).is_err());
    assert!(audio::remove_dc(&[]).is_err());
    assert!(audio::pitch(&[f32::NAN; 100], 0., 0.001).is_err());
    assert!(audio::from_plot(&clean, "missing", 0.005).is_err());
    assert!(audio::from_plot(&clean, "signal_output", 0.006).is_err());
}

#[test]
fn startup_requires_ten_cycles_within_point_one_percent_and_rejects_invalid_ramps() {
    let time: Vec<_> = (0..=25_000).map(|i| f64::from(i) * 2e-6).collect();
    let wave: Vec<_> = time
        .iter()
        .map(|t| 5. + 2. * (2. * std::f64::consts::PI * 500. * t).sin())
        .collect();
    let clean = Plot {
        name: "startup".into(),
        names: vec!["time".into(), "v(vco1_ramp)".into(), "v(vco2_ramp)".into()],
        real: vec![time, wave.clone(), wave],
        complex: vec![],
    };
    let result = measurements::startup(&clean).expect("steady oscillators");
    assert!(
        (result["vco1_ramp"]["frequency_hz"]
            .as_f64()
            .expect("frequency")
            - 500.)
            .abs()
            < 0.01
    );
    let mut bad = clean.clone();
    bad.real[1].fill(8.);
    assert!(measurements::startup(&bad).is_err());
    let mut bad = clean.clone();
    bad.real[1][50] = f64::NAN;
    assert!(measurements::startup(&bad).is_err());
    let mut bad = clean.clone();
    bad.real[1].pop();
    assert!(measurements::startup(&bad).is_err());
    let mut bad = clean.clone();
    for v in &mut bad.real {
        v.truncate(1000);
    }
    assert!(measurements::startup(&bad).is_err());
    let mut bad = clean.clone();
    for t in &mut bad.real[0] {
        *t += 2e-6 * ((std::f64::consts::PI * 500. * *t).cos() - 1.);
    }
    assert!(
        measurements::startup(&bad).is_err(),
        "alternating periods exceed 0.1 percent"
    );
    assert!(measurements::ramp_pitch(&clean, "vco1_ramp", 0.01, 0.04).is_ok());
    assert!(measurements::ramp_pitch(&clean, "vco1_ramp", 0.01, 0.06).is_err());
    assert!(measurements::ramp_pitch(&clean, "missing", 0.01, 0.04).is_err());
}

#[test]
fn both_envelopes_must_settle_before_the_second_key_press() {
    let time: Vec<_> = (0..=35_000).map(|i| f64::from(i) * 2e-6).collect();
    let mut names = vec!["time".into(), "v(vco1_ramp)".into(), "v(vco2_ramp)".into()];
    let wave: Vec<_> = time
        .iter()
        .map(|t| 5. + 2. * (2. * std::f64::consts::PI * 500. * t).sin())
        .collect();
    let mut real = vec![time.clone(), wave.clone(), wave];
    for name in [
        "eg1_negative",
        "eg1_reverse",
        "eg1_vco",
        "eg1_j12",
        "eg1_mvca",
        "eg2_vca",
        "eg2_vcf",
        "eg2_reverse",
    ] {
        names.push(format!("v({name})"));
        real.push(
            time.iter()
                .map(|t| 2. + 5. * (-(*t - voice::PREVIOUS_NOTE_RELEASED).max(0.) / 0.002).exp())
                .collect(),
        );
    }
    let clean = Plot {
        name: "known startup".into(),
        names,
        real,
        complex: vec![],
    };
    let result = measurements::readiness(&clean, 0.07).expect("released envelopes and steady VCOs");
    let met = result["envelopes"]["eg1"]["condition_met_at_seconds"]
        .as_f64()
        .expect("time");
    assert!((met - (0.002 * 1000_f64.ln() + voice::PREVIOUS_NOTE_RELEASED + 0.01)).abs() < 10e-6);
    assert!(met < 0.07);
    assert!(
        result["oscillators"]["vco1_ramp"]["first_steady_window_seconds"][0]
            .as_f64()
            .expect("first cycle")
            >= voice::PREVIOUS_NOTE_RELEASED
    );
    assert!(
        measurements::readiness(&clean, voice::PREVIOUS_NOTE_RELEASED + 0.01).is_err(),
        "release not confirmed yet"
    );
    let mut bad = clean.clone();
    bad.real[3][100] = f64::NAN;
    assert!(measurements::readiness(&bad, 0.07).is_err());
    let mut bad = clean.clone();
    bad.names[3] = "missing".into();
    assert!(measurements::readiness(&bad, 0.07).is_err());
    let mut bad = clean;
    bad.real[3].pop();
    assert!(measurements::readiness(&bad, 0.07).is_err());
}

#[test]
fn hold_voltage_measurement_requires_finite_complete_coverage() {
    let clean = synthetic();
    assert_eq!(
        measurements::voltage_at(&clean, "vp", 0.001001).expect("interpolation"),
        15.
    );
    assert!(measurements::voltage_at(&clean, "vp", 0.02).is_err());
    assert!(measurements::voltage_at(&clean, "vp", f64::NAN).is_err());
    assert!(measurements::voltage_at(&clean, "missing", 0.001).is_err());
    let mut bad = clean.clone();
    bad.real[1][1] = f64::NAN;
    assert!(measurements::voltage_at(&bad, "vp", 0.001).is_err());
    let mut bad = clean;
    bad.real[1].pop();
    assert!(measurements::voltage_at(&bad, "vp", 0.001).is_err());
}

#[test]
fn output_pitch_and_envelope_recover_a_known_modulated_carrier() {
    let rate = f64::from(audio::RATE);
    let samples: Vec<_> = (0..48_000)
        .map(|i| {
            let t = f64::from(i) / rate;
            let a = if t < 0.05 {
                0.
            } else if t < 0.10 {
                (t - 0.05) / 0.05
            } else if t < 0.15 {
                1. - (t - 0.10) / 0.10
            } else if t < 0.30 {
                0.5
            } else if t < 0.35 {
                0.5 * (1. - (t - 0.30) / 0.05)
            } else {
                0.
            };
            (0.123 + a * (2. * std::f64::consts::PI * 500. * t).sin()) as f32
        })
        .collect();
    let (pitch, spread, periods) = audio::pitch(&samples, 0.20, 0.29).expect("known carrier");
    assert!((pitch - 500.).abs() < 0.01 && spread < 1e-5 && periods >= 40);
    let (periodic, correlation, cycles) =
        audio::periodic_pitch(&samples, 0.20, 0.29).expect("periodic carrier");
    assert!((periodic - 500.).abs() < 0.01 && correlation > 0.99 && cycles >= 40);
    let env = measurements::envelope(&samples, 500., 0.05, 0.30).expect("known envelope");
    assert!((env["attack_10_to_90_seconds"].as_f64().expect("attack") - 0.04).abs() < 0.003);
    assert!((env["release_90_to_10_seconds"].as_f64().expect("release") - 0.04).abs() < 0.003);
    assert!((env["sustain_to_peak"].as_f64().expect("sustain") - 0.5).abs() < 0.03);
    assert!(
        env["decay_to_within_10_percent_of_sustain_seconds"]
            .as_f64()
            .expect("decay")
            > 0.04
    );
    assert!(
        env["release_60_db_after_key_off_seconds"]
            .as_f64()
            .expect("tail")
            < 0.06
    );
    assert!(measurements::envelope(&samples[..1000], 500., 0.05, 0.30).is_err());
    assert!(measurements::envelope(&samples, f64::NAN, 0.05, 0.30).is_err());
    let mut bad = samples;
    bad[20] = f32::NAN;
    assert!(measurements::envelope(&bad, 500., 0.05, 0.30).is_err());
}

#[test]
fn periodic_pitch_recovers_a_complex_wave_with_extra_mean_crossings() {
    let rate = f64::from(audio::RATE);
    let y: Vec<_> = (0..24_000)
        .map(|i| {
            let p = 2. * std::f64::consts::PI * 550. * f64::from(i) / rate;
            (p.sin() + 1.2 * (2. * p).sin() + 0.8 * (3. * p).sin()) as f32
        })
        .collect();
    let (hz, confidence, cycles) = audio::periodic_pitch(&y, 0., 0.25).expect("complex wave");
    assert!((hz - 550.).abs() < 0.5 && confidence > 0.99 && cycles >= 130);
    assert!((audio::pitch(&y, 0., 0.25).expect("mean crossings").0 - 550.).abs() > 100.);
    assert!(audio::periodic_pitch(&y, 0., 0.3).is_err());
    assert!(audio::periodic_pitch(&[0.; 24_000], 0., 0.25).is_err());
    let mut bad = y;
    bad[30] = f32::NAN;
    assert!(audio::periodic_pitch(&bad, 0., 0.25).is_err());
}

#[test]
fn voice_builds_the_calibrated_options_only_when_asked() {
    use ms20_circuit::{Trims, circuit::Build};
    let drawing = voice::deck(&voice::Setup::default()).expect("drawing");
    let explicit = voice::deck(&voice::Setup {
        build: Build::DRAWING,
        ..Default::default()
    })
    .expect("explicit drawing");
    assert_eq!(drawing, explicit);
    // The lines a deck has that the drawing's lacks, and the drawing's it lacks.
    let changed = |deck: &str| -> (Vec<String>, Vec<String>) {
        let a: std::collections::BTreeSet<_> = deck.lines().collect();
        let b: std::collections::BTreeSet<_> = drawing.lines().collect();
        (
            a.difference(&b).map(|l| l.to_string()).collect(),
            b.difference(&a).map(|l| l.to_string()).collect(),
        )
    };
    // D87, D89, D90: R91 and R129 at 430 kΩ, R69 at 20 kΩ and VCO 2's saw through 100 kΩ (the default
    // panel selects VCO 2's saw), and nothing else until the calibrated trims are paired.
    let resistors = voice::deck(&voice::Setup {
        build: Build::REFERENCE_2026_11_06,
        ..Default::default()
    })
    .expect("calibrated parts");
    let (added, removed) = changed(&resistors);
    let has = |prefix: &str, value: &str| {
        added
            .iter()
            .any(|l| l.starts_with(prefix) && l.contains(value))
    };
    assert!(
        has("r_hp_r91 ", " 4.3e5 ") && has("r_lp_r129 ", " 4.3e5 "),
        "{added:?}"
    );
    assert!(has("r_vco2_r69 ", " 2e4 "), "{added:?}");
    assert!(
        has(
            "r_mixer_saw2_series_reference vco2_saw mixer_saw2_series ",
            " 1e5 "
        ),
        "{added:?}"
    );
    assert!(
        has("r_mixer_sw_4_signal mixer_saw2_series wave2 ", ""),
        "{added:?}"
    );
    assert_eq!(added.len(), 5, "{added:?}");
    assert_eq!(removed.len(), 4, "{removed:?}");
    let calibrated = voice::deck(&voice::Setup {
        build: Build::REFERENCE_2026_11_06,
        trims: Trims::REFERENCE_2026_11_06,
        ..Default::default()
    })
    .expect("calibrated");
    let (added, removed) = changed(&calibrated);
    assert_eq!(
        (added.len(), removed.len()),
        (9, 8),
        "{added:?} {removed:?}"
    );
    // Older saved setups have no build and read as the drawing.
    let mut saved = serde_json::to_value(voice::Setup::default()).expect("json");
    saved.as_object_mut().expect("object").remove("build");
    let read: voice::Setup = serde_json::from_value(saved).expect("old setup");
    assert_eq!(read.build, Build::DRAWING);
}
