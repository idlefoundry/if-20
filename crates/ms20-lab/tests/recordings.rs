use ms20_lab::measurements;
use serde_json::Value;
use std::f64::consts::PI;
fn number(v: &Value, key: &str) -> f64 {
    v[key].as_f64().expect(key)
}
fn signal(kind: &str) -> Vec<f64> {
    (0..48000)
        .map(|i| {
            let p = (i as f64 * 100. / 48000.).fract();
            match kind {
                "saw" => 2. * p - 1.,
                "triangle" => 1. - 4. * (p - 0.5).abs(),
                "pulse" => {
                    if p < 0.25 {
                        1.
                    } else {
                        -1.
                    }
                }
                _ => (2. * PI * p).sin(),
            }
        })
        .collect()
}
#[test]
fn recording_pitch_harmonics_and_shapes_recover_synthetic_waves_independent_of_gain() {
    for kind in ["saw", "triangle", "pulse"] {
        let y = signal(kind);
        let f = measurements::sampled_pitch(&y, 48000., 80., 120.).expect("pitch");
        assert!((1200. * (f / 100.).log2()).abs() < 0.01);
        let h = measurements::harmonic_ratios(&y, 48000., f).expect("harmonics");
        assert_eq!(h.as_array().expect("array").len(), 20);
        let s = measurements::waveform_shape(&y, 48000., f, kind).expect("shape");
        match kind {
            "saw" => {
                assert!(number(&s, "ramp_r_squared") > 0.9999);
                assert!(number(&s, "reset_10_to_90_seconds") < 2. / 48000.);
                assert!((h[1]["relative_db"].as_f64().expect("second") + 6.0206).abs() < 0.02);
            }
            "triangle" => {
                assert!(number(&s, "symmetry_error") < 0.003);
                assert!((h[2]["relative_db"].as_f64().expect("third") + 19.0848).abs() < 0.02);
            }
            _ => {
                assert!((number(&s, "positive_duty") - 0.25).abs() < 0.003);
            }
        }
        let scaled: Vec<_> = y.iter().map(|x| x * 0.17 + 2.).collect();
        let other = measurements::waveform_shape(&scaled, 48000., f, kind).expect("scaled shape");
        for key in ["ramp_r_squared", "symmetry_error", "positive_duty"] {
            if s.get(key).is_some() {
                assert!((number(&s, key) - number(&other, key)).abs() < 1e-8);
            }
        }
    }
}
#[test]
fn harmonics_mark_above_nyquist_and_do_not_hide_short_or_nan_input() {
    let y = signal("saw");
    let h = measurements::harmonic_ratios(&y, 48000., 2000.).expect("harmonics");
    assert!(h[11]["relative_db"].is_null());
    assert_eq!(h[11]["status"], "at or above Nyquist");
    for bad in [&y[..16], &[f64::NAN; 48000], &[0.; 48000]] {
        assert!(measurements::harmonic_ratios(bad, 48000., 100.).is_err());
    }
}
#[test]
fn cycle_track_follows_a_known_pulse_width_sweep() {
    let y: Vec<_> = (0..48000)
        .map(|i| {
            let t = i as f64 / 48000.;
            if (t * 100.).fract() < 0.1 + 0.3 * t {
                1.
            } else {
                -1.
            }
        })
        .collect();
    let track = measurements::cycle_track(&y, 48000., 100.).expect("sweep");
    let rows = track.as_array().expect("rows");
    assert!((number(&rows[0], "positive_duty") - 0.1).abs() < 0.02);
    assert!((number(rows.last().expect("last"), "positive_duty") - 0.4).abs() < 0.02);
}
#[test]
fn spectrogram_recovers_a_chirp_and_flags_the_window_width() {
    let y: Vec<_> = (0..48000)
        .map(|i| {
            let t = i as f64 / 48000.;
            (2. * PI * (1000. * t + 100. * t * t)).sin()
        })
        .collect();
    let peaks = measurements::spectral_peak_track(&y, 48000., 4096, 2048).expect("chirp");
    for row in peaks["frames"].as_array().expect("frames") {
        assert!((number(row, "peak_hz") - 1000. - 200. * number(row, "time_seconds")).abs() < 3.);
        assert!(number(row, "apparent_width_hz") > 0.);
    }
    let sine: Vec<_> = (0..48000)
        .map(|i| (2. * PI * 1000. * i as f64 / 48000.).sin())
        .collect();
    let peak = measurements::spectral_peak_track(&sine, 48000., 4096, 2048).expect("sine");
    assert_eq!(peak["frames"][0]["window_limited"], true);
}
#[test]
fn noise_density_slope_distinguishes_white_and_pink_synthetic_spectra() {
    let n = 131072;
    let rate = 48000.;
    for exponent in [0., -0.5] {
        let mut real = vec![0.; n];
        let mut imag = vec![0.; n];
        let mut state = 173_u64;
        for k in 1..n / 2 {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            let phase = (state >> 11) as f64 / (1_u64 << 53) as f64 * 2. * PI;
            let amplitude = (k as f64).powf(exponent);
            real[k] = amplitude * phase.cos();
            real[n - k] = real[k];
            imag[k] = amplitude * phase.sin();
            imag[n - k] = -imag[k];
        }
        plugin_kit_analysis::fft::fft(&mut real, &mut imag);
        for x in &mut real {
            *x /= n as f64;
        }
        let slope = number(
            &measurements::noise_slope(&real, rate).expect("noise"),
            "density_slope_db_per_octave",
        );
        assert!((slope - exponent * 6.0206).abs() < 0.15, "{slope}");
    }
}
#[test]
fn all_recording_measures_reject_nan_short_silent_and_invalid_rate() {
    let y = signal("saw");
    let mut nan = y.clone();
    nan[100] = f64::NAN;
    for bad in [&y[..8], nan.as_slice(), &[0.; 48000]] {
        assert!(measurements::sampled_pitch(bad, 48000., 80., 120.).is_err());
        assert!(measurements::waveform_shape(bad, 48000., 100., "saw").is_err());
        assert!(measurements::cycle_track(bad, 48000., 100.).is_err());
        assert!(measurements::spectral_peak_track(bad, 48000., 4096, 2048).is_err());
        assert!(measurements::noise_slope(bad, 48000.).is_err());
    }
    assert!(measurements::sampled_pitch(&y, f64::NAN, 80., 120.).is_err());
    assert!(measurements::sampled_pitch(&y, 48000., f64::NAN, 120.).is_err());
    assert!(measurements::waveform_shape(&y, 48000., f64::NAN, "saw").is_err());
    assert!(measurements::cycle_track(&y, 48000., f64::NAN).is_err());
    assert!(measurements::spectral_peak_track(&y, 48000., 1023, 0).is_err());
    assert!(measurements::noise_slope(&y, 0.).is_err());
}

