//! Figures and fixture conditions come from the cached sheets, not the model fields.
use ms20_circuit::{
    circuit::power::{self as circuit, C23},
    devices as dv,
    part::{Kind, Parts, Section},
};
use ms20_lab::{models, netlist, power};
use plugin_kit_spice::{Ngspice, Plot};
use std::path::PathBuf;

fn root() -> PathBuf {
    std::env::var_os("MS20_POWER_CACHE")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/power-runs")
        })
}
fn bounded(label: &str, value: f64, low: f64, high: f64) {
    assert!(value.is_finite() && low.is_finite() && high.is_finite());
    assert!(
        (low..=high).contains(&value),
        "{label}: {value:e} outside [{low:e}, {high:e}]"
    );
    eprintln!("{label}: {value:e}");
}
fn scalar(plot: &Plot, name: &str) -> f64 {
    let v = plot.get(name).expect("missing operating-point vector");
    assert_eq!(v.len(), 1, "short operating point");
    assert!(v[0].is_finite());
    v[0]
}
fn fixture(model: &dv::Regulator, negative: bool, input: f64, load: f64) -> String {
    // A DC Newton hint selects the regulated branch of the positive foldback
    // law with an ideal constant-current load. It is not a capacitor IC or UIC.
    let sign = if negative { -1.0 } else { 1.0 };
    let (ci, co) = if negative {
        (2.2e-6, 1e-6)
    } else {
        (0.22e-6, 0.1e-6)
    };
    format!(
        "isolated regulator sheet fixture\n.temp 25\n.nodeset v(out)={}\n{}\nVin input 0 DC {} AC 1\nXreg input 0 out {}\nIload out 0 {}\nCin input 0 {ci:e}\nCout out 0 {co:e}\n",
        sign * 15.0,
        models::regulator(model),
        sign * input,
        model.name,
        sign * load
    )
}
fn dc(ng: &Ngspice, r: &dv::Regulator, negative: bool, input: f64, current: f64) -> (f64, f64) {
    let p = power::run_cached(ng, &fixture(r, negative, input, current), &["op"], &root())
        .expect("regulator operating point")
        .remove(0);
    let sign = if negative { -1.0 } else { 1.0 };
    (sign * scalar(&p, "out"), -sign * scalar(&p, "i(vin)"))
}

#[test]
fn regulators_match_sheet_dc_line_load_dropout_and_quiescent_figures() {
    let Some(ng) = plugin_kit_spice::for_test("regulator sheet DC") else {
        return;
    };
    // LM340 SNOSBT0L PDF p. 8; LM79 SNOSBQ7C PDF p. 3. At 25 C:
    // output magnitudes 14.4..15.6 V, 5 mA..1 A. Line range 17.5..30 V,
    // 0.5 A: positive 4 mV typ / 150 mV max, negative 5 mV typ / 100 mV max.
    // Load range 5 mA..1.5 A: positive 12 mV typ / 150 mV max;
    // negative 15 mV typ / 200 mV max. Typical anchors have a 2% numerical
    // reproduction budget, not a claimed manufacturing spread.
    for (r, negative, line_typ, load_typ, dropout, iq_max) in [
        (&dv::LM7815, false, 4e-3, 12e-3, 2.0, 8e-3),
        (&dv::LM7915, true, 5e-3, 15e-3, 1.1, 3e-3),
    ] {
        for current in [5e-3, 0.5, 1.0] {
            let (out, draw) = dc(&ng, r, negative, 23.0, current);
            bounded("regulated output", out, 14.4, 15.6);
            bounded("quiescent current", draw - current, 0.0, iq_max);
        }
        let line = dc(&ng, r, negative, 30.0, 0.5).0 - dc(&ng, r, negative, 17.5, 0.5).0;
        bounded("line regulation", line, 0.98 * line_typ, 1.02 * line_typ);
        let load = dc(&ng, r, negative, 23.0, 0.005).0 - dc(&ng, r, negative, 23.0, 1.5).0;
        bounded("load regulation", load, 0.98 * load_typ, 1.02 * load_typ);
        // Measure in dropout rather than at the nominal-output boundary: a
        // regulator with too little dropout must fail this figure as well.
        let input = 15.0 + dropout - 0.5;
        let out = dc(&ng, r, negative, input, 1.0).0;
        bounded(
            "dropout at 1 A",
            input - out,
            dropout - 0.02,
            dropout + 0.02,
        );
        if negative {
            let (_, draw) = dc(&ng, r, true, 23.0, 0.5);
            bounded("LM7915 typical quiescent", draw - 0.5, 1.47e-3, 1.53e-3);
        }
    }
}

