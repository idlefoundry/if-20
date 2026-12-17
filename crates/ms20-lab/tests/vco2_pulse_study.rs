use ms20_lab::vco2_pulse_study as study;
use plugin_kit_spice::Plot;

#[test]
fn pulse_study_keeps_drawn_values_and_changes_only_the_briefed_factors() {
    let baseline = study::deck("drawn", false).expect("baseline");
    assert!(baseline.contains("r_vco2_r70 vp vco2_vco2_reference 1e5"));
    assert!(baseline.contains("r_vco2_r69 vco2_vco2_reference 0 2.2e4"));
    for case in study::CASES {
        let deck = study::deck(case, false).expect("study");
        assert_eq!(
            deck.contains(" Q2SC1685S_SHEET_STUDY $"),
            ["sheet-reset", "combination"].contains(&case)
        );
        assert_eq!(
            deck.contains("v_study_timing_short "),
            ["zero-timing-resistance", "combination"].contains(&case)
        );
        assert_eq!(
            deck.contains(".options chgtol=1e-18 trtol=1"),
            ["tight-charge", "combination"].contains(&case)
        );
        for line in baseline.lines().filter(|line| {
            !line.starts_with("q_vco2_q9 ")
                && !line.starts_with("q_vco2_q10 ")
                && !line.starts_with("q_vco2_q11 ")
                && !line.starts_with("r_vco2_timing_esr_assumed ")
        }) {
            assert!(
                deck.lines().any(|l| l == line),
                "unexpected change: {case} {line}"
            );
        }
    }
    assert!(study::deck("unbriefed", false).is_err());
}

fn synthetic() -> Plot {
    let t: Vec<_> = (0..=10000)
        .map(|i| study::START + i as f64 * 1e-6)
        .collect();
    let y: Vec<_> = t
        .iter()
        .map(|t| (t * std::f64::consts::TAU * 500.).sin())
        .collect();
    Plot {
        name: "pulse measurement".into(),
        names: vec![
            "time".into(),
            "v(vco2_saw)".into(),
            "v(vco2_vco2_reference)".into(),
            "v(vco2_comparator)".into(),
            "v(mixed)".into(),
        ],
        real: vec![t, y.clone(), vec![0.5; 10001], y.clone(), y],
        complex: vec![],
    }
}
#[test]
fn pulse_measurements_reject_nonfinite_short_missing_and_silent_inputs() {
    let plot = synthetic();
    let result = study::measure(&plot, 1.).expect("valid");
    assert!((result["margin_volts"].as_f64().expect("margin") - 0.5).abs() < 1e-10);
    assert!(
        (result["comparator_below_zero_fraction"]
            .as_f64()
            .expect("duty")
            - 0.5)
            .abs()
            < 1e-10
    );
    for bad in 0..6 {
        let mut p = plot.clone();
        match bad {
            0 => p.real[1][2] = f64::NAN,
            1 => {
                p.real[4].pop();
            }
            2 => p.names[2] = "missing".into(),
            3 => {
                for v in &mut p.real {
                    v.pop();
                }
            }
            4 => p.real[4].fill(0.),
            _ => p.real[0][2] = p.real[0][1],
        }
        assert!(study::measure(&p, 1.).is_err(), "mutation {bad}");
    }
    for bad in [0., -1., f64::NAN, f64::INFINITY] {
        assert!(study::measure(&plot, bad).is_err());
    }
}

#[test]
fn pulse_study_rejects_missing_or_wrong_simulators_and_retains_exact_deck_identity() {
    let dir = tempfile::tempdir().expect("directory");
    let mut ng = plugin_kit_spice::Ngspice {
        path: dir.path().join("absent"),
        version: plugin_kit_spice::REFERENCE.into(),
    };
    assert!(study::validate_tool(&ng).is_err());
    std::fs::write(&ng.path, "test placeholder").expect("placeholder file");
    ng.version = "ngspice-46".into();
    assert!(study::validate_tool(&ng).is_err());
    use sha2::{Digest, Sha256};
    let rows: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../../../docs/work/council-fixes-evidence/pulse-results.json"
    ))
    .expect("results");
    assert_eq!(rows.len(), 6);
    for row in rows {
        let case = row["case"].as_str().expect("case");
        let reference = case == "vco1-saw-reference";
        let body =
            study::deck(if reference { "drawn" } else { case }, reference).expect("current body");
        let hash = |bytes: &[u8]| {
            Sha256::digest(bytes)
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>()
        };
        assert_eq!(row["deck_sha256"], hash(body.as_bytes()));
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/work/council-fixes-evidence")
            .join(case);
        let executable = std::fs::read(root.join("circuit.cir")).expect("retained executable");
        assert!(executable.starts_with(body.as_bytes()));
        assert_eq!(row["executable_deck_sha256"], hash(&executable));
        assert_eq!(
            row["log_sha256"],
            hash(&std::fs::read(root.join("ngspice.log")).expect("retained log"))
        );
        assert_eq!(row["machine"], "lab-linux");
        assert_eq!(row["ngspice"], "ngspice-47");
        assert_eq!(row["status"], "complete");
    }
}
