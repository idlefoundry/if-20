//! Retain the completed 1 pF short-patch runs from the required workspace check.
//! A missing cache entry is an error; this command never starts a simulation.
use ms20_lab::{note, patches};
use std::path::Path;
fn main() -> Result<(), String> {
    let ng = plugin_kit_spice::Ngspice::find().map_err(|e| e.to_string())?;
    let root = Path::new("docs/work/convergence-3-study/patch-gates");
    let cache = Path::new("target/patch-runs");
    std::fs::create_dir_all(root).map_err(|e| e.to_string())?;
    let mut results = Vec::new();
    for patch in patches::manual()? {
        let work = patches::cache_work(&ng, &patch, cache)?;
        if !work.join("verified.json").is_file() {
            return Err(format!(
                "{} has no completed verified cache; no simulation attempted",
                patch.id
            ));
        }
        let info = patches::run_gate_cached(&ng, &patch, cache)?;
        let out = root.join(&patch.id);
        std::fs::create_dir(&out).map_err(|e| e.to_string())?;
        for name in [
            "settings.json",
            "circuit.cir",
            "ngspice.log",
            "verified.json",
        ] {
            std::fs::copy(work.join(name), out.join(name)).map_err(|e| e.to_string())?;
        }
        note::write_json(
            &out.join("source.json"),
            &serde_json::json!({"source":work,"machine":info["machine"],"policy":"Revalidated completed native test run; no simulation repeated. Rawfiles remain in the source cache."}),
        )?;
        results.push(info);
    }
    note::write_json(&root.join("results.json"), &serde_json::json!(results))
}
