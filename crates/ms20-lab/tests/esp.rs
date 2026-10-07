use ms20_lab::{aux, esp};
use plugin_kit_spice::Plot;
use std::path::PathBuf;
fn cache() -> PathBuf {
    std::env::var_os("MS20_AUX_CACHE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/aux-runs"))
}
fn near(value: f64, target: f64, fraction: f64) {
    assert!(
        value.is_finite()
            && target.is_finite()
            && (value - target).abs() <= target.abs() * fraction,
        "{value} != {target}"
    );
}
#[test]
fn esp_audio_poles_and_cutoffs_follow_the_drawn_components_for_both_c5_readings() {
    let Some(ng) = plugin_kit_spice::for_test("ESP audio") else {
        return;
    };
    let rows = esp::audio_measurements(&ng, &cache()).expect("audio measurements");
    eprintln!("{}", serde_json::to_string_pretty(&rows).expect("JSON"));
    assert_eq!(rows.len(), 4);
    for row in rows {
        let r = if row.low_cut_fraction == 0.0 {
            102000.0
        } else {
            2000.1
        };
        let hp = 1.0 / (std::f64::consts::TAU * r * 33e-9);
        let lp = 1.0 / (std::f64::consts::TAU * r * 15e-9);
        near(row.low_cut_pole_hz, hp, 1e-12);
        near(row.high_cut_pole_one_hz, lp, 1e-12);
        near(
            row.low_cut_minus3db_hz,
            hp * (1.0 + 2.0_f64.sqrt()).sqrt(),
            0.02,
        );
        let second = if row.c5_nf == 150.0 {
            lp / 10.0_f64.sqrt()
        } else {
            lp
        };
        near(row.high_cut_pole_two_hz, second, 1e-12);
        if row.c5_nf == 15.0 {
            near(
                row.high_cut_minus3db_hz,
                lp * (2.0_f64.powf(0.25) - 1.0).sqrt(),
                0.02,
            );
        } else {
            // With C5 150n/C7 15n the cascade's squared denominator,
            // in z=f/f_first, is (1+z^2)^2 * ((1-10*z^2)^2+4*z^2).
            // The falling -3 dB crossing is where that expression equals 2.
            let (mut low, mut high): (f64, f64) = (1.0 / 10.0_f64.sqrt(), 1.0);
            for _ in 0..70 {
                let z = (low + high) * 0.5;
                let denominator =
                    (1.0 + z * z).powi(2) * ((1.0 - 10.0 * z * z).powi(2) + 4.0 * z * z);
                if denominator < 2.0 {
                    low = z;
                } else {
                    high = z;
                }
            }
            near(row.high_cut_minus3db_hz, lp * (low + high) * 0.5, 0.02);
        }
        assert!(
            row.high_cut_minus3db_hz.is_finite()
                && row.high_cut_minus3db_hz > 0.0
                && row.jack_gain_1khz.is_finite()
                && row.jack_gain_1khz > 0.0
        );
    }
}
#[test]
fn esp_tone_burst_matches_the_drawing_discharge_and_trigger_levels() {
    let Some(ng) = plugin_kit_spice::for_test("ESP burst") else {
        return;
    };
    let b = esp::burst(&ng, &cache()).expect("tone burst");
    eprintln!("{}", serde_json::to_string_pretty(&b).expect("JSON"));
    // R3 22k and C1 1u, PDF p.6; p.2 trigger +5V to ground.
    near(b.discharge_tau_seconds, 0.022, 0.03);
    near(b.trigger_rest_v, 5.0, 0.06);
    near(b.trigger_released_v, 5.0, 0.06);
    assert!(b.trigger_active_v.is_finite() && b.trigger_active_v.abs() < 0.05);
    assert!(b.envelope_peak_v.is_finite() && b.envelope_peak_v > 0.0 && b.envelope_peak_v <= 5.0);
    assert!(b.acquisition_seconds.is_finite() && (0.0..0.1).contains(&b.acquisition_seconds));
}