#[test]
fn regulators_match_sheet_120_hz_ripple_rejection() {
    let Some(ng) = plugin_kit_spice::for_test("regulator ripple rejection") else {
        return;
    };
    // Both sheets print 54 dB min, 70 dB typ at 120 Hz. Input magnitude
    // 23 V, output 0.5 A; external capacitors are the sheets' fixture values.
    for (r, negative) in [(&dv::LM7815, false), (&dv::LM7915, true)] {
        let p = power::run_cached(
            &ng,
            &fixture(r, negative, 23.0, 0.5),
            &["ac lin 1 120 120"],
            &root(),
        )
        .expect("regulator AC")
        .remove(0);
        let v = p.complex_vec("out").expect("missing AC output");
        assert_eq!(v.len(), 1);
        assert!(v[0].0.is_finite() && v[0].1.is_finite());
        let db = -20.0 * v[0].0.hypot(v[0].1).log10();
        bounded("120 Hz rejection", db, 69.8, 70.2);
    }
}

#[test]
fn regulators_match_sheet_current_limit_figures() {
    let Some(ng) = plugin_kit_spice::for_test("regulator current limiting") else {
        return;
    };
    // LM340 p. 8: peak 2.4 A typ and short circuit 1.2 A typ. LM79 p. 3:
    // peak 2.2 A typ; no independent short-circuit figure is claimed.
    // Clamp output to 14.9 V to put the pass device into limiting; 2% numerical
    // budget includes the explicitly inferred positive foldback interpolation.
    for (r, negative, target) in [(&dv::LM7815, false, 2.4), (&dv::LM7915, true, 2.2)] {
        let sign = if negative { -1.0 } else { 1.0 };
        let deck = format!(
            "current-limit fixture\n.temp 25\n{}\nVin input 0 {}\nVhold out 0 {}\nXreg input 0 out {}\n",
            models::regulator(r),
            sign * 23.0,
            sign * 14.9,
            r.name
        );
        let p = power::run_cached(&ng, &deck, &["op"], &root())
            .expect("current limit operating point")
            .remove(0);
        bounded(
            "peak current",
            sign * scalar(&p, "i(vhold)"),
            0.98 * target,
            1.02 * target,
        );
        if !negative {
            let p = power::run_cached(
                &ng,
                &deck.replace("Vhold out 0 14.9", "Vhold out 0 0"),
                &["op"],
                &root(),
            )
            .expect("short circuit operating point")
            .remove(0);
            bounded("LM7815 short circuit", scalar(&p, "i(vhold)"), 1.176, 1.224);
        }
    }
}

#[test]
fn power_table_and_netlist_match_each_drawn_part() {
    let parts = circuit::parts(C23::Drawing);
    let boundaries = [
        ("FUSE", "power_mains_line power_primary_fused", "0.5 A fuse"),
        (
            "POWER SWITCH",
            "power_primary_fused power_primary_feed",
            "Power switch",
        ),
        (
            "TRANSFORMER",
            "power_primary_feed power_mains_return power_ac_a 0 power_ac_b",
            "Centre-tapped transformer",
        ),
    ];
    // Literal identities, terminal order and values, independently read from the
    // main drawing. Negative capacitor polarity and regulator package pins matter.
    let expected = [
        ("D16", "power_ac_a raw", "DRECTIFIER"),
        ("D19", "power_ac_b raw", "DRECTIFIER"),
        ("D15", "power_raw_negative power_ac_a", "DRECTIFIER"),
        ("D18", "power_raw_negative power_ac_b", "DRECTIFIER"),
        ("C23", "raw 0", "1e-3"),
        ("C24", "0 power_raw_negative", "4.7e-4"),
        ("IC16", "raw 0 vp", "REG7815"),
        ("IC17", "power_raw_negative 0 vn", "REG7915"),
        ("C37", "vp 0", "9.999999999999999e-6"),
        ("C36", "0 vn", "9.999999999999999e-6"),
        ("D40", "0 vp", "D1S1555"),
        ("D41", "vn 0", "D1S1555"),
    ];
    assert_eq!(parts.len(), expected.len() + boundaries.len());
    let net = netlist::elements(&parts).expect("parts netlist");
    let lines: Vec<_> = net.lines().collect();
    assert_eq!(lines.len(), expected.len() + boundaries.len());
    for (i, (id, nodes, value)) in boundaries.into_iter().enumerate() {
        assert!(matches!(parts[i].kind, Kind::Boundary { .. }));
        assert_eq!(parts[i].refdes, id);
        assert_eq!(parts[i].nodes.join(" "), nodes);
        assert_eq!(
            lines[i],
            format!("{} {nodes} {value} $ {id}", netlist::element(&parts[i]))
        );
        assert!(
            lines[i].starts_with('*'),
            "boundary part must be electrically excluded"
        );
    }
    for (i, (id, nodes, value)) in expected.into_iter().enumerate() {
        let i = i + 3;
        assert_eq!(parts[i].refdes, id);
        assert_eq!(parts[i].nodes.join(" "), nodes);
        assert_eq!(
            lines[i],
            format!("{} {nodes} {value} $ {id}", netlist::element(&parts[i]))
        );
    }
    assert_eq!(parts[9].pins, "1,2,3");
    assert_eq!(parts[10].pins, "2,1,3");
    let table = netlist::parts_table(&parts).expect("table");
    let document = include_str!("../../../docs/circuit/power.md");
    let stored = document
        .split("<!-- generated power parts -->\n")
        .nth(1)
        .expect("parts marker")
        .split("<!-- end generated power parts -->")
        .next()
        .expect("end marker");
    assert_eq!(stored, table);
    let alternate = circuit::parts(C23::PartsList);
    let mut expected = parts.clone();
    expected[7].kind = Kind::Ce(10000.0 * 1e-6);
    assert_eq!(alternate, expected, "C23 is the only changed part");
    let deck = power::netlist(power::Setup::default()).expect("complete supply bench");
    assert!(deck.contains(&net));
    assert!(!deck.contains("Vvp ") && !deck.contains("Vvn "));
}

