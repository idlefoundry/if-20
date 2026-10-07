use ms20_lab::pitch;
use plugin_kit_spice::Plot;
use std::path::PathBuf;

fn cache() -> PathBuf {
    std::env::var_os("MS20_PITCH_CACHE")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/pitch-runs")
        })
}
#[test]
fn each_pitch_section_and_all_six_together_converge_for_five_ms() {
    let Some(ng) = plugin_kit_spice::for_test("typed pitch convergence") else {
        return;
    };
    for section in pitch::SECTIONS {
        eprintln!(
            "5 ms isolated {} on {}",
            section.id(),
            ms20_lab::power::machine()
        );
        let plot = pitch::run(&ng, &[section], &cache())
            .unwrap_or_else(|e| panic!("{}: {e}", section.title()));
        eprintln!("{}: {} accepted points", section.id(), plot.real[0].len());
    }
    let plot = pitch::run(&ng, &pitch::SECTIONS, &cache()).expect("joined pitch side");
    eprintln!("joined: {} accepted points", plot.real[0].len());
}
#[test]
fn convergence_validation_rejects_nan_short_missing_and_coarse_vectors() {
    let time: Vec<_> = (0..=2500).map(|i| f64::from(i) * 2e-6).collect();
    let clean = Plot {
        name: "synthetic transient".into(),
        names: vec![
            "time".into(),
            "vp".into(),
            "vn".into(),
            "raw".into(),
            "out".into(),
        ],
        real: vec![
            time,
            vec![15.0; 2501],
            vec![-15.0; 2501],
            vec![18.0; 2501],
            vec![0.0; 2501],
        ],
        complex: vec![],
    };
    assert!(pitch::validate_transient(&clean).is_ok());
    let mut bad = clean.clone();
    bad.real[4][4] = f64::NAN;
    assert!(pitch::validate_transient(&bad).is_err());
    let mut bad = clean.clone();
    for v in &mut bad.real {
        v.pop();
    }
    assert!(pitch::validate_transient(&bad).is_err());
    let mut bad = clean.clone();
    bad.real[4].pop();
    assert!(pitch::validate_transient(&bad).is_err());
    let mut bad = clean.clone();
    bad.names[0] = "missing".into();
    assert!(pitch::validate_transient(&bad).is_err());
    let mut bad = clean.clone();
    bad.names[3] = "missing".into();
    assert!(pitch::validate_transient(&bad).is_err());
    let mut bad = clean.clone();
    bad.real[0][4] = bad.real[0][3];
    assert!(pitch::validate_transient(&bad).is_err());
    let mut bad = clean.clone();
    bad.real[0][4] += 1e-6;
    assert!(pitch::validate_transient(&bad).is_err());
    let mut bad = clean;
    bad.real[1][4] = 14.9;
    assert!(pitch::validate_transient(&bad).is_err());
}

#[test]
fn pitch_runner_fails_on_a_missing_tool() {
    let root = tempfile::tempdir().expect("missing-tool directory");
    let ng = plugin_kit_spice::Ngspice {
        path: root.path().join("missing-ngspice"),
        version: plugin_kit_spice::REFERENCE.into(),
    };
    assert!(pitch::run(&ng, &[ms20_circuit::part::Section::Keyboard], root.path()).is_err());
}