#[test]
fn fundamental_selection_rejects_the_octave_trap_and_shape_measures_asymmetry() {
    let y: Vec<_> = (0..48000)
        .map(|i| {
            let t = i as f64 / 48000.;
            (2. * PI * 100. * t).sin() + 3. * (2. * PI * 200. * t).sin()
        })
        .collect();
    let f = measurements::sampled_pitch(&y, 48000., 60., 250.).expect("weak fundamental");
    assert!((f - 100.).abs() < 0.001);
    let asymmetric: Vec<_> = (0..48000)
        .map(|i| {
            let p = (i as f64 * 100. / 48000.).fract();
            if p < 0.3 { p / 0.3 } else { (1. - p) / 0.7 }
        })
        .collect();
    let s = measurements::waveform_shape(&asymmetric, 48000., 100., "triangle")
        .expect("asymmetric triangle");
    assert!((number(&s, "rise_fraction") - 0.3).abs() < 0.003);
    let reset: Vec<_> = (0..48000)
        .map(|i| {
            let p = (i as f64 * 100. / 48000.).fract();
            if p < 0.98 { p / 0.98 } else { (1. - p) / 0.02 }
        })
        .collect();
    let s = measurements::waveform_shape(&reset, 48000., 100., "saw").expect("finite reset");
    assert!((number(&s, "reset_10_to_90_seconds") - 0.00016).abs() < 2. / 48000.);
    let mut nonlinear = signal("saw");
    for x in &mut nonlinear {
        *x = x.signum() * x.abs().powi(3);
    }
    let s = measurements::waveform_shape(&nonlinear, 48000., 100., "saw").expect("nonlinear saw");
    assert!(number(&s, "ramp_r_squared") < 0.98);
}

#[test]
fn high_note_fractional_period_does_not_select_two_cycles() {
    let rate = 44100.;
    let frequency = 4191.73;
    let y: Vec<_> = (0..17640)
        .map(|i| {
            let phase = 2. * PI * frequency * i as f64 / rate;
            // A band-limited saw has only five available harmonics at this rate.
            (1..=5)
                .map(|h| (phase * h as f64).sin() / h as f64)
                .sum::<f64>()
        })
        .collect();
    let f = measurements::sampled_pitch(&y, rate, 1674., 4814.).expect("high note");
    assert!((1200. * (f / frequency).log2()).abs() < 0.01);
}
#[test]
fn reset_uses_its_local_jump_when_ac_coupling_moves_the_wave_maximum() {
    let original = signal("saw");
    let mut filtered = Vec::new();
    let mut previous = 0.;
    let mut out = 0.;
    let alpha = (-1_f64 / (48000. * 0.002)).exp();
    for x in original {
        out = alpha * (out + x - previous);
        previous = x;
        filtered.push(out);
    }
    let shape = measurements::waveform_shape(&filtered[4800..], 48000., 100., "saw")
        .expect("AC-coupled saw");
    assert!(number(&shape, "reset_10_to_90_seconds") < 2. / 48000.);
    assert!(number(&shape, "reset_jump_fraction_of_cycle_swing") > 0.5);
}
#[test]
fn banded_spectrogram_recovers_modulation_beneath_an_audio_component() {
    let y: Vec<_> = (0..2000)
        .map(|i| {
            let t = i as f64 / 200.;
            (2. * PI * 7. * t).sin() + 4. * (2. * PI * 40. * t).sin()
        })
        .collect();
    let peaks = measurements::spectral_peak_track_in_band(&y, 200., 512, 256, 1., 20.)
        .expect("banded spectrum");
    for row in peaks["frames"].as_array().expect("rows") {
        assert!((number(row, "peak_hz") - 7.).abs() < 0.03);
    }
    assert!(measurements::spectral_peak_track_in_band(&y, 200., 512, 256, f64::NAN, 20.).is_err());
    assert!(measurements::spectral_peak_track_in_band(&y[..10], 200., 512, 256, 1., 20.).is_err());
    assert!(
        measurements::spectral_peak_track_in_band(&[f64::NAN; 2000], 200., 512, 256, 1., 20.)
            .is_err()
    );
}