#[test]
fn supply_converges_and_rails_meet_sheet_limits_in_all_four_cases() {
    let Some(ng) = plugin_kit_spice::for_test("supply block") else {
        return;
    };
    for frequency_hz in [50.0, 60.0] {
        for c23 in [C23::Drawing, C23::PartsList] {
            let setup = power::Setup {
                frequency_hz,
                c23,
                ..Default::default()
            };
            let r = power::run(&ng, setup, &root()).expect("settled supply");
            // Both sheets: 14.4..15.6 V magnitudes at 25 C. Both give their full
            // regulation limits down to input magnitude 17.5 V, and maximum 30 V.
            bounded("positive rail minimum", r.positive.minimum, 14.4, 15.6);
            bounded("positive rail maximum", r.positive.maximum, 14.4, 15.6);
            bounded(
                "negative rail minimum magnitude",
                -r.negative.maximum,
                14.4,
                15.6,
            );
            bounded(
                "negative rail maximum magnitude",
                -r.negative.minimum,
                14.4,
                15.6,
            );
            // Both reservoir capacitors are rated 25 V in the drawing. The
            // inferred 13.5 V RMS puts the positive trough slightly below the
            // 17.5 V sheet line-test range, which remains an explicit limit.
            bounded("positive reservoir maximum", r.raw.maximum, 0.0, 25.0);
            bounded(
                "negative reservoir maximum magnitude",
                -r.raw_negative.minimum,
                0.0,
                25.0,
            );
            bounded("positive dropout margin", r.positive_headroom, 2.0, 10.0);
            bounded("negative dropout margin", r.negative_headroom, 1.1, 10.0);
            bounded("settling change", r.settling_change, 0.0, 1e-3);
            bounded(
                "measured duration",
                r.measured_until - r.settled_at,
                0.2 - 1e-12,
                0.2 + 1e-12,
            );
            eprintln!("{}", serde_json::to_string(&r).expect("results"));
        }
    }
}

