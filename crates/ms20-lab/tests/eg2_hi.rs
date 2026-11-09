use ms20_circuit::Panel;
use ms20_lab::eg2_hi::{self, Window};

#[test]
fn fine_eg2_bench_completes_and_enforces_one_us_around_all_edges() {
    let Some(ng) = plugin_kit_spice::for_test("fine EG2 edges") else {
        return;
    };
    let mut panel = Panel::default();
    panel.eg2.decay = 0.175;
    panel.eg2.sustain = 0.5;
    panel.eg2.release = 0.215;
    let work = std::env::var_os("MS20_EG2_FINE")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            std::env::temp_dir().join(format!("ms20-eg2-fine-{}", std::process::id()))
        });
    let (p, w) =
        eg2_hi::run(&ng, &panel, &[(0.05, 0.15), (0.17, 0.27)], 0.4, &work).expect("fine bench");
    eprintln!(
        "{} points, {} fine windows, {}",
        p.real[0].len(),
        w.len(),
        work.display()
    );
    assert!(!w.is_empty());
    let mut bad = p.clone();
    let t = bad.names.iter().position(|n| n == "time").expect("time");
    let at = bad.real[t].partition_point(|v| *v < w[0].from);
    bad.real[t][at + 1] = bad.real[t][at] + 2e-6;
    assert!(eg2_hi::validate(&bad, 0.4, &w).is_err());
    let mut bad = p.clone();
    bad.real[1][1] = f64::NAN;
    assert!(eg2_hi::validate(&bad, 0.4, &w).is_err());
    let mut bad = p.clone();
    bad.real[1].pop();
    assert!(eg2_hi::validate(&bad, 0.4, &w).is_err());
    let mut bad = p.clone();
    bad.names[1] = "missing".into();
    assert!(eg2_hi::validate(&bad, 0.4, &w).is_err());
    let mut bad = p.clone();
    for a in &mut bad.real {
        a.pop();
    }
    assert!(eg2_hi::validate(&bad, 0.4, &w).is_err());
}

#[test]
fn fine_eg2_bench_rejects_missing_tool_and_invalid_windows() {
    let p = Panel::default();
    let notes = [(0.05, 0.15)];
    for w in [
        Window {
            from: f64::NAN,
            to: 0.1,
        },
        Window {
            from: 0.1,
            to: 0.09,
        },
    ] {
        assert!(eg2_hi::deck(&p, &notes, 0.2, &[w]).is_err());
    }
    let work = tempfile::tempdir().expect("directory");
    let ng = plugin_kit_spice::Ngspice {
        path: work.path().join("missing-ngspice"),
        version: plugin_kit_spice::REFERENCE.into(),
    };
    assert!(eg2_hi::run(&ng, &p, &notes, 0.2, work.path()).is_err());
}