#[test]
fn resonance_ridge_tracks_a_sweep_below_a_stronger_input_tone() {
    let rate = 44100.;
    let y: Vec<_> = (0..66150)
        .map(|i| {
            let t = i as f64 / rate;
            4. * (2. * PI * 127. * t).sin() + (2. * PI * 18000. / 3. * (1. - (-3. * t).exp())).sin()
        })
        .collect();
    let ridge = measurements::resonance_ridge(&y, rate, 2048, 1024, 1000., 20000.).expect("ridge");
    assert!(ridge["frames"].as_array().expect("rows").len() > 40);
    for row in ridge["frames"].as_array().expect("rows") {
        let expected = 18000. * (-3. * number(row, "time_seconds")).exp();
        assert!(
            (number(row, "peak_hz") / expected - 1.).abs() < 0.08,
            "{row}"
        );
    }
    assert!(measurements::resonance_ridge(&y[..10], rate, 2048, 1024, 1000., 20000.).is_err());
    assert!(
        measurements::resonance_ridge(&[f64::NAN; 4096], rate, 2048, 1024, 1000., 20000.).is_err()
    );
}

#[test]
fn recording_driver_checks_hashes_short_wavs_note_gaps_and_missing_tools() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = std::process::Command::new("python3")
        .arg("-B")
        .arg(root.join("scripts/test-measure-recordings.py"))
        .output()
        .expect("required Python driver test tool");
    assert!(
        output.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}
#[test]
fn recording_sources_regenerate_committed_data_and_tables() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let cache = std::env::var_os("MS20_RECORDINGS_CACHE")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            std::path::PathBuf::from(std::env::var_os("HOME").expect("source cache home"))
                .join(".cache/ms20-sources")
        });
    let manifest = std::fs::read_to_string(root.join("docs/circuit/sources/recordings.tsv"))
        .expect("manifest");
    let present = manifest
        .lines()
        .skip(1)
        .all(|line| cache.join(line.split('\t').next().expect("path")).is_file());
    if !present && std::env::var_os("MS20_REQUIRE_RECORDINGS").is_none() {
        eprintln!(
            "Skipping private recordings: sources absent; set MS20_REQUIRE_RECORDINGS=1 to require them."
        );
        return;
    }
    let output = std::process::Command::new("python3")
        .arg("-B")
        .arg(root.join("scripts/measure-recordings.py"))
        .arg("--binary")
        .arg(env!("CARGO_BIN_EXE_measure-recording"))
        .arg("--cache")
        .arg(cache)
        .arg("--check")
        .output()
        .expect("required recording regeneration tool");
    assert!(
        output.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn pulse_edge_tracking_keeps_one_cycle_through_ac_coupling_and_fade() {
    let rate = 44100.;
    let frequency = 65.;
    let mut y = Vec::new();
    let mut previous = 0.;
    let mut out = 0.;
    let alpha = (-1_f64 / (rate * 0.004)).exp();
    for i in 0..88200 {
        let t = i as f64 / rate;
        let duty = 0.4 + 0.2 * t;
        let input = if (t * frequency).fract() < duty {
            1.
        } else {
            -1.
        };
        out = alpha * (out + input - previous);
        previous = input;
        y.push(out * (-t).exp());
    }
    let track = measurements::cycle_track(&y, rate, frequency).expect("coupled sweep");
    for row in track.as_array().expect("rows") {
        assert!(
            (number(row, "frequency_hz") / frequency - 1.).abs() < 0.003,
            "{row}"
        );
    }
}

#[test]
fn finite_reset_ramp_linearity_excludes_the_next_reset() {
    let y: Vec<_> = (0..48000)
        .map(|i| {
            let p = (i as f64 * 100. / 48000.).fract();
            if p < 0.8 { p / 0.8 } else { (1. - p) / 0.2 }
        })
        .collect();
    let shape = measurements::waveform_shape(&y, 48000., 100., "saw").expect("long reset");
    assert!(number(&shape, "ramp_r_squared") > 0.9999, "{shape}");
    assert!(number(&shape, "ramp_normalized_rms_error") < 0.001);
    assert!((number(&shape, "reset_10_to_90_seconds") - 0.0016).abs() < 2. / 48000.);
}
