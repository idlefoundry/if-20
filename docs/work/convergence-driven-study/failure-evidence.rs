//! Diagnose only the retained partial trace; start no simulation.
use ms20_lab::{
    convergence::{Case, DURATION, LADDER},
    measurements, note, voice,
};
use serde_json::json;
use std::{fs, path::Path};
fn main() {
    let out = Path::new("docs/work/convergence-driven-study/L2-lp-driven");
    let mut plots = plugin_kit_spice::parse_raw(&fs::read(out.join("plot0.raw")).unwrap()).unwrap();
    assert_eq!(plots.len(), 1);
    let plot = plots.remove(0);
    let time = plot.vec("time");
    let reached = *time.last().unwrap();
    assert!(reached < DURATION);
    voice::validate_with_step(&plot, reached, 2e-6).unwrap();
    let setup = Case::DrivenLowPass.setup();
    let startup = measurements::readiness(&plot, setup.key_on_seconds).unwrap();
    let mut final_nodes = serde_json::Map::new();
    for node in [
        "keyboard_key_storage",
        "keyboard_cv",
        "keyboard_key_hold_gate",
        "vco1_ramp",
        "vco2_ramp",
        "eg1_mvca",
        "eg2_vca",
        "lp_out",
        "signal_output",
    ] {
        let y = plot.vec(node);
        final_nodes.insert(node.into(),json!({"last_volts":y.last(),"at_20_ms_volts":measurements::voltage_at(&plot,node,voice::PREVIOUS_NOTE_HOLD).unwrap()}));
    }
    let first = time.partition_point(|t| *t < reached - 1e-6);
    let mut slopes = vec![];
    for (name, y) in plot.names.iter().zip(&plot.real) {
        if name == "time" {
            continue;
        }
        let mut maximum = (0., 0.);
        for i in first.max(1)..time.len() {
            let slope = ((y[i] - y[i - 1]) / (time[i] - time[i - 1])).abs();
            assert!(slope.is_finite());
            if slope > maximum.0 {
                maximum = (slope, time[i - 1]);
            }
        }
        slopes.push(json!({"node":name,"maximum_absolute_slope_volts_per_second":maximum.0,"at_seconds":maximum.1}));
    }
    slopes.sort_by(|a, b| {
        b["maximum_absolute_slope_volts_per_second"]
            .as_f64()
            .unwrap()
            .total_cmp(
                &a["maximum_absolute_slope_volts_per_second"]
                    .as_f64()
                    .unwrap(),
            )
    });
    slopes.truncate(8);
    let result = json!({"machine":"lab-linux","ngspice":"ngspice-47","source":"retained partial plot0.raw; no new transient",
        "case":Case::DrivenLowPass,"solver":LADDER[2],"requested_duration_seconds":DURATION,"reached_seconds":reached,
        "complete_study_run":false,"short_run_rejected":voice::validate_with_step(&plot,DURATION,2e-6).is_err(),
        "hold_capacitor_at_20_ms_volts":measurements::voltage_at(&plot,"keyboard_key_storage",voice::PREVIOUS_NOTE_HOLD).unwrap(),
        "startup":startup,"time_steps":note::time_steps(&plot).unwrap(),"final_nodes":final_nodes,
        "fastest_saved_nodes_in_last_microsecond":slopes});
    note::write_json(&out.join("failure-evidence.json"), &result).unwrap();
    println!(
        "C6 {} V; startup complete at {} s; last saved {} s",
        result["hold_capacitor_at_20_ms_volts"],
        result["startup"]["all_conditions_met_at_seconds"],
        reached
    );
}
