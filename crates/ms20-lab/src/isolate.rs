//! The lead's bounded KLM-128 isolation experiment, without model or solver changes.
use crate::{aux, netlist, note, power, voice};
use ms20_circuit::{circuit, part::Section};
use plugin_kit_spice::{Ngspice, Plot};
use serde_json::{Value, json};
use std::{collections::BTreeSet, fmt::Write, path::Path, process::Command, time::Instant};

pub const DURATION: f64 = 50e-6;
pub const CPU_LIMIT: u64 = 30;
pub const AUXILIARY: [Section; 4] = [
    Section::Wheel,
    Section::Noise,
    Section::SampleHold,
    Section::ModulationVca,
];
pub const WINDOW: [f64; 2] = [19e-6, 24e-6];

/// Replace only the typed section list, noise fixture when absent, and saved vectors.
/// The original voice builder supplies the options, rails, models and key timing.
pub fn deck(extra: &[Section]) -> Result<String, String> {
    if extra
        .iter()
        .enumerate()
        .any(|(i, s)| !AUXILIARY.contains(s) || extra[..i].contains(s))
    {
        return Err("unique KLM-128 sections required".into());
    }
    let setup = voice::Setup::default();
    let full = netlist::elements(&circuit::parts(
        &voice::SECTIONS,
        &setup.panel,
        &setup.trims,
    )?)?;
    let mut sections = voice::SECTIONS[..12].to_vec();
    sections.extend_from_slice(extra);
    let selected = netlist::elements(&circuit::parts(&sections, &setup.panel, &setup.trims)?)?;
    let mut text = voice::deck_for_duration(&setup, DURATION)?;
    if text.matches(&full).count() != 1 {
        return Err("voice elements are not one unique span".into());
    }
    text = text.replacen(&full, &selected, 1);
    text.push_str(&if extra.contains(&Section::Noise) {
        aux::noise_voltage(DURATION)?
    } else {
        "v_absent_white white 0 0\n".into()
    });
    let save = text
        .lines()
        .find(|line| line.starts_with(".save "))
        .ok_or("missing voice save directive")?
        .to_owned();
    Ok(text.replace(&save, ".save all"))
}

/// Accepted-point diagnostics also work on explicitly labelled partial runs.
/// A partial plot is never validated as a complete transient or accepted as audio.
pub fn diagnostics(plot: &Plot, window: [f64; 2]) -> Result<Value, String> {
    power::validate_plots(std::slice::from_ref(plot), 1)?;
    let steps = note::time_steps(plot)?;
    let time = plot.get("time").ok_or("missing time")?;
    if !plot.complex.is_empty()
        || time[0] != 0.0
        || window.iter().any(|t| !t.is_finite())
        || window[0] < 0.0
        || window[1] <= window[0]
        || *time.last().ok_or("short time")? < window[0]
    {
        return Err("invalid or short diagnostic window".into());
    }
    let intervals: Vec<_> = time
        .windows(2)
        .enumerate()
        .filter(|(_, t)| t[0] >= window[0] && t[1] <= window[1])
        .map(|(i, _)| i)
        .collect();
    if intervals.len() < 2 {
        return Err("fewer than two diagnostic intervals".into());
    }
    let mut fastest = Vec::new();
    for (name, values) in plot.names.iter().zip(&plot.real) {
        if !name.starts_with("v(") {
            continue;
        }
        let i = *intervals
            .iter()
            .max_by(|a, b| {
                let slope =
                    |i: usize| ((values[i + 1] - values[i]) / (time[i + 1] - time[i])).abs();
                slope(**a).total_cmp(&slope(**b))
            })
            .ok_or("missing diagnostic slope")?;
        let slope = (values[i + 1] - values[i]) / (time[i + 1] - time[i]);
        if !slope.is_finite() {
            return Err("non-finite diagnostic slope".into());
        }
        let a = intervals[0];
        let b = intervals[intervals.len() - 1] + 1;
        let low = values[a..=b].iter().copied().fold(f64::INFINITY, f64::min);
        let high = values[a..=b]
            .iter()
            .copied()
            .fold(f64::NEG_INFINITY, f64::max);
        fastest.push(
            json!({"node":name,"maximum_abs_slope_volts_per_second":slope.abs(),
            "signed_slope_volts_per_second":slope,"interval_seconds":[time[i],time[i+1]],
            "delta_volts":values[i+1]-values[i],"step_seconds":time[i+1]-time[i],
            "range_volts":[low,high],"excursion_volts":high-low}),
        );
    }
    if fastest.is_empty() {
        return Err("no diagnostic voltages".into());
    }
    fastest.sort_by(|a, b| {
        b["maximum_abs_slope_volts_per_second"]
            .as_f64()
            .expect("finite slope")
            .total_cmp(
                &a["maximum_abs_slope_volts_per_second"]
                    .as_f64()
                    .expect("finite slope"),
            )
    });
    fastest.truncate(20);
    Ok(json!({"time_steps":steps,"requested_window_seconds":window,
        "observed_window_seconds":[time[intervals[0]],time[intervals[intervals.len()-1]+1]],
        "fastest_voltage_nodes":fastest}))
}

