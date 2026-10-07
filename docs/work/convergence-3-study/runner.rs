//! Preparation and read-only collection for the prescribed Windows study.
use ms20_lab::{
    convergence::{self, Case, RUNGS, SolverOptions, StudyRun},
    note, voice,
};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
const MACHINE: &str = "DESKTOP-KHN6H8K";

fn read(path: &Path) -> Result<Value, String> {
    serde_json::from_slice(&std::fs::read(path).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())
}
fn prepare(root: &Path) -> Result<(), String> {
    for rung in RUNGS {
        for case in Case::ALL {
            let out = root.join(format!("{}-{}", rung.label, case.id()));
            std::fs::create_dir(&out).map_err(|e| e.to_string())?;
            std::fs::write(
                out.join("input.cir"),
                convergence::deck(case, rung.options)?,
            )
            .map_err(|e| e.to_string())?;
            let commit = std::process::Command::new("git")
                .args(["rev-parse", "HEAD"])
                .output()
                .map_err(|e| e.to_string())?;
            note::write_json(
                &out.join("settings.json"),
                &json!({
                    "case":case,"setup":case.setup(),"solver":rung.options,"duration_seconds":convergence::DURATION,
                    "cpu_limit_seconds":convergence::CPU_LIMIT,"cpu_limit_basis":"Windows job per-process user CPU",
                    "machine":MACHINE,"ngspice":plugin_kit_spice::REFERENCE,"status":"running",
                    "stray_capacitance_farads":voice::STRAY_CAPACITANCE,
                    "commit":String::from_utf8(commit.stdout).map_err(|e|e.to_string())?.trim()
                }),
            )?;
        }
    }
    Ok(())
}
fn collect(
    root: &Path,
    label: &str,
    case: Case,
    options: SolverOptions,
) -> Result<StudyRun, String> {
    let out = root.join(format!("{label}-{}", case.id()));
    let mut info = read(&out.join("settings.json"))?;
    let accounting = read(&out.join("windows-accounting.json"))?;
    let limits = read(&out.join("limits.json"))?;
    if accounting["machine"] != MACHINE
        || limits["user_cpu_limit_seconds"] != convergence::CPU_LIMIT
        || limits["flags"] != 0x2022
        || limits["priority_class"] != "BelowNormal"
    {
        return Err("Windows accounting, CPU bound or priority differs".into());
    }
    for key in [
        "child_cpu_seconds",
        "child_exit_status",
        "wall_seconds",
        "user_cpu_seconds",
        "system_cpu_seconds",
    ] {
        info[key] = accounting[key].clone();
    }
    let log = std::fs::read_to_string(out.join("ngspice.log")).map_err(|e| e.to_string())?;
    info["statistics"] = note::statistics(&log);
    let collapse = convergence::collapse_diagnostic(&log)?;
    info["status"] = if collapse.is_some() {
        json!("collapse")
    } else {
        json!("complete")
    };
    info["collapse"] = json!(collapse);
    info["rejected_step_fraction"] = json!(convergence::collapse_rejected_step_fraction(
        &log,
        &info["statistics"]
    )?);
    info["operating_point"] = json!(voice::validate_log(&log));
    note::write_json(&out.join("settings.json"), &info)?;
    let ng = plugin_kit_spice::Ngspice::find().map_err(|e| e.to_string())?;
    let mut run = convergence::retained_on_machine(&ng, case, options, &out, MACHINE)?;
    info["startup"] = json!(run.startup);
    info["start_guard_passes"] = json!(run.startup.is_ok());
    if run.collapsed {
        info["partial_time_steps"] = read(&out.join("collapse.json"))?["time_steps"].clone();
        if info["partial_time_steps"]["reached_seconds"]
            .as_f64()
            .is_some_and(|reached| reached >= voice::PREVIOUS_NOTE_HOLD)
        {
            let mut plots = plugin_kit_spice::parse_raw(
                &std::fs::read(out.join("plot0.raw")).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;
            if plots.len() != 1 {
                return Err("missing or extra collapsed transient".into());
            }
            info["hold_capacitor_at_20_ms_volts"] = json!(ms20_lab::measurements::voltage_at(
                &plots.remove(0),
                "keyboard_key_storage",
                voice::PREVIOUS_NOTE_HOLD,
            )?);
        }
    } else {
        let plot = plugin_kit_spice::parse_raw(
            &std::fs::read(out.join("plot0.raw")).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?
        .remove(0);
        info["time_steps"] = note::time_steps(&plot)?;
        info["hold_capacitor_at_20_ms_volts"] =
            read(&out.join("evaluation.json"))?["hold_capacitor_at_20_ms_volts"].clone();
        info["measures_resolved"] = json!(run.measured.is_ok());
    }
    let cpu = info["child_cpu_seconds"]
        .as_f64()
        .ok_or("child CPU unavailable")?;
    if !cpu.is_finite() || cpu <= 0. || accounting["child_exit_status"] != 0 {
        return Err("invalid or CPU-limited Windows child accounting".into());
    }
    run.cpu_seconds = cpu;
    note::write_json(&out.join("settings.json"), &info)?;
    println!(
        "{label} {}: {}, {cpu:.3} CPU s, guard {}",
        case.id(),
        info["status"],
        run.startup.is_ok()
    );
    Ok(run)
}
fn comparison(a: &StudyRun, b: &StudyRun, case: Case) -> Result<convergence::Comparison, String> {
    convergence::compare(
        a.measured
            .as_ref()
            .map_err(|e| format!("reference measure unavailable: {e}"))?,
        b.measured
            .as_ref()
            .map_err(|e| format!("candidate measure unavailable: {e}"))?,
        case,
    )
}
fn study(root: &Path) -> Result<(), String> {
    let mut runs = Vec::new();
    for rung in RUNGS {
        let mut cases = Vec::new();
        for case in Case::ALL {
            cases.push(collect(root, rung.label, case, rung.options)?);
        }
        runs.push(cases);
    }
    let baseline = convergence::BASELINE_INDEX;
    let comparisons: Vec<Vec<_>> = runs
        .iter()
        .map(|r| {
            Case::ALL
                .into_iter()
                .enumerate()
                .map(|(j, c)| comparison(&runs[baseline][j], &r[j], c))
                .collect()
        })
        .collect();
    let baseline_ready = runs[baseline]
        .iter()
        .all(|r| r.startup.is_ok() && r.measured.is_ok() && !r.collapsed && !r.timed_out);
    let eligible = convergence::eligible_candidates(&runs, &comparisons)?;
    let preview = (0..baseline).find(|i| {
        baseline_ready
            && comparisons[*i]
                .iter()
                .zip(&runs[*i])
                .all(|(c, r)| c.as_ref().is_ok_and(|c| r.qualifies(c, true)))
    });
    let mut summary = json!({"status":"no-choice", "machine":MACHINE,"rungs":RUNGS,"cases":Case::ALL,
        "comparison_label":"L3e","selection_candidates":["L0","L1","L3","L3h","L3q"],
        "informational_labels":["L5"],"comparisons_against_baseline":comparisons,
        "baseline_guards_and_measures_pass":baseline_ready,
        "eligible_candidates":eligible.iter().map(|i|RUNGS[*i].label).collect::<Vec<_>>(),"proofs":{},
        "targets":{"period_ppm":58.,"envelope_time_percent":0.1,"harmonics_db":0.1,"residual_db":-60.,"preview_residual_db":-40.},
        "policy":"The prescribed third study, using the lab's unchanged measurements, targets and selection. All comparisons use Windows; child CPU measures cost."});
    let mut chosen = None;
    for i in eligible {
        let half_options = RUNGS[i].options.half_step();
        let half = if let Some(k) = RUNGS.iter().position(|r| r.options == half_options) {
            runs[k].clone()
        } else {
            return Err(format!(
                "prepare native half-step proof for {} before selection",
                RUNGS[i].label
            ));
        };
        let proof: Vec<_> = Case::ALL
            .into_iter()
            .enumerate()
            .map(|(j, c)| comparison(&half[j], &runs[i][j], c))
            .collect();
        let guards: Vec<_> = half
            .iter()
            .map(|r| r.startup.is_ok() && !r.collapsed && !r.timed_out)
            .collect();
        summary["proofs"][RUNGS[i].label] = json!({"comparisons":proof,"half_step_guards_pass":guards,"half_step_options":half_options});
        if proof
            .iter()
            .zip(&guards)
            .all(|(c, g)| *g && c.as_ref().is_ok_and(|c| c.meets_reference_targets))
        {
            chosen = Some(i);
            break;
        }
    }
    if let Some(i) = chosen {
        let p = preview.ok_or("no preview qualifies")?;
        summary["status"] = json!("complete");
        summary["reference_label"] = json!(RUNGS[i].label);
        summary["reference_options"] = json!(RUNGS[i].options);
        summary["preview_label"] = json!(RUNGS[p].label);
        summary["preview_options"] = json!(RUNGS[p].options);
        summary["preview_speedup_by_case"] = json!(
            (0..4)
                .map(|j| runs[i][j].cpu_seconds / runs[p][j].cpu_seconds)
                .collect::<Vec<_>>()
        );
        summary["preview_speedup_total"] = json!(
            runs[i].iter().map(|r| r.cpu_seconds).sum::<f64>()
                / runs[p].iter().map(|r| r.cpu_seconds).sum::<f64>()
        );
    }
    summary["reason"] = json!(if chosen.is_some() {
        "The setting passes all four cases against L3e and its half step."
    } else {
        "No independent candidate meets every target and start guard against L3e; report measured gaps for the lead."
    });
    note::write_json(&root.join("study.json"), &summary)
}
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().collect();
    let root = std::env::var_os("CONVERGENCE_3_RECORDS")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("docs/work/convergence-3-study"));
    match args.get(1).map(String::as_str) {
        Some("prepare") => prepare(&root),
        Some("study") => study(&root),
        Some("collect") => {
            let label = args.get(2).ok_or("rung label")?;
            let case = Case::ALL
                .into_iter()
                .find(|c| Some(c.id()) == args.get(3).map(String::as_str))
                .ok_or("case")?;
            let rung = RUNGS.iter().find(|r| r.label == label).ok_or("rung")?;
            collect(&root, label, case, rung.options).map(|_| ())
        }
        _ => Err("usage: runner prepare | collect rung case | study".into()),
    }
}
