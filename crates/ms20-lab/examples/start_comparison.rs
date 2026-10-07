//! Three CPU-bounded comparisons authorised after the D29 gate.
use ms20_circuit::circuit;
use ms20_lab::{netlist, note, power, voice};
use plugin_kit_spice::{Ngspice, Plot};
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::Path, process::Command, time::Instant};

const DURATION: f64 = 0.025010;
const CPU_LIMIT: u64 = 120;
const NODES: &[&str] = &[
    "vp",
    "vco1_ramp",
    "vco1_timing_terminal",
    "vco1_buffer",
    "vco1_reset_drive",
    "vco1_divider",
    "vco1_reset_collector",
    "vco1_pullup_base",
    "vco1_pw_wiper",
    "vco1_saw",
    "pulse_drive",
    "vco1_sink_drain",
    "vco1_sink_source",
    "vco1_cv",
    "keyboard_key_storage",
    "keyboard_key_hold_gate",
    "exp_control",
];

#[derive(Clone, Copy)]
enum Case {
    A,
    B,
    C,
}
impl Case {
    fn id(self) -> &'static str {
        match self {
            Self::A => "A",
            Self::B => "B",
            Self::C => "C",
        }
    }
    fn sections(self) -> usize {
        if matches!(self, Self::A) { 12 } else { 13 }
    }
    fn previous_release(self) -> [f64; 2] {
        if matches!(self, Self::B) {
            [10e-6, 20e-6]
        } else {
            [0.020, 0.020010]
        }
    }
}

fn deck(case: Case) -> Result<String, String> {
    let setup = voice::Setup::default();
    let mut text = voice::deck_for_duration(&setup, DURATION)?;
    if matches!(case, Case::A) {
        let mvca = netlist::elements(&circuit::section(
            voice::SECTIONS[12],
            &setup.panel,
            &setup.trims,
        )?)?;
        if text.matches(&mvca).count() != 1 {
            return Err("missing unique modulation VCA span".into());
        }
        text = text.replacen(&mvca, "", 1);
    }
    if matches!(case, Case::B) {
        let held = "PWL(0 5 20m 5 20.01m 0";
        if text.matches(held).count() != 1 {
            return Err("missing unique D28 key schedule".into());
        }
        text = text.replacen(held, "PWL(0 5 10u 5 20u 0", 1);
    }
    // Save additional voltages only; no extra analysis, initial state or circuit element.
    text.push_str(&format!(
        ".save {}\n",
        NODES
            .iter()
            .map(|n| format!("v({n})"))
            .collect::<Vec<_>>()
            .join(" ")
    ));
    Ok(text)
}

fn logged_state(log: &str) -> Result<Value, String> {
    let (_, solution) = log
        .split_once("Initial Transient Solution")
        .ok_or("missing operating point")?;
    let solution = solution
        .split("No. of Data Rows")
        .next()
        .ok_or("missing solution table")?;
    let mut nodes = BTreeMap::new();
    for line in solution.lines() {
        let tokens: Vec<_> = line.split_whitespace().collect();
        if tokens.len() == 2 && NODES.contains(&tokens[0]) {
            let value = tokens[1].parse::<f64>().map_err(|e| e.to_string())?;
            if !value.is_finite() {
                return Err("non-finite operating point".into());
            }
            nodes.insert(tokens[0], value);
        }
    }
    if NODES.iter().any(|n| !nodes.contains_key(n)) {
        return Err("short operating-point table".into());
    }
    nodes.insert("0", 0.);
    Ok(json!(nodes))
}

fn stepping(log: &str) -> Result<Value, String> {
    // Require a reported transient operating point before classifying its solve.
    logged_state(log)?;
    let notes: Vec<_> = log
        .lines()
        .filter(|l| l.to_ascii_lowercase().contains("stepping"))
        .collect();
    let joined = notes.join("\n").to_ascii_lowercase();
    let path = if joined.contains("source stepping completed") {
        "source stepping"
    } else if joined.contains("gmin stepping completed") {
        "gmin stepping"
    } else if notes.is_empty() {
        "direct"
    } else {
        return Err("unrecovered operating-point stepping".into());
    };
    Ok(json!({"path":path,"notes":notes}))
}