#[test]
fn esp_frequency_outputs_show_proportional_tracking_and_the_default_passband_limit() {
    let Some(ng) = plugin_kit_spice::for_test("ESP frequency") else {
        return;
    };
    let rows: Vec<_> = [50.0, 100.0, 500.0, 1000.0, 2500.0]
        .into_iter()
        .map(|hz| esp::frequency(&ng, hz, &cache()).expect("tone measurement"))
        .collect();
    eprintln!("{}", serde_json::to_string_pretty(&rows).expect("JSON"));
    // PDF p.2: frequency proportional to voltage, CV OUT 0..8.4 V.
    // Compare signal above its untrimmed quiescent offset. Each final mean
    // must settle to 1 mV; three such means bound the 2:1 comparison to 3 mV.
    let signal = |i: usize| rows[i].cv_mean_v - rows[i].cv_quiescent_v;
    assert!((signal(1) - 2.0 * signal(0)).abs() <= 0.003);
    // The drawn R29 220k / R30 1k feedback gives this rail-bounded
    // hysteresis interval; a filtered signal within it cannot toggle IC2.a.
    let threshold = 15.0 * 1000.0 / 221000.0;
    for (i, r) in rows.iter().enumerate() {
        assert!(
            [
                r.cv_mean_v,
                r.cv_minimum_v,
                r.cv_maximum_v,
                r.cv_quiescent_v,
                r.filter_minimum_v,
                r.filter_maximum_v,
                r.zero_minimum_v,
                r.zero_maximum_v,
                r.logic_mean_v,
                r.cv_slope_v_per_hz
            ]
            .iter()
            .all(|v| v.is_finite())
        );
        assert!((0.0..=8.4).contains(&signal(i)));
        assert!(r.cv_maximum_v - r.cv_quiescent_v <= 8.4);
        if i < 2 {
            assert!(r.filter_minimum_v < -threshold && r.filter_maximum_v > threshold);
            assert!(r.zero_minimum_v < 0.0 && r.zero_maximum_v > 0.0);
        } else {
            assert!(r.filter_minimum_v > -threshold && r.filter_maximum_v < threshold);
            // Within R29/R30's hysteresis band either DC latch state is valid.
            // A stationary collector must stay on one side of ground throughout.
            assert!(r.zero_maximum_v < 0.0 || r.zero_minimum_v > 0.0);
            assert!(r.zero_maximum_v - r.zero_minimum_v < 0.001);
            assert!(signal(i).abs() < 0.001);
        }
    }
}

#[test]
fn esp_converter_tracks_from_the_hysteresis_boundary_to_the_manual_cv_range() {
    let Some(ng) = plugin_kit_spice::for_test("ESP converter range") else {
        return;
    };
    let mut rows = Vec::new();
    // Independent fixture frequencies and complete-cycle timing pulse counts.
    for (hz, expected_pulses) in [
        (10.5, 0),
        (10.6, 6),
        (50.0, 10),
        (100.0, 20),
        (500.0, 100),
        (1000.0, 200),
        (1150.0, 230),
    ] {
        let row = esp::converter_frequency(&ng, hz, &cache()).expect("converter measurement");
        eprintln!("{}", serde_json::to_string(&row).expect("JSON"));
        let r = &row.response;
        assert!(
            [
                r.cv_mean_v,
                r.cv_minimum_v,
                r.cv_maximum_v,
                r.cv_quiescent_v,
                r.cv_slope_v_per_hz,
                row.cv_drive_mean_v,
                row.settling_difference_v
            ]
            .iter()
            .all(|v| v.is_finite())
        );
        assert!(row.settling_difference_v.abs() <= 0.001);
        assert_eq!(row.logic_rising_edges, expected_pulses);
        if expected_pulses == 0 {
            assert!(row.detected_frequency_hz.is_none());
            assert!((r.cv_mean_v - r.cv_quiescent_v).abs() < 0.001);
            // R29 220k / R30 1k and the reached low collector set the
            // negative threshold; the filtered tone never crosses it.
            assert!(r.filter_minimum_v > r.zero_minimum_v * 1000.0 / 221000.0);
        } else {
            let detected = row.detected_frequency_hz.expect("comparator must follow");
            assert!(detected.is_finite() && detected > 0.0);
            // Two interpolated crossings may each move by one 5 us sample.
            assert!((detected.recip() - hz.recip()).abs() <= 10e-6);
            assert!(r.zero_minimum_v < 0.0 && r.zero_maximum_v > 0.0);
            // PDF p.2 gives CV OUT 0..8.4 V, without an accuracy or slope.
            assert!((0.0..=8.4).contains(&r.cv_mean_v));
        }
        rows.push(row);
    }
    // Existing 1 mV mean-settling budget gives 3 mV for this 2:1 relation.
    let signal = |i: usize| rows[i].response.cv_mean_v - rows[i].response.cv_quiescent_v;
    assert!((signal(3) - 2.0 * signal(2)).abs() <= 0.003);
    let reference_slope = signal(3) / 100.0;
    // Declared 1% model reproduction budget through 1 kHz, not a manual tolerance.
    for row in &rows[1..=5] {
        let r = &row.response;
        near(
            (r.cv_mean_v - r.cv_quiescent_v) / r.frequency_hz,
            reference_slope,
            0.01,
        );
    }
    for pair in rows[1..].windows(2) {
        assert!(pair[1].response.cv_mean_v > pair[0].response.cv_mean_v);
    }
    // The final checked point covers at least 99% of the manual's voltage range.
    assert!(rows[6].response.cv_mean_v >= 0.99 * 8.4);
}
#[test]
fn esp_measurement_guards_reject_nan_short_missing_and_coarse_vectors() {
    let time: Vec<_> = (0..=1000).map(|i| f64::from(i) * 5e-6).collect();
    let clean = Plot {
        name: "guard".into(),
        names: vec![
            "time".into(),
            "vp".into(),
            "vn".into(),
            "raw".into(),
            "out".into(),
        ],
        real: vec![
            time,
            vec![15.0; 1001],
            vec![-15.0; 1001],
            vec![18.0; 1001],
            vec![0.0; 1001],
        ],
        complex: vec![],
    };
    assert!(esp::validate_transient(&clean, 0.005, 5e-6).is_ok());
    for i in 0..clean.real.len() {
        let mut bad = clean.clone();
        bad.real[i][5] = f64::NAN;
        assert!(esp::validate_transient(&bad, 0.005, 5e-6).is_err());
    }
    let mut bad = clean.clone();
    for y in &mut bad.real {
        y.pop();
    }
    assert!(esp::validate_transient(&bad, 0.005, 5e-6).is_err());
    let mut bad = clean.clone();
    bad.names[0] = "wrong".into();
    assert!(esp::validate_transient(&bad, 0.005, 5e-6).is_err());
    let mut bad = clean.clone();
    bad.real[0][5] = bad.real[0][4];
    assert!(esp::validate_transient(&bad, 0.005, 5e-6).is_err());
    let mut bad = clean;
    bad.real[0][5] += 1e-6;
    assert!(esp::validate_transient(&bad, 0.005, 5e-6).is_err());
    assert!(esp::validate_ac(&bad).is_err());
}
#[test]
fn esp_measurements_fail_on_missing_tool_and_invalid_tones() {
    let tmp = tempfile::tempdir().expect("directory");
    let ng = plugin_kit_spice::Ngspice {
        path: tmp.path().join("missing"),
        version: plugin_kit_spice::REFERENCE.into(),
    };
    assert!(esp::preamp_gain(&ng, 0.5, tmp.path()).is_err());
    assert!(esp::converter_frequency(&ng, 100.0, tmp.path()).is_err());
    for f in [f64::NAN, 0.0, 49.0, 2501.0] {
        assert!(esp::frequency(&ng, f, tmp.path()).is_err());
    }
    for f in [f64::NAN, 0.0, 0.5, 20001.0] {
        assert!(esp::converter_frequency(&ng, f, tmp.path()).is_err());
    }
    assert!(aux::run_esp_cached(&ng, "", &[], tmp.path()).is_err());
}

