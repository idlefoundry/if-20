use ms20_circuit::{Panel, Trims, part::Section};
use ms20_lab::filters;
use plugin_kit_spice::Plot;
use std::{path::PathBuf, time::Instant};

fn cache() -> PathBuf {
    std::env::var_os("MS20_FILTERS_CACHE")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/filter-runs")
        })
}
#[test]
fn each_filter_side_section_and_all_twelve_voice_sections_converge_for_five_ms() {
    let Some(ng) = plugin_kit_spice::for_test("typed filters, VCA, envelopes and MG convergence")
    else {
        return;
    };
    for section in filters::SECTIONS {
        let start = Instant::now();
        eprintln!(
            "5 ms isolated {} on {}",
            section.id(),
            ms20_lab::power::machine()
        );
        let plot = filters::run(&ng, &[section], false, &cache())
            .unwrap_or_else(|e| panic!("{}: {e}", section.title()));
        eprintln!(
            "{}: {} accepted points, {:.3} s wall",
            section.id(),
            plot.real[0].len(),
            start.elapsed().as_secs_f64()
        );
        if [Section::Eg1, Section::Eg2].contains(&section) {
            let time = plot.get("time").expect("time");
            let trigger = plot
                .get(if section == Section::Eg1 {
                    "eg1_trigger"
                } else {
                    "eg2_trigger"
                })
                .expect("gate");
            // The isolated stimulus is a 5 V resting S-trigger, grounded while
            // pressed, from the archive's declared bench convention. Literal
            // targets, never fields of the model being tested.
            for (&t, &v) in time.iter().zip(trigger) {
                if !(1e-4..4.5e-3).contains(&t) {
                    assert!((v - 5.0).abs() < 0.01, "resting S-trigger {v}");
                }
                if (1.1e-3..2.9e-3).contains(&t) {
                    assert!(v.abs() < 0.01, "active S-trigger {v}");
                }
            }
        }
    }
    let start = Instant::now();
    eprintln!("5 ms all six filter-side sections with the six pitch-side sections");
    let plot = filters::run(&ng, &filters::SECTIONS, true, &cache()).expect("joined typed voice");
    eprintln!(
        "joined: {} accepted points, {:.3} s wall on {}",
        plot.real[0].len(),
        start.elapsed().as_secs_f64(),
        ms20_lab::power::machine()
    );
}
#[test]
fn filter_convergence_validation_rejects_nan_short_missing_and_coarse_vectors() {
    let clean = Plot {
        name: "synthetic transient".into(),
        names: ["time", "vp", "vn", "raw", "mg_triangle", "mg_pulse"]
            .into_iter()
            .map(String::from)
            .collect(),
        real: vec![
            (0..=2500).map(|i| f64::from(i) * 2e-6).collect(),
            vec![15.0; 2501],
            vec![-15.0; 2501],
            vec![18.0; 2501],
            vec![0.0; 2501],
            vec![0.0; 2501],
        ],
        complex: vec![],
    };
    let check = |p: &Plot| filters::validate_transient(p, &[Section::ModulationGenerator], false);
    assert!(check(&clean).is_ok());
    let mut bad = clean.clone();
    bad.real[4][4] = f64::NAN;
    assert!(check(&bad).is_err());
    let mut bad = clean.clone();
    for v in &mut bad.real {
        v.pop();
    }
    assert!(check(&bad).is_err());
    let mut bad = clean.clone();
    bad.real[4].pop();
    assert!(check(&bad).is_err());
    let mut bad = clean.clone();
    bad.names[4] = "missing".into();
    assert!(check(&bad).is_err());
    let mut bad = clean.clone();
    bad.real[0][4] = bad.real[0][3];
    assert!(check(&bad).is_err());
    let mut bad = clean.clone();
    bad.real[0][4] += 1e-6;
    assert!(check(&bad).is_err());
    let mut bad = clean.clone();
    bad.real[1][4] = 14.9;
    assert!(check(&bad).is_err());
    assert!(filters::validate_transient(&clean, &[Section::ModulationGenerator], true).is_err());
}
#[test]
fn filter_runner_fails_on_a_missing_tool() {
    let root = tempfile::tempdir().expect("missing-tool directory");
    let ng = plugin_kit_spice::Ngspice {
        path: root.path().join("missing-ngspice"),
        version: plugin_kit_spice::REFERENCE.into(),
    };
    assert!(filters::run(&ng, &[Section::ModulationGenerator], false, root.path()).is_err());
}
#[test]
fn filter_benches_use_the_drawn_normals_shared_rail_and_current_kick() {
    let panel = Panel::default();
    let trims = Trims::default();
    let joined = filters::deck(&filters::SECTIONS, true, &panel, &trims).expect("joined");
    assert!(!joined.contains(".ic") && !joined.contains("uic") && !joined.contains("reltol"));
    assert!(joined.contains(
        "i_fixture_mg_kick 0 mg_integration_sum PWL(0 0 1.02m 0 1.03m 1u 1.04m 1u 1.05m 0)"
    ));
    for replaced in [
        "v_fixture_mg ",
        "v_fixture_eg1 ",
        "r_fixture_mixer_load ",
        "r_fixture_normal ",
        "r_fixture_trigger ",
    ] {
        assert!(!joined.contains(replaced), "{replaced}");
    }
    assert_eq!(
        joined
            .lines()
            .filter(|l| l.starts_with("r_hp_r110 "))
            .count(),
        1
    );
    assert_eq!(
        joined
            .lines()
            .filter(|l| l.starts_with("c_hp_c25 "))
            .count(),
        1
    );
    assert!(!joined.contains("J22.normal") && !joined.contains("unused_emitter 0 1e15"));
    let low = filters::deck(&[Section::LowPass], false, &panel, &trims).expect("low-pass");
    assert!(low.contains("r_hp_r110 ") && low.contains("c_hp_c25 "));
}