fn command(program: &str, args: &[&str]) -> Result<String, String> {
    let output = Command::new(program)
        .args(args)
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(format!("{program}: {}", output.status));
    }
    Ok(String::from_utf8(output.stdout)
        .map_err(|e| e.to_string())?
        .trim()
        .into())
}

fn keyboard_csv(plot: &Plot, out: &Path) -> Result<(), String> {
    let time = plot.get("time").ok_or("missing time")?;
    let required = [
        "key_pressed",
        "keyboard_keyboard_bus",
        "keyboard_key_channel",
        "keyboard_key_hold_gate",
        "keyboard_key_storage",
        "keyboard_cv",
        "keyboard_key_hold_base",
        "keyboard_key_hold_emitter",
        "keyboard_key_detect",
        "keyboard_key_edge_collector",
        "eg1_negative",
        "eg1_mvca",
    ];
    let optional = [
        "noise_junction",
        "white",
        "pink",
        "mvca_base",
        "mvca_emitter",
        "x_mvca_photo.light",
        "sh_clock",
        "sh_gate",
        "sh_storage",
    ];
    let mut nodes = required.to_vec();
    if nodes.iter().any(|n| plot.get(n).is_none()) {
        return Err("missing keyboard probe".into());
    }
    nodes.extend(optional.into_iter().filter(|n| plot.get(n).is_some()));
    let mut text = format!("time,{}\n", nodes.join(","));
    for (i, t) in time.iter().enumerate() {
        write!(text, "{t:.17e}").expect("write string");
        for node in &nodes {
            write!(text, ",{:.17e}", plot.get(node).ok_or("missing node")?[i])
                .expect("write string");
        }
        text.push('\n');
    }
    std::fs::write(out.join("keyboard.csv"), text).map_err(|e| e.to_string())
}

fn recorded_diagnostics(plot: &Plot) -> Result<Value, String> {
    let time = plot.get("time").ok_or("missing time")?;
    let end = *time.last().ok_or("empty time")?;
    if end < WINDOW[0] {
        let fallback = [(end - 5e-6).max(0.0), end];
        return Ok(json!({"time_steps":note::time_steps(plot)?,
            "requested_window_seconds":WINDOW,
            "requested_window_unavailable":"trace ends before the requested window",
            "last_saved_window":diagnostics(plot,fallback)?}));
    }
    diagnostics(plot, WINDOW)
}