#[test]
fn esp_ac_guard_rejects_nonfinite_short_missing_and_wrong_frequency_grid() {
    let frequency: Vec<_> = (0..=1000)
        .map(|i| 10.0_f64.powf(f64::from(i) / 200.0))
        .collect();
    let clean = Plot {
        name: "AC guard".into(),
        names: vec!["frequency".into(), "out".into()],
        real: vec![frequency.clone(), vec![1.0; 1001]],
        complex: vec![
            frequency.iter().map(|f| (*f, 0.0)).collect(),
            vec![(1.0, 0.0); 1001],
        ],
    };
    assert!(esp::validate_ac(&clean).is_ok());
    for i in 0..clean.complex.len() {
        for imaginary in [false, true] {
            let mut bad = clean.clone();
            if imaginary {
                bad.complex[i][5].1 = f64::NAN;
            } else {
                bad.complex[i][5].0 = f64::NAN;
                bad.real[i][5] = f64::NAN;
            }
            assert!(esp::validate_ac(&bad).is_err());
        }
    }
    let mut bad = clean.clone();
    for v in &mut bad.real {
        v.pop();
    }
    for v in &mut bad.complex {
        v.pop();
    }
    assert!(esp::validate_ac(&bad).is_err());
    let mut bad = clean.clone();
    bad.names[0] = "wrong".into();
    assert!(esp::validate_ac(&bad).is_err());
    let mut bad = clean;
    bad.real[0][500] *= 1.001;
    bad.complex[0][500].0 = bad.real[0][500];
    assert!(esp::validate_ac(&bad).is_err());
}

#[test]
fn esp_preamp_gain_follows_the_drawn_level_track_feedback_and_coupling() {
    let Some(ng) = plugin_kit_spice::for_test("ESP preamp gain") else {
        return;
    };
    // Independent ideal-amplifier calculation at 1 kHz from PDF p.6:
    // R51 2.2k, VR7 1M, R53 1M, C17 100p, C15/C16 1u,
    // R50 10k and R49 220k. The complex midpoint/output ratio is
    // s*C16 / (s*C16 + 1/VR7_upper + 1/(R50 + 1/(s*C15))).
    // First gain = -1 / ((R51+VR7_lower)*(1/R53+s*C17+ratio/VR7_upper)).
    // The 5% bound allows finite gain and output loading away from mute.
    // At mute, the 0.1-ohm upper end makes finite virtual-ground error
    // comparable with the capacitor feedthrough, so the ideal second gain
    // is inapplicable. Its drawn inverting gain of 22 still bounds the output.
    for (setting, first_target, amp_target) in [
        (0.0, 0.0001587913085, None),
        (0.5, 0.6484227363, Some(14.25800592)),
        (1.0, 216.3624453, Some(4757.5520973)),
    ] {
        let (first, amp) = esp::preamp_gain(&ng, setting, &cache()).expect("preamp sweep");
        eprintln!("SIG LEVEL {setting}: first {first}, amplifier {amp}");
        near(first, first_target, 0.05);
        if let Some(target) = amp_target {
            near(amp, target, 0.05);
        } else {
            assert!(amp.is_finite() && amp >= 0.0 && amp <= first * 22.0);
        }
    }
}
