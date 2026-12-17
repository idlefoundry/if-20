//! Read the retained bright trace; start no simulation and change no check.
use ms20_lab::{convergence::Case, measurements, note, voice};
use serde_json::json;
use std::{fs, path::Path};

fn main() {
    let out = Path::new("docs/work/convergence-driven-study/L0-bright");
    let mut plots = plugin_kit_spice::parse_raw(&fs::read(out.join("plot0.raw")).unwrap()).unwrap();
    assert_eq!(plots.len(), 1);
    let plot = plots.remove(0);
    voice::validate_with_step(&plot, 0.3, 4e-6).unwrap();
    let setup = Case::Bright.setup();
    let mut cut = plot.clone();
    let length = cut
        .vec("time")
        .partition_point(|t| *t <= setup.key_on_seconds);
    for v in &mut cut.real {
        v.truncate(length);
    }
    let time = cut.vec("time");
    let first = time.partition_point(|t| *t < voice::PREVIOUS_NOTE_RELEASED);
    let mut oscillators = serde_json::Map::new();
    for node in ["vco1_ramp", "vco2_ramp"] {
        let y = &cut.vec(node)[first..];
        let lo = y.iter().copied().fold(f64::INFINITY, f64::min);
        let hi = y.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let crossings = plugin_kit_spice::crossings(&time[first..], y, (lo + hi) / 2., true);
        assert!(crossings.len() >= 11);
        let windows: Vec<_> = crossings.windows(11).map(|c| {
            let periods: Vec<_> = c.windows(2).map(|p| p[1] - p[0]).collect();
            let mean = periods.iter().sum::<f64>() / 10.;
            let spread = periods.iter().map(|p| (p / mean - 1.).abs()).fold(0., f64::max);
            let adjacent = periods.windows(2).map(|p| (p[1] / p[0] - 1.).abs()).fold(0., f64::max);
            assert!([mean, spread, adjacent].iter().all(|v| v.is_finite()));
            json!({"crossings_seconds": c, "periods_seconds":periods, "frequency_hz":1./mean,
                "maximum_relative_period_spread":spread,"maximum_cycle_to_cycle_period_change":adjacent,
                "passes_period_limits":spread<=measurements::PERIOD_LIMIT && adjacent<=measurements::PERIOD_LIMIT})
        }).collect();
        oscillators.insert(
            node.into(),
            json!({"minimum_volts":lo,"maximum_volts":hi,
            "total_complete_periods":crossings.len()-1,
            "first_qualified_window":windows.iter().find(|w|w["passes_period_limits"]==true),
            "last_window":windows.last()}),
        );
    }
    // Trim the beginning to D28's completed release, so the public envelope
    // reader's historical 20 us lower bound cannot include the held interval.
    for v in &mut cut.real {
        *v = v[first..].to_vec();
    }
    let envelopes = measurements::released_envelopes(&cut);
    let evidence = json!({"machine":"lab-linux","ngspice":"ngspice-47",
        "source":"retained native plot0.raw; no new transient",
        "requested_window_seconds":[voice::PREVIOUS_NOTE_RELEASED,setup.key_on_seconds],
        "period_limit":measurements::PERIOD_LIMIT,"oscillators":oscillators,
        "released_envelopes":envelopes,"startup_check":measurements::readiness(&plot,setup.key_on_seconds)});
    note::write_json(&out.join("startup-evidence.json"), &evidence).unwrap();
    println!("{evidence}");
}
