use ms20_lab::{audio, voice};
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

#[test]
fn typed_voice_joins_and_runs_five_ms() {
    let Some(ng) = plugin_kit_spice::for_test("typed whole voice, five milliseconds") else {
        return;
    };
    let root = tempfile::tempdir().expect("voice run directory");
    let plot = voice::five_ms(&ng, root.path()).expect("typed voice converges");
    assert!(plot.vec("time").len() >= 2501);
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
    assert!(voice::five_ms(&ng, root.path()).is_err());
}

#[test]
fn voice_is_typed_once_and_has_only_the_drawn_normals_and_loads() {
    let deck = voice::deck(&voice::Setup::default()).expect("deck");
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
    assert!(!deck.contains("fixture") && !deck.contains("rload") && !deck.contains("vsecondary"));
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
