//! The adapter against ngspice: each costly path's operating point, the engine's network built
//! from the converted parts against ngspice's on the lab's own deck of the same parts, node by
//! node. ngspice runs through the shared runner (`plugin-kit-spice`: its slots and priority);
//! without it the test is skipped, unless `REQUIRE_NGSPICE=1`.

use ms20::adapt;
use ms20_circuit::circuit::{self, Build};
use ms20_circuit::part::Section;
use ms20_circuit::{Panel, Trims};
use plugin_kit_circuit::dc::{Init, operating_point_with};
use plugin_kit_circuit::net::Net;
use plugin_kit_spice::Ngspice;

fn ngspice() -> Option<Ngspice> {
    match Ngspice::find() {
        Ok(ng) => Some(ng),
        Err(e) if std::env::var("REQUIRE_NGSPICE").is_ok_and(|v| v == "1") => {
            panic!("ngspice is required: {e}")
        }
        Err(e) => {
            eprintln!("skipped: no ngspice ({e})");
            None
        }
    }
}

/// A fixture source's value at time 0, as ngspice's operating point takes it.
fn at_zero(value: &str) -> f64 {
    let v = value.trim();
    let number = |s: &str| -> f64 { s.parse().unwrap_or_else(|_| panic!("a fixture value {s}")) };
    if let Some(args) = v.strip_prefix("SIN(").or_else(|| v.strip_prefix("PWL(")) {
        let words: Vec<&str> = args.split_whitespace().collect();
        // SIN's offset is its first word; PWL's first knot is (0, value).
        if v.starts_with("SIN(") {
            number(words[0])
        } else {
            assert_eq!(number(words[0]), 0.0, "a PWL starting at 0");
            number(words[1])
        }
    } else {
        number(v)
    }
}

struct Case {
    what: &'static str,
    sections: &'static [Section],
    build: Build,
    /// The ceiling on the largest node difference, V (a little above the first figure).
    ceiling: f64,
}

fn check(ng: &Ngspice, case: &Case) {
    let panel = Panel::default();
    let trims = Trims::REFERENCE_2026_11_06;
    let deck = ms20_lab::filters::deck_with(case.sections, false, &panel, &trims, case.build)
        .expect("the lab's deck");
    // The fixtures the deck adds become the network's inputs at their time-0 values.
    let mut sources = Vec::new();
    let mut values = vec![1.0];
    for line in deck.lines().filter(|l| l.contains("_fixture_")) {
        let words: Vec<&str> = line.splitn(4, ' ').collect();
        assert!(
            words[0].starts_with("v_fixture_") && words[2] == "0",
            "a fixture the test does not model: {line}"
        );
        sources.push(words[1].to_string());
        values.push(at_zero(words[3]));
    }
    let typed = circuit::parts_with(case.sections, &panel, &trims, case.build).expect("parts");
    let mut parts = adapt::parts(&typed).expect("converted parts");
    let inputs: Vec<String> = sources
        .iter()
        .map(|s| adapt::drive(&mut parts, s))
        .collect();
    let names: Vec<&str> = inputs.iter().map(String::as_str).collect();
    let net = Net::build(&parts, &adapt::opts(&names), &adapt::circuit());
    let op =
        operating_point_with(&net, &values, Init::Junctions).expect("the engine's operating point");
    assert!(op.x.iter().all(|v| v.is_finite()), "a non-finite node");

    // ngspice's, held to a tighter criterion than its defaults so the figure is the adapter's
    // and not ngspice's tolerance.
    let tight = format!("{deck}.options reltol=1e-6 vntol=1e-9\n");
    let work = tempfile_dir(case.what);
    let plots = ng
        .run(&tight, &["op"], &work)
        .expect("ngspice's operating point");
    let p = &plots[0];
    let mut worst = (0.0f64, String::new());
    let mut compared = 0;
    for (i, name) in net.names.iter().enumerate() {
        if name.contains('#') {
            continue;
        }
        let v = p
            .get(name)
            .or_else(|| p.get(&format!("v({name})")))
            .unwrap_or_else(|| panic!("{}: ngspice has no node {name}", case.what));
        assert_eq!(v.len(), 1, "an operating point");
        assert!(v[0].is_finite(), "{name}: ngspice's is not finite");
        compared += 1;
        let d = (op.x[i] - v[0]).abs();
        if d > worst.0 {
            worst = (
                d,
                format!("{name}: engine {:.9} V, ngspice {:.9} V", op.x[i], v[0]),
            );
        }
    }
    eprintln!(
        "{}: {compared} nodes, {} Newton iterations, the largest difference {:.3e} V at {}",
        case.what, op.iters, worst.0, worst.1
    );
    assert!(compared > 20, "{}: too few nodes compared", case.what);
    assert!(
        worst.0 <= case.ceiling,
        "{}: {:.3e} V above the ceiling {:.1e} V at {}",
        case.what,
        worst.0,
        case.ceiling,
        worst.1
    );
    let _ = std::fs::remove_dir_all(&work);
}