fn native_state(plot: &Plot) -> Result<Value, String> {
    power::validate_plots(std::slice::from_ref(plot), 1)?;
    note::time_steps(plot)?;
    if plot.get("time").and_then(|t| t.first()).copied() != Some(0.) {
        return Err("initial native point is not t = 0".into());
    }
    let mut nodes = BTreeMap::new();
    for node in NODES {
        let values = plot
            .get(node)
            .ok_or_else(|| format!("missing operating-point vector {node}"))?;
        nodes.insert(*node, values[0]);
    }
    nodes.insert("0", 0.);
    Ok(json!(nodes))
}

fn command(program: &str, args: &[&str]) -> Result<String, String> {
    let result = Command::new(program)
        .args(args)
        .output()
        .map_err(|e| e.to_string())?;
    if !result.status.success() {
        return Err(format!("{program}: {}", result.status));
    }
    Ok(String::from_utf8(result.stdout)
        .map_err(|e| e.to_string())?
        .trim()
        .into())
}

fn run(ng: &Ngspice, case: Case, root: &Path) -> Result<Value, String> {
    let out = root.join(case.id());
    std::fs::create_dir(&out).map_err(|e| e.to_string())?;
    let out = out.canonicalize().map_err(|e| e.to_string())?;
    let bounded = voice::bounded(ng, &out, CPU_LIMIT)?;
    let mut info = json!({"case":case.id(),"commit":command("git", &["rev-parse","HEAD"])?
        ,"created_utc":command("date", &["-u","+%Y-%m-%dT%H:%M:%SZ"])?
        ,"machine":power::machine(),"kernel":command("uname", &["-a"])?
        ,"ngspice":ng.version,"ngspice_path":ng.path,"cpu_limit_seconds":CPU_LIMIT
        ,"duration_seconds":DURATION,"options":voice::OPTIONS,"maximum_step_seconds":2e-6
        ,"sections":voice::SECTIONS[..case.sections()].iter().map(|s|s.id()).collect::<Vec<_>>()
        ,"setup":voice::Setup::default(),"previous_release_seconds":case.previous_release()
        ,"uptime_before":command("uptime", &[])?,"status":"running"});
    note::write_json(&out.join("settings.json"), &info)?;
    let start = Instant::now();
    let result = bounded.run(
        &deck(case)?,
        &[&format!("tran 2u {DURATION:.12e} 0 2u\nrusage all")],
        &out,
    );
    info["wall_seconds"] = json!(start.elapsed().as_secs_f64());
    info["uptime_after"] = json!(command("uptime", &[])?);
    let log = std::fs::read_to_string(out.join("ngspice.log")).map_err(|e| e.to_string())?;
    info["statistics"] = note::statistics(&log);
    for field in ["Total analysis time (seconds)", "Accepted timepoints"] {
        if info["statistics"][field].as_f64().is_none_or(|v| v <= 0.) {
            return Err(format!("missing or invalid {field}"));
        }
    }
    info["operating_point"] = stepping(&log)?;
    info["logged_operating_point_volts"] = logged_state(&log)?;
    let plot = match result {
        Ok(mut plots) if plots.len() == 1 => {
            let plot = plots.remove(0);
            voice::validate(&plot, DURATION)?;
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
    info["native_operating_point_volts"] = native_state(&plot)?;
    info["time_steps"] = note::time_steps(&plot)?;
    note::write_json(&out.join("settings.json"), &info)?;
    eprintln!(
        "{}: {}, {} s, {} CPU s, {}",
        case.id(),
        info["status"],
        info["time_steps"]["reached_seconds"],
        info["statistics"]["Total analysis time (seconds)"],
        info["operating_point"]["path"]
    );
    Ok(info)
}

fn execute(root: &Path) -> Result<(), String> {
    let ng = Ngspice::find().map_err(|e| e.to_string())?;
    if ng.version != plugin_kit_spice::REFERENCE {
        return Err("requires ngspice 47".into());
    }
    let load: f64 = std::fs::read_to_string("/proc/loadavg")
        .map_err(|e| e.to_string())?
        .split_whitespace()
        .next()
        .ok_or("missing load")?
        .parse::<f64>()
        .map_err(|e| e.to_string())?;
    if !load.is_finite() || load > 24. {
        return Err("omarchy load exceeds 24".into());
    }
    std::fs::create_dir(root).map_err(|e| e.to_string())?;
    std::fs::write(root.join(".gitignore"), "*.raw\nngspice-bounded.sh\n")
        .map_err(|e| e.to_string())?;
    let mut runs = Vec::new();
    for case in [Case::A, Case::B, Case::C] {
        runs.push(run(&ng, case, root)?);
        note::write_json(&root.join("comparison.json"), &json!({"runs":runs}))?;
    }
    let historical = Path::new("docs/work/voice/full/ngspice.log");
    let log = std::fs::read_to_string(historical).map_err(|e| e.to_string())?;
    note::write_json(
        &root.join("historical.json"),
        &json!({"log":historical,"deck":"docs/work/voice/full/circuit.cir",
        "operating_point":stepping(&log)?,"logged_operating_point_volts":logged_state(&log)?,
        "statistics":note::statistics(&log),"precision":"printed ngspice log; original native rawfile is unavailable"}),
    )?;
    Ok(())
}

fn main() {
    let result = std::env::args()
        .nth(1)
        .ok_or("requires a fresh output directory".into())
        .and_then(|p| execute(Path::new(&p)));
    if let Err(error) = result {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_requested_section_and_start_changes_distinguish_the_three_decks() {
        let a = deck(Case::A).expect("A");
        let b = deck(Case::B).expect("B");
        let c = deck(Case::C).expect("C");
        let setup = voice::Setup::default();
        let mvca = netlist::elements(
            &circuit::section(voice::SECTIONS[12], &setup.panel, &setup.trims).expect("parts"),
        )
        .expect("elements");
        assert_eq!(a, c.replacen(&mvca, "", 1));
        assert_eq!(
            b,
            c.replacen("PWL(0 5 20m 5 20.01m 0", "PWL(0 5 10u 5 20u 0", 1)
        );
        assert!(a.contains(voice::OPTIONS) && !a.contains("reltol") && !a.contains("trtol"));
        assert!(!a.contains("v_absent_white") && !c.contains("v_noise_series"));
        for d in [&a, &b, &c] {
            assert!(!d.contains(".ic ") && !d.contains("uic"));
        }
    }
    #[test]
    fn operating_point_parser_requires_finite_complete_data_and_classifies_recovered_paths() {
        let table = NODES.iter().map(|n| format!("{n} 1\n")).collect::<String>();
        let direct = format!("Initial Transient Solution\n{table}No. of Data Rows");
        assert_eq!(stepping(&direct).expect("direct")["path"], "direct");
        let gmin = format!(
            "Note: Starting dynamic gmin stepping\nNote: Dynamic gmin stepping completed\n{direct}"
        );
        assert_eq!(stepping(&gmin).expect("gmin")["path"], "gmin stepping");
        assert_eq!(
            stepping(&format!("Note: Source stepping completed\n{direct}")).expect("source")["path"],
            "source stepping"
        );
        assert!(stepping(&format!("Note: Dynamic gmin stepping failed\n{direct}")).is_err());
        assert!(logged_state(&direct.replace("vco1_ramp 1", "vco1_ramp NaN")).is_err());
        assert!(logged_state(&direct.replace("vco1_ramp 1\n", "")).is_err());
        assert!(logged_state("").is_err());
    }

    #[test]
    fn native_operating_point_rejects_nan_short_missing_and_nonzero_initial_time() {
        let mut names = vec!["time".into()];
        names.extend(NODES.iter().map(|n| format!("v({n})")));
        let mut real = vec![vec![0., 1e-6, 2e-6, 3e-6]];
        real.extend(NODES.iter().map(|_| vec![1.; 4]));
        let clean = Plot {
            name: "test".into(),
            names,
            real,
            complex: vec![],
        };
        assert_eq!(
            native_state(&clean).expect("initial state")["vco1_ramp"],
            1.
        );
        for mutation in 0..4 {
            let mut bad = clean.clone();
            match mutation {
                0 => bad.real[1][0] = f64::NAN,
                1 => {
                    bad.real[1].pop();
                }
                2 => bad.names[1] = "missing".into(),
                _ => bad.real[0][0] = 1e-9,
            }
            assert!(native_state(&bad).is_err());
        }
        let mut short = clean;
        for v in &mut short.real {
            v.truncate(1);
        }
        assert!(native_state(&short).is_err());
    }
}
