//! The four paired capacitance measurements prescribed by the worker brief.
use ms20_lab::{
    calibrate,
    convergence::{self, Case, RUNGS},
    measurements, note, voice,
};
use plugin_kit_spice::Plot;
use serde_json::{Value, json};
use std::path::Path;
fn read(path: &Path) -> Result<Value, String> {
    serde_json::from_slice(&std::fs::read(path).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())
}
fn setup(kind: &str) -> voice::Setup {
    if kind == "plain" {
        return Case::Plain.setup();
    }
    voice::Setup {
        panel: calibrate::panel(if kind == "hp" {
            calibrate::Procedure::HighPass
        } else {
            calibrate::Procedure::LowPass
        }),
        ..Case::Plain.setup()
    }
}
fn prepare(root: &Path) -> Result<(), String> {
    for (kind, phase) in [
        ("plain", "before"),
        ("lp", "before"),
        ("hp", "before"),
        ("hp", "after"),
    ] {
        let out = root.join(format!("movement-{kind}-{phase}"));
        std::fs::create_dir(&out).map_err(|e| e.to_string())?;
        let setup = setup(kind);
        let mut deck = voice::deck_for_duration(&setup, convergence::DURATION)?.replacen(
            voice::OPTIONS,
            &RUNGS[2].options.statement()?,
            1,
        );
        if phase == "before" {
            deck = deck.replace(&voice::stray_capacitance_option(), "");
        }
        std::fs::write(out.join("input.cir"), deck).map_err(|e| e.to_string())?;
        note::write_json(
            &out.join("settings.json"),
            &json!({"machine":"DESKTOP-KHN6H8K","ngspice":"ngspice-47", "kind":kind,"phase":phase,"setup":setup,"solver":RUNGS[2].options,"duration_seconds":convergence::DURATION,"stray_capacitance_farads":if phase=="before"{0.}else{voice::STRAY_CAPACITANCE}}),
        )?;
    }
    Ok(())
}
fn measure(root: &Path, kind: &str, phase: &str) -> Result<Value, String> {
    let name = if phase == "after" && kind != "hp" {
        format!(
            "L3-{}",
            if kind == "plain" {
                "plain"
            } else {
                "self-oscillating"
            }
        )
    } else {
        format!("movement-{kind}-{phase}")
    };
    let out = root.join(&name);
    let input = std::fs::read_to_string(out.join("input.cir")).map_err(|e| e.to_string())?;
    let mut expected = voice::deck_for_duration(&setup(kind), convergence::DURATION)?.replacen(
        voice::OPTIONS,
        &RUNGS[2].options.statement()?,
        1,
    );
    if phase == "before" {
        expected = expected.replace(&voice::stray_capacitance_option(), "");
    }
    if expected != input {
        return Err("paired deck differs beyond its stated parasitic".into());
    }
    let account = read(&out.join("windows-accounting.json"))?;
    if account["machine"] != "DESKTOP-KHN6H8K" || account["child_exit_status"] != 0 {
        return Err("paired run has wrong machine or exit status".into());
    }
    let log = std::fs::read_to_string(out.join("ngspice.log")).map_err(|e| e.to_string())?;
    let stats = note::statistics(&log);
    let collapse = convergence::collapse_diagnostic(&log)?;
    let mut result = json!({"directory":name,"machine":account["machine"],"child_cpu_seconds":account["child_cpu_seconds"],"statistics":stats,
        "rejected_step_fraction":convergence::collapse_rejected_step_fraction(&log,&stats)?,"collapse":collapse});
    if collapse.is_none() {
        voice::validate_log(&log)?;
    }
    let mut plots = plugin_kit_spice::parse_raw(
        &std::fs::read(out.join("plot0.raw")).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    if plots.len() != 1 {
        return Err("paired run needs one plot".into());
    }
    let plot: Plot = plots.remove(0);
    let reached = *plot
        .get("time")
        .and_then(|t| t.last())
        .ok_or("paired coverage")?;
    voice::validate_with_step(
        &plot,
        if collapse.is_some() {
            reached
        } else {
            convergence::DURATION
        },
        RUNGS[2].options.maximum_step_seconds,
    )?;
    let on = Case::Plain.setup().key_on_seconds;
    let start = on + 0.06;
    let end = on + 0.115;
    result["startup"] = json!(measurements::readiness(&plot, on));
    if kind == "plain" {
        // Both traces contain this steady released-previous-note interval.
        // It precedes the classified after collapse at the second key contact.
        result["pitch_window_seconds"] = json!([0.045, 0.065]);
        result["vco_pitch"] = json!([
            measurements::ramp_pitch(&plot, "vco1_ramp", 0.045, 0.065)?,
            measurements::ramp_pitch(&plot, "vco2_ramp", 0.045, 0.065)?
        ]);
        if collapse.is_none() {
            for node in convergence::ENVELOPE_NODES {
                result["envelopes"][node] =
                    convergence::generator_envelope(&plot, node, on, on + 0.12)?;
            }
        } else {
            result["envelope_error"] = json!(
                "The second key contact collapses before attack, decay or release can be measured."
            );
        }
    } else if kind == "hp" {
        // The filter keeps oscillating after EG2 closes the VCA. Measure its
        // own node in the common prefix, through the unchanged twenty-cycle gate.
        let native = Plot {
            name: "native high-pass period".into(),
            names: vec!["time".into(), "v(signal_output)".into()],
            real: vec![
                plot.get("time").ok_or("missing high-pass time")?.to_vec(),
                plot.get("hp_out")
                    .ok_or("missing high-pass output")?
                    .to_vec(),
            ],
            complex: vec![],
        };
        result["filter_node"] = json!("hp_out");
        result["filter_window_seconds"] = json!([0.032, 0.069]);
        result["filter_frequency"] = json!(calibrate::frequency(&native, 0.032, 0.069));
        result["filter_frequency_statistics"] =
            json!(calibrate::frequency_statistics(&native, 0.032, 0.069));
    } else {
        result["filter_frequency"] = json!(calibrate::frequency(&plot, start, end));
    }
    note::write_json(&out.join("movement.json"), &result)?;
    Ok(result)
}
fn collect(root: &Path) -> Result<(), String> {
    let mut summary = json!({"vco_shift_cents":[null,null],"solver":RUNGS[2].options,"machine":"DESKTOP-KHN6H8K","duration_seconds":convergence::DURATION,
        "policy":"Same machine and identical decks except cshunt. Plain uses the default patch; each filter uses its manual 7-4 self-oscillation fixture. After plain and low-pass reuse the prescribed L3 study runs."});
    for kind in ["plain", "hp", "lp"] {
        let a = measure(root, kind, "before")?;
        let b = measure(root, kind, "after")?;
        if kind == "plain" {
            for i in 0..2 {
                if let (Some(a), Some(b)) = (
                    a["vco_pitch"][i]["frequency_hz"].as_f64(),
                    b["vco_pitch"][i]["frequency_hz"].as_f64(),
                ) {
                    summary["vco_shift_cents"][i] = json!(calibrate::cents(b, a)?);
                }
            }
            for node in convergence::ENVELOPE_NODES {
                for key in [
                    "attack_10_to_90_seconds",
                    "decay_to_within_10_percent_of_sustain_seconds",
                    "release_90_to_10_seconds",
                ] {
                    if let (Some(a), Some(b)) = (
                        a["envelopes"][node][key].as_f64(),
                        b["envelopes"][node][key].as_f64(),
                    ) {
                        summary["envelope_time_change_percent"][node][key] =
                            json!(100. * (b / a - 1.));
                    }
                }
            }
        } else if let (Some(a), Some(b)) = (
            a["filter_frequency"]["Ok"]["hz"].as_f64(),
            b["filter_frequency"]["Ok"]["hz"].as_f64(),
        ) {
            summary["filter_shift"][kind] =
                json!({"hertz":b-a,"cents":calibrate::cents(b,a)?,"percent":100.*(b/a-1.)});
        }
        if kind == "hp"
            && let (Some(ah), Some(bh)) = (
                a["filter_frequency_statistics"]["Ok"]["hz"].as_f64(),
                b["filter_frequency_statistics"]["Ok"]["hz"].as_f64(),
            )
        {
            summary["high_pass_mean_shift_finding"] = json!({"before_hz":ah,"after_hz":bh,
                "cents":calibrate::cents(bh,ah)?,"hertz":bh-ah,
                "before_period_spread":a["filter_frequency_statistics"]["Ok"]["period_spread"],
                "after_period_spread":b["filter_frequency_statistics"]["Ok"]["period_spread"],
                "proved_steady":a["filter_frequency"].get("Ok").is_some() && b["filter_frequency"].get("Ok").is_some()});
        }
        summary[kind] = json!({"before":a,"after":b});
    }
    note::write_json(&root.join("movement.json"), &summary)
}
fn main() -> Result<(), String> {
    let root = std::env::var_os("CONVERGENCE_3_RECORDS")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from("docs/work/convergence-3-study"));
    match std::env::args().nth(1).as_deref() {
        Some("prepare") => prepare(&root),
        Some("collect") => collect(&root),
        _ => Err("movement prepare | collect".into()),
    }
}