#[test]
fn measurements_reject_nonfinite_missing_short_and_coarse_input() {
    let t: Vec<f64> = (0..=30000).map(|i| i as f64 * 20e-6).collect();
    let clean = Plot {
        name: "synthetic".into(),
        names: std::iter::once("time".into())
            .chain(power::SIGNALS.into_iter().map(String::from))
            .collect(),
        real: std::iter::once(t)
            .chain(
                [15.0, -15.0, 18.0, -18.0]
                    .into_iter()
                    .map(|v| vec![v; 30001]),
            )
            .collect(),
        complex: vec![],
    };
    assert!(power::measure(&clean, power::Setup::default(), 0.6).is_ok());
    let mut bad = clean.clone();
    bad.real[3][25000] = f64::NAN;
    assert!(power::measure(&bad, power::Setup::default(), 0.6).is_err());
    let mut bad = clean.clone();
    for v in &mut bad.real {
        v.pop();
    }
    assert!(power::measure(&bad, power::Setup::default(), 0.6).is_err());
    let mut bad = clean.clone();
    bad.real[1].pop();
    assert!(power::measure(&bad, power::Setup::default(), 0.6).is_err());
    let mut bad = clean.clone();
    bad.names[1] = "missing".into();
    assert!(power::measure(&bad, power::Setup::default(), 0.6).is_err());
    let mut bad = clean.clone();
    bad.names[1] = "time".into();
    assert!(power::measure(&bad, power::Setup::default(), 0.6).is_err());
    let mut bad = clean.clone();
    bad.complex = vec![vec![(f64::NAN, 0.0)]];
    assert!(power::measure(&bad, power::Setup::default(), 0.6).is_err());
    let mut bad = clean.clone();
    bad.complex = bad
        .real
        .iter()
        .map(|v| v.iter().map(|x| (*x, 0.0)).collect())
        .collect();
    bad.complex[1][25000].1 = f64::NAN;
    assert!(power::measure(&bad, power::Setup::default(), 0.6).is_err());
    let mut bad = clean.clone();
    bad.real[0][25000] = bad.real[0][24999];
    assert!(power::measure(&bad, power::Setup::default(), 0.6).is_err());
    let mut bad = clean;
    bad.real[0][25000] += 10e-6;
    assert!(power::measure(&bad, power::Setup::default(), 0.6).is_err());
}

#[test]
fn ripple_measurement_matches_an_independent_sine() {
    let t: Vec<f64> = (0..=30000).map(|i| i as f64 * 20e-6).collect();
    let y: Vec<f64> = t
        .iter()
        .map(|t| 18.0 + 0.4 * (2.0 * std::f64::consts::PI * 100.0 * t).sin())
        .collect();
    let p = Plot {
        name: "analytic sine".into(),
        names: vec!["time".into(), "v(raw)".into()],
        real: vec![t, y],
        complex: vec![],
    };
    let r = power::rail(&p, "raw", 0.4, 0.6, 100.0).expect("known sine");
    bounded("known sine DC", r.dc, 18.0 - 1e-10, 18.0 + 1e-10);
    bounded(
        "known sine peak to peak",
        r.peak_to_peak,
        0.8 - 1e-10,
        0.8 + 1e-10,
    );
    bounded(
        "known sine fundamental peak",
        r.fundamental_peak,
        0.4 - 1e-10,
        0.4 + 1e-10,
    );
}

#[test]
fn supply_runner_fails_on_a_missing_tool_and_invalid_setup() {
    // Even an object claiming version 47 must fail when its executable is absent.
    let root = tempfile::tempdir().expect("missing-tool directory");
    let ng = Ngspice {
        path: root.path().join("missing-ngspice"),
        version: plugin_kit_spice::REFERENCE.into(),
    };
    assert!(power::run(&ng, power::Setup::default(), root.path()).is_err());
    for setup in [
        power::Setup {
            secondary_rms: f64::NAN,
            ..Default::default()
        },
        power::Setup {
            frequency_hz: 55.0,
            ..Default::default()
        },
        power::Setup {
            loads: power::Loads {
                positive: 0.0,
                ..Default::default()
            },
            ..Default::default()
        },
    ] {
        assert!(power::netlist(setup).is_err());
    }
}

#[test]
fn typed_shape_keeps_chip_instances_and_rejects_unfilled_sections() {
    let mut a = Parts::in_chip(Section::HighPass, "ic9");
    a.r("R1", 1000.0, "n", "0");
    let mut b = Parts::in_chip(Section::HighPass, "ic10");
    b.r("R1", 1000.0, "n", "0");
    let a = a.finish();
    let b = b.finish();
    assert_ne!(a[0].nodes[0], b[0].nodes[0]);
    assert_ne!(netlist::element(&a[0]), netlist::element(&b[0]));
    assert_eq!(a[0].board(), ms20_circuit::part::Board::Korg35);
    assert!(
        ms20_circuit::circuit::parts(&[Section::Vco1], &Default::default(), &Default::default())
            .is_ok()
    );
    assert!(
        ms20_circuit::circuit::parts(
            &[Section::HighPass],
            &Default::default(),
            &Default::default()
        )
        .is_err()
    );
    assert!(
        ms20_circuit::circuit::parts(
            &[Section::Power, Section::Power],
            &Default::default(),
            &Default::default()
        )
        .is_err()
    );
    let mut bad = circuit::parts(C23::Drawing);
    bad[7].kind = Kind::Ce(f64::NAN);
    assert!(netlist::elements(&bad).is_err());
    assert!(netlist::parts_table(&bad).is_err());
    assert!(netlist::pot_halves(1000.0, f64::NAN).is_err());
}
