//! Gate-supplied precursor against the unchanged EG2 bench, not a whole-envelope test.
//! The diagnostic pattern includes its short notes and retriggers. The original 100 us
//! ngspice maximum step limits an interpolated comparison at switching edges.

use ms20::hi::eg2::{Gates, RateTiming, Timing};
use ms20_circuit::{Panel, Trims, circuit::Build, part::Section};
use plugin_kit_spice::{Ngspice, Plot};
use std::{fmt::Write as _, io::Write as _};

const RATE: f64 = 48_000.0;
const NAMES: [&str; 6] = [
    "eg2_vca",
    "eg2_reverse",
    "eg2_attack_gate",
    "eg2_decay_gate",
    "eg2_hold_logic",
    "eg2_env",
];
const FIXTURE: &str = "v_fixture_gate keyboard_normal_trigger 0 PWL(0 5 1m 5 1.01m 0 3m 0 3.01m 5)";

fn diagnostic() -> (Panel, String, f64) {
    let jobs = include_str!("../../../scripts/calibration/reference-2026-11-06/jobs/eg2-diag.txt");
    let words: Vec<_> = jobs
        .lines()
        .find(|l| l.starts_with("diag-B "))
        .expect("diagnostic B")
        .split_whitespace()
        .collect();
    assert_eq!(words.len(), 8);
    let number = |i: usize| words[i].parse::<f64>().expect("diagnostic value");
    let mut panel = Panel::default();
    (
        panel.eg2.hold,
        panel.eg2.attack,
        panel.eg2.decay,
        panel.eg2.sustain,
        panel.eg2.release,
    ) = (number(1), number(2), number(3), number(4), number(5));
    (panel, words[6].into(), number(7))
}

fn run(
    ng: &Ngspice,
    panel: &Panel,
    notes: &str,
    stop: f64,
    work: &std::path::Path,
) -> Result<Plot, String> {
    let deck = ms20_lab::filters::deck(&[Section::Eg2], false, panel, &Trims::FACTORY)?;
    if !deck.contains(FIXTURE) {
        return Err("EG2's fixture changed".into());
    }
    let mut pwl = String::from("v_fixture_gate keyboard_normal_trigger 0 PWL(0 5");
    for pair in notes.split(',') {
        let (on, off) = pair.split_once(':').ok_or("invalid note")?;
        let (on, off): (f64, f64) = (
            on.parse().map_err(|_| "on time")?,
            off.parse().map_err(|_| "off time")?,
        );
        write!(
            pwl,
            " {on:.9} 5 {:.9} 0 {off:.9} 0 {:.9} 5",
            on + 10e-6,
            off + 10e-6
        )
        .expect("string");
    }
    pwl.push(')');
    let mut deck = deck.replace(FIXTURE, &pwl);
    deck.push_str(".save");
    for n in NAMES {
        write!(deck, " v({n})").expect("string");
    }
    deck.push('\n');
    let plots = ng
        .run(&deck, &[&format!("tran 100u {stop} 0 100u")], work)
        .map_err(|e| e.to_string())?;
    let plot = plots.into_iter().next().ok_or("missing transient")?;
    validate(&plot, stop)?;
    Ok(plot)
}

fn validate(plot: &Plot, stop: f64) -> Result<(), String> {
    let time = plot.get("time").ok_or("missing time")?;
    if time.len() < 2
        || time[0] != 0.0
        || time[time.len() - 1] < stop - 1e-9
        || time.iter().any(|v| !v.is_finite())
        || time
            .windows(2)
            .any(|w| w[1] <= w[0] || w[1] - w[0] > 100e-6 + 1e-9)
    {
        return Err("short, unordered, coarse or non-finite time vector".into());
    }
    for n in NAMES {
        let v = plot.get(n).ok_or_else(|| format!("missing {n}"))?;
        if v.len() != time.len() || v.iter().any(|v| !v.is_finite()) {
            return Err(format!("invalid {n}"));
        }
    }
    Ok(())
}

fn interp(time: &[f64], values: &[f64], at: f64) -> f64 {
    let k = time.partition_point(|t| *t < at).clamp(1, time.len() - 1);
    let f = (at - time[k - 1]) / (time[k] - time[k - 1]);
    values[k - 1] + f * (values[k] - values[k - 1])
}

#[test]
fn diagnostic_b_timing_network_with_ngspice_gate_voltages() {
    check_diagnostic(None);
}

#[test]
fn diagnostic_b_contour_rate_timing_with_ngspice_gate_voltages() {
    check_diagnostic(Some(8));
}

