//! One bounded before/after full-voice reset experiment.
use ms20_lab::{
    audio,
    convergence::{self, Case, SolverOptions},
    models, note, voice,
};
use plugin_kit_spice::{Ngspice, Plot};
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    time::Instant,
};
const ROOT: &str = "docs/work/bjt-ohmic";
const DURATION: f64 = convergence::DURATION;
const CPU_LIMIT: u64 = convergence::CPU_LIMIT;
fn validate(plot: &Plot, duration: f64, step: f64, _: &str) -> Result<(), String> {
    audio::validate_with_step(plot, duration, step)
}
fn fraction(stats: &Value) -> Result<f64, String> {
    let a = stats["Accepted timepoints"]
        .as_f64()
        .ok_or("missing accepted")?;
    let r = stats["Rejected timepoints"]
        .as_f64()
        .ok_or("missing rejected")?;
    if !a.is_finite()
        || !r.is_finite()
        || a < 0.
        || r < 0.
        || a.fract() != 0.
        || r.fract() != 0.
        || a + r <= 0.
    {
        return Err("invalid step counts".into());
    }
    Ok(r / (a + r))
}
fn classify(log: &str) -> Value {
    let diagnostics: Vec<_> = log
        .lines()
        .filter(|l| {
            let a = l.to_ascii_lowercase();
            a.contains("error")
                || a.contains("warning")
                || a.contains("doanalyses:")
                || a.contains("aborted")
        })
        .collect();
    let line = log
        .lines()
        .find(|l| l.starts_with("doAnalyses: TRAN:  Timestep too small;"));
    let mut info = json!({"diagnostics":diagnostics});
    if let Some(l) = line {
        info["outcome"] = json!("collapse");
        info["diagnostic"] = json!(l);
        if let Some((_, part)) = l.split_once("time = ") {
            if let Some((t, rest)) = part.split_once(", timestep = ") {
                info["collapse_time_seconds"] = json!(t.parse::<f64>().ok());
                if let Some((h, element)) = rest.split_once(": trouble with ") {
                    info["attempted_step_seconds"] = json!(h.parse::<f64>().ok());
                    info["element"] = json!(element);
                }
            }
        } else {
            info["initial_timepoint"] = json!(true);
        }
        if info["element"].is_null() {
            info["element"] = json!(l.split_once(": trouble with ").map(|(_, e)| e));
        }
    } else {
        info["outcome"] = json!("simulator-error");
    }
    info
}
fn run(
    ng: &Ngspice,
    id: &str,
    label: &str,
    family: &str,
    deck: &str,
    options: SolverOptions,
) -> Result<Value, String> {
    if !ng.path.is_file() {
        return Err("missing ngspice executable".into());
    }
    let out = PathBuf::from(ROOT).join(format!("{label}-{id}-{family}"));
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let abs = out.canonicalize().map_err(|e| e.to_string())?;
    if out.join("record.json").exists() {
        let saved: Value = serde_json::from_str(
            &std::fs::read_to_string(out.join("record.json")).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        if std::fs::read_to_string(out.join("input.cir")).map_err(|e| e.to_string())? != deck
            || saved["options"] != json!(options)
        {
            return Err("retained diagnostic differs".into());
        }
        return Ok(saved);
    }
    std::fs::write(out.join("input.cir"), deck).map_err(|e| e.to_string())?;
    let quote = |p: &Path| format!("'{}'", p.to_string_lossy().replace('\'', "'\\''"));
    let wrapper = abs.join("ngspice-accounting.sh");
    std::fs::write(&wrapper,format!("#!/bin/bash\nTIMEFORMAT='%U %S'\n{{ time {} \"$@\" 2>{}; }} 2>{}\nstatus=$?\ncat {} >&2\nprintf '%s\\n' \"$status\" >{}\nexit \"$status\"\n",quote(&ng.path),quote(&abs.join("stderr.txt")),quote(&abs.join("child-cpu.txt")),quote(&abs.join("stderr.txt")),quote(&abs.join("child-status.txt")))).map_err(|e|e.to_string())?;
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o700))
        .map_err(|e| e.to_string())?;
    let accounted = Ngspice {
        path: ng.path.clone(),
        version: ng.version.clone(),
    };
    let bounded = accounted;
    eprintln!("Run {label} {id} {family}");
    let start = Instant::now();
    let analysis = format!(
        "tran {:.12e} {:.12e} 0 {:.12e}\nrusage all",
        options.maximum_step_seconds, DURATION, options.maximum_step_seconds
    );
    let result = bounded.run(deck, &[&analysis], &abs);
    let log = std::fs::read_to_string(out.join("ngspice.log")).map_err(|e| e.to_string())?;
    let stats = note::statistics(&log);
    let cpu = std::fs::read_to_string(out.join("child-cpu.txt"))
        .map_err(|e| e.to_string())?
        .lines()
        .last()
        .ok_or("missing cpu")?
        .split_whitespace()
        .map(|a| a.parse::<f64>().map_err(|e| e.to_string()))
        .collect::<Result<Vec<_>, _>>()?
        .iter()
        .sum::<f64>();
    let status = std::fs::read_to_string(out.join("child-status.txt"))
        .map_err(|e| e.to_string())?
        .trim()
        .parse::<i32>()
        .map_err(|e| e.to_string())?;
    if !cpu.is_finite() || cpu < 0. {
        return Err("invalid cpu accounting".into());
    }
    let mut record = classify(&log);
    record["section"] = json!(id);
    record["rung"] = json!(label);
    record["family"] = json!(family);
    record["options"] = json!(options);
    record["duration_seconds"] = json!(DURATION);
    record["cpu_limit_seconds"] = json!(CPU_LIMIT);
    record["machine"] = json!("windows / DESKTOP-KHN6H8K");
    record["ngspice"] = json!(ng.version);
    record["wall_seconds"] = json!(start.elapsed().as_secs_f64());
    record["statistics"] = stats.clone();
    record["child_cpu_seconds"] = json!(cpu);
    record["child_exit_status"] = json!(status);
    record["rejected_fraction"] = json!(fraction(&stats));
    record["kit_result"] = json!(result.as_ref().map(|p| p.len()).map_err(|e| e.to_string()));
    record["operating_point"] = json!(voice::validate_log(&log));
    if convergence_cpu_limit(status, cpu, &log) {
        record["outcome"] = json!("cpu-limit");
    } else if out.join("plot0.raw").exists() {
        let mut plots = plugin_kit_spice::parse_raw(
            &std::fs::read(out.join("plot0.raw")).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        if plots.len() != 1 {
            return Err("missing or extra diagnostic plot".into());
        }
        let plot = plots.remove(0);
        let reached = *plot
            .get("time")
            .and_then(|t| t.last())
            .ok_or("missing saved time")?;
        validate(&plot, reached, options.maximum_step_seconds, id)?;
        record["time_steps"] = note::time_steps(&plot)?;

        let time = plot.get("time").ok_or("missing time")?;
        let interior: Vec<_> = time.windows(2).filter(|w| w[0] >= 100e-6).collect();
        if let Some(w) = interior
            .iter()
            .min_by(|a, b| (a[1] - a[0]).total_cmp(&(b[1] - b[0])))
        {
            record["smallest_after_100_us"] = json!({"step_seconds":w[1]-w[0],"at_seconds":w[0]});
        }
        if voice::validate_log(&log).is_ok() {
            validate(&plot, DURATION, options.maximum_step_seconds, id)?;
            if fraction(&stats).is_err() {
                return Err("missing completed statistics".into());
            }
            if result.is_err()
                || status != 0
                || stats["Accepted timepoints"].as_f64() != Some(time.len() as f64)
            {
                return Err(
                    "completed run has inconsistent exit, kit result or accepted points".into(),
                );
            }
            record["outcome"] = json!("complete");
        }
    }
    note::write_json(&out.join("record.json"), &record)?;
    eprintln!("{label} {id} {family}: {}", record["outcome"]);
    Ok(record)
}
fn convergence_cpu_limit(status: i32, cpu: f64, log: &str) -> bool {
    ms20_lab::convergence::cpu_limit_reached(status, cpu, CPU_LIMIT, log)
}
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().collect();
    if args.len() != 3 {
        return Err("usage: runner before|after L3q|L3h|L4".into());
    }
    let phase = &args[1];
    if phase != "before" && phase != "after" {
        return Err("invalid phase".into());
    }
    let label = &args[2];
    let options = match label.as_str() {
        "L3q" => convergence::L3Q,
        "L3h" => convergence::L3H,
        "L4" => convergence::LADDER[4],
        _ => return Err("invalid rung".into()),
    };
    let mut deck = convergence::deck(Case::Plain, options)?;
    deck.push_str("\n.save @q_vco1_q3[ic] @q_vco2_q10[ic] v(vco1_timing_terminal) v(vco2_timing_terminal) v(vco1_reset_drive) v(vco2_reset_drive) v(vco1_reset_collector) v(vco2_reset_collector)\n");
    let out = PathBuf::from(ROOT).join(format!("{label}-plain-{phase}"));
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let snapshot = out.join("models.txt");
    if !snapshot.exists() {
        std::fs::write(snapshot, models::library()).map_err(|e| e.to_string())?;
    }
    let ng = Ngspice::find().map_err(|e| e.to_string())?;
    if ng.version != "ngspice-47" {
        return Err(format!("unexpected simulator {}", ng.version));
    }
    let result = run(&ng, "plain", label, phase, &deck, options)?;
    println!("{result}");
    Ok(())
}
