//! Five briefed pulse cases, serially, through plugin-kit-spice. Retain every deck and log.
use ms20_lab::{note, power, vco2_pulse_study as study, voice};
use plugin_kit_spice::Ngspice;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::path::PathBuf;
fn hash(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
fn main() -> Result<(), String> {
    let out = PathBuf::from(
        std::env::args()
            .nth(1)
            .ok_or("usage: council_pulse OUTPUT_DIRECTORY")?,
    );
    let ng = Ngspice::find().map_err(|e| e.to_string())?;
    study::validate_tool(&ng)?;
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let mut reference = None;
    let mut rows = vec![];
    for label in std::iter::once("vco1-saw-reference").chain(study::CASES) {
        eprintln!("running {label}");
        let is_reference = label == "vco1-saw-reference";
        let deck = study::deck(if is_reference { "drawn" } else { label }, is_reference)?;
        let work = out.join(label);
        if work.exists() {
            return Err(format!("refuse to overwrite {}", work.display()));
        }
        let start = std::time::Instant::now();
        let plots = ng.run(&deck, &[study::ANALYSIS], &work);
        let log = std::fs::read_to_string(work.join("ngspice.log")).map_err(|e| e.to_string())?;
        let mut row = json!({"case":label, "machine":power::machine(), "ngspice":ng.version,
            "deck_sha256":hash(deck.as_bytes()), "analysis":study::ANALYSIS,
            "wall_seconds":start.elapsed().as_secs_f64(), "statistics":note::statistics(&log),
            "log_sha256":hash(log.as_bytes()), "work":work, "status":"failed"});
        row["executable_deck_sha256"] = json!(hash(
            &std::fs::read(work.join("circuit.cir")).map_err(|e| e.to_string())?
        ));
        let result = plots.map_err(|e| e.to_string()).and_then(|p| {
            voice::validate_log(&log)?;
            if p.len() != 1 {
                return Err("missing transient".into());
            }
            if is_reference {
                reference = Some(study::reference_rms(&p[0])?);
                Ok(json!({"mixer_rms_volts":reference}))
            } else {
                study::measure(&p[0], reference.ok_or("missing reference")?)
            }
        });
        match result {
            Ok(measured) => {
                row["status"] = json!("complete");
                row["measured"] = measured;
            }
            Err(error) => {
                row["error"] = json!(error);
                rows.push(row);
                note::write_json(&out.join("results.json"), &json!(rows))?;
                return Err(format!("{label} failed; retained evidence"));
            }
        }
        row["raw_sha256"] = json!(hash(
            &std::fs::read(work.join("plot0.raw")).map_err(|e| e.to_string())?
        ));
        rows.push(row);
        note::write_json(&out.join("results.json"), &json!(rows))?;
    }
    Ok(())
}
