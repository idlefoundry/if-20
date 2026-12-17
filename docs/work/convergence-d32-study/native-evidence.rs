//! Read saved native plots only. No simulator analysis is started.
use ms20_lab::{
    convergence::{Case, DURATION, LADDER},
    measurements, note, voice,
};
use serde_json::json;
use std::{fs, path::Path};
fn main() {
    let root = Path::new("docs/work/convergence-d32-study");
    let mut periods = vec![];
    for i in 2..=3 {
        let mut row = vec![];
        for case in Case::ALL {
            let out = root.join(format!("L{i}-{}", case.id()));
            let mut plots =
                plugin_kit_spice::parse_raw(&fs::read(out.join("plot0.raw")).expect("rawfile"))
                    .expect("parse");
            assert_eq!(plots.len(), 1);
            let plot = plots.remove(0);
            voice::validate_log(&fs::read_to_string(out.join("ngspice.log")).expect("log"))
                .expect("log gate");
            voice::validate_with_step(&plot, DURATION, LADDER[i].maximum_step_seconds)
                .expect("finite full trace");
            let setup = case.setup();
            let p: Vec<_> = ["vco1_ramp", "vco2_ramp"]
                .into_iter()
                .map(|node| {
                    let m = measurements::ramp_pitch(
                        &plot,
                        node,
                        setup.key_on_seconds + 0.06,
                        setup.key_on_seconds + setup.key_duration_seconds - 0.005,
                    )
                    .expect("period");
                    let hz = m["frequency_hz"].as_f64().expect("frequency");
                    assert!(hz.is_finite() && hz > 0.);
                    1. / hz
                })
                .collect();
            row.push(p);
        }
        periods.push(row);
    }
    let errors: Vec<Vec<Vec<_>>> = periods
        .iter()
        .map(|row| {
            row.iter()
                .enumerate()
                .map(|(j, p)| {
                    p.iter()
                        .enumerate()
                        .map(|(k, p)| 1e6 * (p / periods[1][j][k] - 1.).abs())
                        .collect()
                })
                .collect()
        })
        .collect();
    note::write_json(&root.join("native-periods.json"),&json!({"source":"completed retained native plots only; no new simulation", "levels":[2,3],"reference_level":3,"vco_periods_seconds":periods,"vco_period_errors_ppm":errors})).expect("write periods");
    let out = root.join("L4-plain");
    let mut plots =
        plugin_kit_spice::parse_raw(&fs::read(out.join("plot0.raw")).expect("partial rawfile"))
            .expect("parse");
    assert_eq!(plots.len(), 1);
    let plot = plots.remove(0);
    let t = plot.vec("time");
    let reached = *t.last().expect("last time");
    assert!(reached < DURATION);
    voice::validate_with_step(&plot, reached, LADDER[4].maximum_step_seconds)
        .expect("finite partial trace");
    let final_nodes: serde_json::Map<String, serde_json::Value> = voice::SAVED
        .iter()
        .map(|node| (node.to_string(), json!(plot.vec(node).last())))
        .collect();
    note::write_json(&out.join("failure-evidence.json"),&json!({
        "machine":"lab-linux","ngspice":"ngspice-47","source":"retained partial plot0.raw; no new transient",
        "case":Case::Plain,"solver":LADDER[4],"requested_duration_seconds":DURATION,"reached_seconds":reached,
        "short_run_rejected":voice::validate_with_step(&plot,DURATION,LADDER[4].maximum_step_seconds).is_err(),
        "hold_voltage_at_20_ms":measurements::voltage_at(&plot,"keyboard_key_storage",voice::PREVIOUS_NOTE_HOLD),
        "time_steps":note::time_steps(&plot).expect("steps"),"final_step_seconds":t[t.len()-1]-t[t.len()-2],
        "final_saved_node_volts":final_nodes
    })).expect("write failure evidence");
}