fn check_diagnostic(every: Option<usize>) {
    let Some(ng) = plugin_kit_spice::for_test("HI EG2 timing-network precursor") else {
        return;
    };
    let (panel, notes, stop) = diagnostic();
    let temporary = std::env::temp_dir().join(format!("ms20-eg2-hi-{}", std::process::id()));
    let work = std::env::var_os("MS20_EG2_HI_EVIDENCE")
        .map(std::path::PathBuf::from)
        .unwrap_or(temporary)
        .join(every.map_or_else(|| "direct".into(), |n| format!("every-{n}")));
    let plot = run(&ng, &panel, &notes, stop, &work).expect("ngspice EG2");
    let time = plot.get("time").expect("time");
    let cols: Vec<_> = NAMES
        .iter()
        .map(|n| plot.get(n).expect("validated column"))
        .collect();
    let mut m = Timing::new(&panel, &Trims::FACTORY, Build::DRAWING).expect("timing model");
    let mut reduced = every.map(|n| {
        RateTiming::new(&panel, &Trims::FACTORY, Build::DRAWING, RATE, n).expect("contour model")
    });
    let mut previous_gates = Gates {
        attack: 15.0,
        decay: 0.0,
        hold: 15.0,
    };
    let mut model_csv = std::io::BufWriter::new(
        std::fs::File::create(work.join("model.csv")).expect("model output"),
    );
    let mut spice_csv = std::io::BufWriter::new(
        std::fs::File::create(work.join("ngspice.csv")).expect("ngspice output"),
    );
    let (mut max, mut square, mut max_at) = ([0.0f64; 3], [0.0f64; 3], [0.0f64; 3]);
    let mut y = [0.0; 2];
    let mut previous = [0.0, cols[0][0]];
    let mut crossings: [[Vec<f64>; 2]; 4] =
        std::array::from_fn(|_| std::array::from_fn(|_| Vec::new()));
    let mut at = 0.0;
    let samples = (stop * RATE).round() as usize;
    for k in 1..=samples {
        let end = k as f64 / RATE;
        // Split at every reference boundary knot, then subdivide changing gates. This
        // supplies the reference's analog transitions, not ideal digital switching flags.
        while at < end {
            let next = time.partition_point(|t| *t <= at);
            let to = if next < time.len() {
                end.min(time[next])
            } else {
                end
            };
            let change = (2..5)
                .map(|i| (interp(time, cols[i], to) - interp(time, cols[i], at)).abs())
                .fold(0.0f64, f64::max);
            let sub = (change / 0.02).ceil().max(1.0) as usize;
            let h = (to - at) / sub as f64;
            for j in 0..sub {
                let mid = at + (j as f64 + 0.5) * h;
                let gates = Gates {
                    attack: interp(time, cols[2], mid),
                    decay: interp(time, cols[3], mid),
                    hold: interp(time, cols[4], mid),
                };
                let event = (gates.attack - previous_gates.attack)
                    .abs()
                    .max((gates.decay - previous_gates.decay).abs())
                    .max((gates.hold - previous_gates.hold).abs())
                    > 0.00001;
                let output = if let Some(m) = &mut reduced {
                    m.step(gates, h, event)
                } else {
                    m.step(gates, h)
                }
                .expect("converged timing step");
                previous_gates = gates;
                y = [output.vca, output.reverse];
            }
            at = to;
        }
        let reference = [
            interp(time, cols[0], end),
            interp(time, cols[1], end),
            interp(time, cols[5], end),
        ];
        for (i, (level, rising)) in [(1.0, true), (1.0, false), (4.0, true), (4.0, false)]
            .into_iter()
            .enumerate()
        {
            for (j, value) in [y[0], reference[0]].into_iter().enumerate() {
                let crosses = if rising {
                    previous[j] < level && value >= level
                } else {
                    previous[j] > level && value <= level
                };
                if crosses {
                    crossings[i][j].push(
                        end - 1.0 / RATE + (level - previous[j]) / (value - previous[j]) / RATE,
                    );
                }
            }
        }
        previous = [y[0], reference[0]];
        let difference = [
            y[0] - reference[0],
            y[1] - reference[1],
            y[0] - reference[2],
        ];
        for i in 0..3 {
            if difference[i].abs() > max[i] {
                max[i] = difference[i].abs();
                max_at[i] = end;
            }
            square[i] += difference[i] * difference[i];
        }
        writeln!(model_csv, "{end:.12e} {:.9e} {:.9e}", y[0], y[1]).expect("write model");
        writeln!(
            spice_csv,
            "{end:.12e} {:.9e} {:.9e}",
            reference[0], reference[1]
        )
        .expect("write ngspice");
    }
    model_csv.flush().expect("flush model");
    spice_csv.flush().expect("flush ngspice");
    let counters = reduced.as_ref().map_or(m.counters(), |m| m.counters());
    assert_eq!(counters.capped, 0);
    for i in 0..3 {
        eprintln!(
            "{}: max {:.9e} V at {:.9} s, rms {:.9e} V",
            ["eg2_vca", "eg2_reverse", "eg2_env"][i],
            max[i],
            max_at[i],
            (square[i] / samples as f64).sqrt()
        );
        // First figures: 0.988083, 20.460480 and 0.949211 mV. The reverse output
        // is a bounded comparison shortfall, not a relaxed 1 mV acceptance target.
        assert!(
            max[i] <= [1e-3, 0.021, 0.00098][i],
            "voltage regression {i}: {}",
            max[i]
        );
        assert!(
            (square[i] / samples as f64).sqrt() <= [0.000071, 0.000095, 0.000075][i],
            "rms regression {i}"
        );
    }
    let note_times: Vec<(f64, f64)> = notes
        .split(',')
        .map(|p| {
            let (on, off) = p.split_once(':').expect("note");
            (on.parse().expect("on"), off.parse().expect("off"))
        })
        .collect();
    for (i, pair) in crossings.iter().enumerate() {
        assert_eq!(pair[0].len(), [4, 4, 6, 6][i], "model crossing count {i}");
        assert_eq!(pair[1].len(), pair[0].len(), "reference crossing count {i}");
        let (mut absolute, mut relative) = (0.0f64, 0.0f64);
        for (&model, &reference) in pair[0].iter().zip(&pair[1]) {
            let anchor = note_times
                .iter()
                // A decay can cross a level while the first key is still held,
                // before there has been any gate-off event.
                .flat_map(|&(on, off)| [on, off])
                .rfind(|t| *t < reference)
                .expect("preceding gate edge");
            let difference = (model - reference).abs();
            absolute = absolute.max(difference);
            relative = relative.max(difference / (reference - anchor));
        }
        eprintln!(
            "crossing {i}: absolute {:.9} us, relative {:.9} percent",
            absolute * 1e6,
            relative * 100.0
        );
        assert!(
            absolute <= [0.86e-6, 61e-6, 0.48e-6, 109e-6][i],
            "absolute timing regression {i}: {absolute}"
        );
        assert!(
            relative <= [0.000105, 0.000038, 0.000045, 0.00014][i],
            "relative timing regression {i}: {relative}"
        );
    }
    eprintln!(
        "{} points, {} samples, counters {:?}, evidence {}",
        time.len(),
        samples,
        counters,
        work.display()
    );
}