pub fn run(ng: &Ngspice, extra: &[Section], out: &Path) -> Result<Value, String> {
    if ng.version != plugin_kit_spice::REFERENCE || !ng.path.is_file() {
        return Err("isolation requires an existing ngspice 47 executable".into());
    }
    if out.is_dir() {
        return analyse(extra, out);
    }
    let load = std::fs::read_to_string("/proc/loadavg").map_err(|e| e.to_string())?;
    let load: f64 = load
        .split_whitespace()
        .next()
        .ok_or("missing load")?
        .parse::<f64>()
        .map_err(|e| e.to_string())?;
    if !load.is_finite() || load > 24.0 {
        return Err("omarchy load exceeds 24".into());
    }
    let text = deck(extra)?;
    std::fs::create_dir(out).map_err(|e| format!("fresh run directory: {e}"))?;
    let out = out.canonicalize().map_err(|e| e.to_string())?;
    let bounded = voice::bounded(ng, &out, CPU_LIMIT)?;
    let mut info = json!({"commit":command("git", &["rev-parse","HEAD"])?,
        "created_utc":command("date", &["-u","+%Y-%m-%dT%H:%M:%SZ"])?,
        "machine":power::machine(),"kernel":command("uname", &["-a"])?,
        "ngspice":ng.version,"ngspice_path":ng.path,"cpu_limit_seconds":CPU_LIMIT,
        "duration_seconds":DURATION,"setup":voice::Setup::default(),
        "base_sections":voice::SECTIONS[..12].iter().map(|s|s.id()).collect::<Vec<_>>(),
        "added_sections":extra.iter().map(|s|s.id()).collect::<Vec<_>>(),
        "options":voice::OPTIONS,"maximum_step_seconds":2e-6,"saved":"all",
        "uptime_before":command("uptime", &[])?,"status":"running"});
    note::write_json(&out.join("settings.json"), &info)?;
    let start = Instant::now();
    let result = bounded.run(&text, &["tran 2u 50u 0 2u\nrusage all"], &out);
    info["wall_seconds"] = json!(start.elapsed().as_secs_f64());
    info["uptime_after"] = json!(command("uptime", &[])?);
    let log = std::fs::read_to_string(out.join("ngspice.log")).map_err(|e| e.to_string())?;
    let stats = note::statistics(&log);
    for field in ["Total analysis time (seconds)", "Accepted timepoints"] {
        let value = stats[field]
            .as_f64()
            .ok_or_else(|| format!("missing {field}"))?;
        if value <= 0.0 {
            return Err(format!("invalid {field}"));
        }
    }
    info["analysis_cpu_seconds"] = stats["Total analysis time (seconds)"].clone();
    info["accepted_timepoints"] = stats["Accepted timepoints"].clone();
    info["ngspice_statistics"] = stats;
    let plot = match result {
        Ok(mut plots) if plots.len() == 1 => {
            let plot = plots.remove(0);
            crate::audio::validate(&plot, DURATION)?;
            info["status"] = json!("passed");
            plot
        }
        Ok(_) => return Err("wrong transient count".into()),
        Err(error) => {
            info["status"] = json!("failed");
            info["error"] = json!(error.to_string());
            let mut plots = plugin_kit_spice::parse_raw(
                &std::fs::read(out.join("plot0.raw")).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;
            if plots.len() != 1 {
                return Err("wrong partial transient count".into());
            }
            plots.remove(0)
        }
    };
    info["keyboard_failure_reproduced"] =
        json!(log.contains("Timestep too small") && log.contains("j_keyboard_j23"));
    note::write_json(&out.join("settings.json"), &info)?;
    info["diagnostics"] = recorded_diagnostics(&plot)?;
    keyboard_csv(&plot, &out)?;
    note::write_json(&out.join("settings.json"), &info)?;
    eprintln!(
        "{}: {} at {} s; {} CPU s",
        out.display(),
        info["status"],
        info["diagnostics"]["time_steps"]["reached_seconds"],
        info["analysis_cpu_seconds"]
    );
    Ok(info)
}

/// Resume analysis after a measuring error, without executing another transient.
fn analyse(extra: &[Section], out: &Path) -> Result<Value, String> {
    let path = out.join("settings.json");
    let mut info: Value =
        serde_json::from_str(&std::fs::read_to_string(&path).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
    let executable_deck =
        std::fs::read_to_string(out.join("circuit.cir")).map_err(|e| e.to_string())?;
    if !executable_deck.starts_with(deck(extra)?.trim_end())
        || info["duration_seconds"] != DURATION
        || info["added_sections"] != json!(extra.iter().map(|s| s.id()).collect::<Vec<_>>())
        || info["machine"] != power::machine()
    {
        return Err("retained diagnostic settings differ".into());
    }
    let log = std::fs::read_to_string(out.join("ngspice.log")).map_err(|e| e.to_string())?;
    if !log.lines().any(|line| line.trim() == "ngspice-47 done") {
        return Err("retained simulator did not complete".into());
    }
    let errors: Vec<_> = log
        .lines()
        .filter(|line| {
            let line = line.to_ascii_lowercase();
            [
                "error:",
                "warning:",
                "singular matrix",
                "timestep too small",
                "aborted",
                "doanalyses:",
            ]
            .iter()
            .any(|term| line.contains(term))
        })
        .collect();
    if info["status"] == "running" {
        if errors.is_empty() {
            return Err("missing original simulator result for retained run".into());
        }
        info["status"] = json!("failed");
        info["error"] = json!(errors.join("\n"));
        info["result_recovered_from"] = json!(
            "logged simulator diagnostics; original analysis stopped at sparse diagnostic window"
        );
    } else if info["status"] == "passed" && !errors.is_empty() {
        return Err("retained passed run has simulator diagnostics".into());
    } else if info["status"] != "passed" && info["status"] != "failed" {
        return Err("missing original simulator result".into());
    }
    let stats = note::statistics(&log);
    for field in ["Total analysis time (seconds)", "Accepted timepoints"] {
        if stats[field].as_f64().is_none_or(|v| v <= 0.0) {
            return Err(format!("missing {field}"));
        }
    }
    info["analysis_cpu_seconds"] = stats["Total analysis time (seconds)"].clone();
    info["accepted_timepoints"] = stats["Accepted timepoints"].clone();
    info["ngspice_statistics"] = stats;
    info["keyboard_failure_reproduced"] =
        json!(log.contains("Timestep too small") && log.contains("j_keyboard_j23"));
    let mut plots = plugin_kit_spice::parse_raw(
        &std::fs::read(out.join("plot0.raw")).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    if plots.len() != 1 {
        return Err("wrong retained transient count".into());
    }
    let plot = plots.remove(0);
    if info["status"] == "passed" {
        crate::audio::validate(&plot, DURATION)?;
    }
    info["diagnostics"] = recorded_diagnostics(&plot)?;
    keyboard_csv(&plot, out)?;
    note::write_json(&path, &info)?;
    Ok(info)
}

pub fn execute(out: &Path) -> Result<(), String> {
    let ng = Ngspice::find().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(out).map_err(|e| format!("experiment directory: {e}"))?;
    std::fs::write(out.join(".gitignore"), "*.raw\nngspice-bounded.sh\n")
        .map_err(|e| e.to_string())?;
    let mut runs = vec![run(&ng, &[], &out.join("base"))?];
    note::write_json(&out.join("runs.json"), &json!(runs))?;
    if runs[0]["status"] != "passed" {
        return Err("twelve-section control failed".into());
    }
    for section in AUXILIARY {
        runs.push(run(&ng, &[section], &out.join(section.id()))?);
        note::write_json(&out.join("runs.json"), &json!(runs))?;
    }
    if runs[1..]
        .iter()
        .all(|run| run["keyboard_failure_reproduced"] == false)
    {
        for (i, one) in AUXILIARY.iter().enumerate() {
            for two in &AUXILIARY[i + 1..] {
                runs.push(run(
                    &ng,
                    &[*one, *two],
                    &out.join(format!("{}-{}", one.id(), two.id())),
                )?);
                note::write_json(&out.join("runs.json"), &json!(runs))?;
            }
        }
    }
    // The negative control uses the production order, rather than AUXILIARY's test order.
    runs.push(run(&ng, &AUXILIARY, &out.join("whole"))?);
    note::write_json(&out.join("runs.json"), &json!(runs))?;
    let setup = voice::Setup::default();
    let base_nodes: BTreeSet<_> =
        circuit::parts(&voice::SECTIONS[..12], &setup.panel, &setup.trims)?
            .into_iter()
            .flat_map(|p| p.nodes)
            .collect();
    let mut connections = serde_json::Map::new();
    for s in AUXILIARY {
        let nodes: BTreeSet<_> = circuit::section(s, &setup.panel, &setup.trims)?
            .into_iter()
            .flat_map(|p| p.nodes)
            .collect();
        connections.insert(
            s.id().into(),
            json!(nodes.intersection(&base_nodes).collect::<Vec<_>>()),
        );
    }
    note::write_json(&out.join("shared-nets.json"), &json!(connections))
}
