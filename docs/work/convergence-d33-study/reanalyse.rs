//! Read identical retained study decks and plots; never start an analysis.
use ms20_lab::{
    convergence::{self, Case, RUNGS},
    note,
};
use serde_json::json;
use std::path::Path;
fn main() {
    let ng = plugin_kit_spice::Ngspice::find().expect("ngspice 47");
    let root = Path::new("docs/work/convergence-d33-study");
    let mut records = vec![];
    for rung in RUNGS {
        for case in Case::ALL {
            let out = root.join(format!("{}-{}", rung.label, case.id()));
            if !out.join("settings.json").exists() {
                continue;
            }
            let run = convergence::retained(&ng, case, rung.options, &out)
                .expect("retained provenance and gates");
            let measured = run.measured.as_ref().map(|m| &m.0);
            println!(
                "{} {}: {}",
                rung.label,
                case.id(),
                serde_json::to_string(&measured).expect("JSON")
            );
            records.push(json!({"label":rung.label,"case":case,"startup":run.startup,"measures":measured,"collapsed":run.collapsed,"cpu_seconds":run.cpu_seconds}));
        }
    }
    note::write_json(&root.join("reanalysis.json"),&json!({"source":"retained identical native plots only; no new transient","records":records})).expect("write");
}