#[test]
fn timing_comparison_rejects_nan_short_missing_and_coarse_reference() {
    let valid = Plot {
        name: "synthetic".into(),
        names: std::iter::once("time")
            .chain(NAMES)
            .map(String::from)
            .collect(),
        real: std::iter::once(vec![0.0, 1e-4, 2e-4])
            .chain((0..NAMES.len()).map(|_| vec![0.0; 3]))
            .collect(),
        complex: vec![],
    };
    assert!(validate(&valid, 2e-4).is_ok());
    let mut bad = valid.clone();
    bad.real[1][1] = f64::NAN;
    assert!(validate(&bad, 2e-4).is_err());
    let mut bad = valid.clone();
    bad.real[0][1] = f64::NAN;
    assert!(validate(&bad, 2e-4).is_err());
    let mut bad = valid.clone();
    bad.real[1].pop();
    assert!(validate(&bad, 2e-4).is_err());
    let mut bad = valid.clone();
    bad.names[1] = "missing".into();
    assert!(validate(&bad, 2e-4).is_err());
    let mut bad = valid.clone();
    bad.real[0][1] = 1.5e-4;
    assert!(validate(&bad, 2e-4).is_err());
    let mut bad = valid.clone();
    for column in &mut bad.real {
        column.pop();
    }
    assert!(validate(&bad, 2e-4).is_err());
}

#[test]
fn timing_comparison_fails_on_a_missing_tool() {
    let work = std::env::temp_dir().join(format!("ms20-eg2-missing-{}", std::process::id()));
    let ng = Ngspice {
        path: work.join("missing-ngspice"),
        version: plugin_kit_spice::REFERENCE.into(),
    };
    assert!(run(&ng, &Panel::default(), "0.05:0.1", 0.2, &work).is_err());
}