fn tempfile_dir(what: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "ms20-adapt-{}-{}",
        what.replace(' ', "-"),
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("a run directory");
    dir
}

const FILTERS: &[Section] = &[Section::HighPass, Section::LowPass, Section::VcaOutput];

#[test]
fn rev1_filters_operating_point_matches_ngspice() {
    let Some(ng) = ngspice() else { return };
    check(
        &ng,
        &Case {
            what: "REV 1 filters",
            sections: FILTERS,
            build: Build::REFERENCE_2026_11_06,
            // First figure 4.07e-7 V at `initial` (4.21 V), 1e-7 of it: ngspice's RELTOL.
            ceiling: 5e-7,
        },
    );
}

#[test]
fn rev2_filters_operating_point_matches_ngspice() {
    let Some(ng) = ngspice() else { return };
    check(
        &ng,
        &Case {
            what: "REV 2 filters",
            sections: FILTERS,
            build: Build::REFERENCE_2026_11_06_REV2,
            // First figure 5.26e-6 V at `hp_y` (1.157 V), the LM13600's output: at DC only its
            // two mirrors' collectors hold it, so picoamperes move it microvolts; ngspice finds
            // no operating point tighter than RELTOL 1e-6 here. Six digits agree.
            ceiling: 6e-6,
        },
    );
}

#[test]
fn eg2_operating_point_matches_ngspice() {
    let Some(ng) = ngspice() else { return };
    check(
        &ng,
        &Case {
            what: "EG2",
            sections: &[Section::Eg2],
            build: Build::REFERENCE_2026_11_06,
            // First figure 2.13e-10 V.
            ceiling: 3e-10,
        },
    );
}

/// The device-level Reference engine on the 2026-11-23 calibration, with 2026-11-06's ceilings:
/// REV 1's filters with the KLM-307's VCA (`Vca::Klm307`), REV 2's, and EG2 with R181, R169 and
/// the tracks (`Trims::REFERENCE_2026_11_23` equals 2026-11-06's, which `check` uses).
#[test]
fn ref23_operating_points_match_ngspice() {
    let Some(ng) = ngspice() else { return };
    for case in [
        Case {
            what: "REV 1 filters on 2026-11-23",
            sections: FILTERS,
            build: Build::REFERENCE_2026_11_23,
            ceiling: 5e-7,
        },
        Case {
            what: "REV 2 filters on 2026-11-23",
            sections: FILTERS,
            build: Build::REFERENCE_2026_11_23_REV2,
            ceiling: 6e-6,
        },
        Case {
            what: "EG2 on 2026-11-23",
            sections: &[Section::Eg2],
            build: Build::REFERENCE_2026_11_23,
            ceiling: 3e-10,
        },
    ] {
        check(&ng, &case);
    }
}
