//! Bounded, standalone diagnostic. Production parts and cards are read only.
use ms20_circuit::{circuit, part::Section};
use ms20_lab::{
    audio,
    convergence::{L3Q, LADDER, SolverOptions},
    models, netlist, note, voice,
};
use plugin_kit_spice::{Ngspice, Plot};
use serde_json::{Value, json};
use std::{
    fmt::Write,
    path::{Path, PathBuf},
    time::Instant,
};
const DURATION: f64 = 0.050;
const CPU_LIMIT: u64 = 120;
const ROOT: &str = "docs/work/smoothness";
fn saw(f: f64, a: f64) -> String {
    format!("{a}*2/pi*atan(sin(2*pi*{f}*time)/(.03+1-cos(2*pi*{f}*time)))")
}
fn fixtures(sections: &[Section]) -> String {
    let has = |s| sections.contains(&s);
    let mut s = String::new();
    if has(Section::Keyboard) {
        s.push_str("v_fixture_key key_pressed 0 PWL(0 5 20m 5 20.01m 0 35m 0 35.01m 5)\n");
        if !has(Section::Vco1) {
            s.push_str("r_fixture_pitch_load keyboard_cv 0 1e6\n");
        }
        s.push_str("r_fixture_gate_load keyboard_normal_trigger 0 1e6\nr_fixture_trigger_load keyboard_trigger 0 1e6\n");
    }
    if (has(Section::Vco1) || has(Section::Vco2)) && !has(Section::Keyboard) {
        s.push_str("v_fixture_pitch vco1_cv 0 4.19296389072\n");
    }
    if (has(Section::Vco1) || has(Section::Vco2)) && !has(Section::TotalModulation) {
        s.push_str("v_fixture_exponential exp_control 0 -1.01016705828e-5\n");
    }
    if has(Section::Vco1) {
        s.push_str(
            "r_fixture_saw_load vco1_saw_wave 0 50k\nr_fixture_pulse_load pulse_drive 0 100k\n",
        );
    }
    if has(Section::Vco2) {
        s.push_str(
            "r_fixture_saw_load2 vco2_saw 0 50k\nr_fixture_pulse_load2 vco2_comparator 0 100k\n",
        );
    }
    if has(Section::Ring) {
        s.push_str("b_fixture_pulse1 pulse_drive 0 V={14*tanh(20*sin(2*pi*551.54*time))}\nb_fixture_pulse2 vco2_comparator 0 V={14*tanh(20*sin(2*pi*551.20*time+.3))}\n");
    }
    if has(Section::Mixer) {
        for (node, f, a) in [("vco1_saw_wave", 551.54, 3.), ("vco2_saw", 551.20, 3.)] {
            writeln!(s, "b_fixture_{node} {node} 0 V={{{}}}", saw(f, a)).unwrap();
        }
        s.push_str("r_fixture_mix_load mixed 0 20k\n");
    }
    if has(Section::TotalModulation) {
        s.push_str("b_fixture_mg mg_triangle 0 V={2.8*2/pi*asin(.999*sin(2*pi*10*time))}\nb_fixture_eg1 eg1_vco 0 V={-4.9666*(1+tanh((time-.035)/.005))/2}\n");
    }
    if has(Section::HighPass) {
        writeln!(s, "b_fixture_mixed mixed 0 V={{{}}}", saw(551.54, 6.)).unwrap();
    }
    if has(Section::LowPass) {
        s.push_str(&netlist::elements(&circuit::hp::rail_parts()).unwrap());
        writeln!(s, "b_fixture_lp lp_input 0 V={{{}}}", saw(551.54, 0.004)).unwrap();
    }
    if has(Section::HighPass) || has(Section::LowPass) {
        s.push_str("b_fixture_vcf eg2_vcf 0 V={-.000592-.6859*(1+tanh((time-.032)/.002))/2}\nb_fixture_total to_vcf 0 V={2.8*2/pi*asin(.999*sin(2*pi*10*time))}\n");
    }
    if has(Section::VcaOutput) {
        writeln!(s, "b_fixture_audio lp_out 0 V={{{}}}", saw(551.54, 0.2)).unwrap();
        s.push_str("b_fixture_vca eg2_vca 0 V={.699646*(1-tanh((time-.032)/.002))/2}\n");
    }
    if has(Section::Eg1) {
        s.push_str("v_fixture_eg1_gate eg2_trigger 0 PWL(0 -.216 20m -.216 20.01m 13.856 35m 13.856 35.01m -.216)\n");
    }
    if has(Section::Eg2) {
        s.push_str("v_fixture_eg2_gate keyboard_normal_trigger 0 PWL(0 -.216 20m -.216 20.01m 13.856 35m 13.856 35.01m -.216)\n");
    }
    if has(Section::ModulationVca) {
        s.push_str(
            "b_fixture_control eg1_mvca 0 V={.000234+4.648168*(1-tanh((time-.040)/.004))/2}\n",
        );
    }
    s
}
fn sections(id: &str) -> Vec<Section> {
    if id == "pitch-pair" {
        vec![
            Section::Keyboard,
            Section::Vco1,
            Section::Vco2,
            Section::TotalModulation,
        ]
    } else {
        vec![
            *voice::SECTIONS
                .iter()
                .find(|s| s.id() == id)
                .expect("known section"),
        ]
    }
}
fn outputs(id: &str) -> &'static [&'static str] {
    match id {
        "keyboard" => &[
            "keyboard_key_storage",
            "keyboard_cv",
            "keyboard_normal_trigger",
        ],
        "vco1" => &["vco1_ramp", "vco1_saw_wave"],
        "vco2" => &["vco2_ramp", "vco2_saw"],
        "ring" => &["ring_wave"],
        "mixer" => &["mixed"],
        "total" => &["exp_control", "to_vcf"],
        "hp" => &["hp_out"],
        "lp" => &["lp_out"],
        "vca" => &["signal_output"],
        "eg1" => &["eg1_negative", "eg1_vco", "eg1_mvca"],
        "eg2" => &["eg2_vca", "eg2_vcf"],
        "mg" => &["mg_triangle", "mg_pulse"],
        "mvca" => &["mvca_output", "mvca_led_cathode"],
        "pitch-pair" => &[
            "keyboard_key_storage",
            "vco1_ramp",
            "vco2_ramp",
            "exp_control",
        ],
        _ => panic!("unknown outputs {id}"),
    }
}
fn baseline(id: &str, options: SolverOptions) -> Result<String, String> {
    let setup = voice::Setup::default();
    let sections = sections(id);
    let parts = circuit::parts(&sections, &setup.panel, &setup.trims)?;
    let mut s = format!(
        "MS-20 smoothness localisation: {id}; production cards\n.temp 25\n{}\n",
        options.statement()?
    );
    s.push_str(&models::library());
    for (n, v) in circuit::RAILS {
        writeln!(s, "v_rail_{n} {n} 0 {v}").unwrap();
    }
    s.push_str(&netlist::elements(&parts)?);
    s.push_str(&fixtures(&sections));
    Ok(s)
}
fn validate(plot: &Plot, duration: f64, maximum_step: f64, id: &str) -> Result<(), String> {
    audio::validate_with_step(plot, duration, maximum_step)?;
    for (n, v) in circuit::RAILS {
        if plot
            .get(n)
            .ok_or("missing rail")?
            .iter()
            .any(|x| (*x - v).abs() > 1e-9)
        {
            return Err("wrong rail".into());
        }
    }
    for n in outputs(id) {
        plot.get(n)
            .ok_or_else(|| format!("missing section output {n}"))?;
    }
    Ok(())
}
fn activity(plot: &Plot, id: &str) -> Value {
    let mut result = json!({});
    let time = plot.get("time").unwrap();
    for n in outputs(id) {
        if let Some(v) = plot.get(n) {
            let a = time.partition_point(|x| *x < 0.010);
            let vals = &v[a..];
            if vals.is_empty() {
                continue;
            }
            let lo = vals.iter().copied().reduce(f64::min).unwrap();
            let hi = vals.iter().copied().reduce(f64::max).unwrap();
            let mid = (lo + hi) / 2.;
            let rises = vals
                .windows(2)
                .filter(|w| w[0] < mid && w[1] >= mid)
                .count();
            result[*n] = json!({"minimum":lo,"maximum":hi,"swing_volts":hi-lo,"rising_midrange_crossings_after_10_ms":rises});
        }
    }
    result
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
        path: wrapper,
        version: ng.version.clone(),
    };
    let bounded = voice::bounded(&accounted, &out, CPU_LIMIT)?;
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
    record["machine"] = json!("lab-linux");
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
        record["activity"] = activity(&plot, id);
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
fn verify_records() -> Result<(), String> {
    if std::fs::read_to_string(Path::new(ROOT).join("production-models.txt"))
        .map_err(|e| e.to_string())?
        != models::library()
    {
        return Err("production model snapshot differs from current library".into());
    }
    for entry in std::fs::read_dir(ROOT).map_err(|e| e.to_string())? {
        let dir = entry.map_err(|e| e.to_string())?.path();
        let path = dir.join("record.json");
        if !path.exists() {
            continue;
        }
        let mut r: Value =
            serde_json::from_str(&std::fs::read_to_string(&path).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
        let id = r["section"].as_str().ok_or("missing section")?.to_string();
        let step = r["options"]["maximum_step_seconds"]
            .as_f64()
            .ok_or("missing maximum step")?;
        let log = std::fs::read_to_string(dir.join("ngspice.log")).map_err(|e| e.to_string())?;
        let stats = note::statistics(&log);
        if stats != r["statistics"] || json!(fraction(&stats)) != r["rejected_fraction"] {
            return Err("retained statistics differ".into());
        }
        if r["outcome"] == "cpu-limit" {
            let status = r["child_exit_status"]
                .as_i64()
                .ok_or("missing exit status")?;
            let cpu = r["child_cpu_seconds"].as_f64().ok_or("missing cpu")?;
            if !cpu.is_finite() || !convergence_cpu_limit(status as i32, cpu, &log) {
                return Err("inconsistent CPU limit record".into());
            }
            r["saved_plot_verified"] = json!(false);
            note::write_json(&path, &r)?;
            continue;
        }
        let bytes = std::fs::read(dir.join("plot0.raw")).map_err(|e| e.to_string())?;
        let plots = plugin_kit_spice::parse_raw(&bytes).map_err(|e| e.to_string())?;
        if plots.len() != 1 {
            return Err("missing or extra retained plot".into());
        }
        let p = &plots[0];
        let t = p.get("time").ok_or("missing retained time")?;
        let end = if r["outcome"] == "complete" {
            DURATION
        } else {
            *t.last().ok_or("empty retained time")?
        };
        validate(p, end, step, &id)?;
        if r["outcome"] == "complete"
            && (voice::validate_log(&log).is_err()
                || stats["Accepted timepoints"].as_f64() != Some(t.len() as f64)
                || r["child_exit_status"] != 0
                || r["kit_result"]["Ok"] != 1)
        {
            return Err(format!("inconsistent completed record {}", dir.display()));
        }
        let w = t
            .windows(2)
            .filter(|w| w[0] >= 100e-6)
            .min_by(|a, b| (a[1] - a[0]).total_cmp(&(b[1] - b[0])))
            .ok_or("no interior step")?;
        r["smallest_after_100_us"] = json!({"step_seconds":w[1]-w[0],"at_seconds":w[0]});
        r["saved_plot_verified"] = json!(true);
        note::write_json(&path, &r)?;
    }
    Ok(())
}
fn write_decks() -> Result<(), String> {
    let mut jobs: Vec<_> = voice::SECTIONS
        .iter()
        .flat_map(|s| [(s.id(), "L6", LADDER[6]), (s.id(), "L3q", L3Q)])
        .collect();
    jobs.push(("pitch-pair", "L6", LADDER[6]));
    for (id, label, options) in jobs {
        let dir = PathBuf::from(ROOT).join(format!("{label}-{id}-production"));
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let path = dir.join("input.cir");
        let deck = baseline(id, options)?;
        if path.exists() {
            if std::fs::read_to_string(&path).map_err(|e| e.to_string())? != deck {
                return Err("existing baseline deck differs".into());
            }
        } else {
            std::fs::write(path, deck).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}
fn execute_baseline() -> Result<(), String> {
    let ng = Ngspice::find().map_err(|e| e.to_string())?;
    if ng.version != "ngspice-47" {
        return Err("requires ngspice 47".into());
    }
    std::fs::create_dir_all(ROOT).map_err(|e| e.to_string())?;
    std::fs::write(
        Path::new(ROOT).join("production-models.txt"),
        models::library(),
    )
    .map_err(|e| e.to_string())?;
    let setup = voice::Setup::default();
    let mut inventory = vec![];
    for section in voice::SECTIONS {
        let parts = circuit::section(section, &setup.panel, &setup.trims)?;
        inventory.push(json!({"section":section.id(),"parts":parts}));
    }
    note::write_json(
        &Path::new(ROOT).join("inventory.json"),
        &json!({"setup":setup,"sections":inventory}),
    )?;
    let mut jobs = vec![];
    for section in voice::SECTIONS {
        for (label, o) in [("L6", LADDER[6]), ("L3q", L3Q)] {
            jobs.push((section.id().to_string(), label, o));
        }
    }
    jobs.push(("pitch-pair".into(), "L6", LADDER[6]));
    let mut records = vec![];
    for group in jobs.chunks(3) {
        let results = std::thread::scope(|scope| {
            let handles: Vec<_> = group
                .iter()
                .map(|(id, label, o)| {
                    let ng = &ng;
                    scope.spawn(move || {
                        let deck = baseline(id, *o)?;
                        run(ng, id, label, "production", &deck, *o)
                    })
                })
                .collect();
            handles
                .into_iter()
                .map(|h| {
                    h.join()
                        .map_err(|_| "diagnostic panic".to_string())
                        .and_then(|r| r)
                })
                .collect::<Vec<_>>()
        });
        for result in results {
            records.push(result?);
        }
        note::write_json(
            &Path::new(ROOT).join("baseline.json"),
            &json!({"records":records}),
        )?;
    }
    Ok(())
}
fn main() {
    let args: Vec<_> = std::env::args().collect();
    let result = if args.len() == 5 && args[1] == "one" {
        (|| {
            let ng = Ngspice::find().map_err(|e| e.to_string())?;
            if ng.version != "ngspice-47" {
                return Err("requires ngspice 47".into());
            }
            let deck = std::fs::read_to_string(&args[4]).map_err(|e| e.to_string())?;
            run(&ng, &args[2], "L6", &args[3], &deck, LADDER[6]).map(|_| ())
        })()
    } else if args.len() == 2 && args[1] == "verify" {
        verify_records()
    } else if args.len() == 2 && args[1] == "decks" {
        write_decks()
    } else if args.len() == 1 {
        execute_baseline()
    } else {
        Err("usage: diagnostic [decks | verify | one SECTION FAMILY DECK]".into())
    };
    if let Err(e) = result {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixtures_and_native_sections_are_explicit() {
        for section in voice::SECTIONS {
            let deck = baseline(section.id(), LADDER[6]).unwrap();
            assert!(deck.contains(&models::library()));
            assert!(deck.contains(&LADDER[6].statement().unwrap()));
            assert!(!deck.to_lowercase().contains("uic"));
            assert!(!outputs(section.id()).is_empty());
        }
        let pair = baseline("pitch-pair", LADDER[6]).unwrap();
        assert!(!pair.contains("v_fixture_pitch "));
        assert!(!pair.contains("v_fixture_exponential "));
        assert!(pair.contains("v_fixture_key "));
    }
    #[test]
    fn rejected_fraction_rejects_missing_nonfinite_and_invalid_counts() {
        for stats in [
            json!({}),
            json!({"Accepted timepoints":0,"Rejected timepoints":0}),
            json!({"Accepted timepoints":1.5,"Rejected timepoints":1}),
            json!({"Accepted timepoints":1,"Rejected timepoints":-1}),
            json!({"Accepted timepoints":null,"Rejected timepoints":1}),
        ] {
            assert!(fraction(&stats).is_err());
        }
        assert_eq!(
            fraction(&json!({"Accepted timepoints":90,"Rejected timepoints":10})).unwrap(),
            0.1
        );
    }
    #[test]
    fn missing_ngspice_is_an_error_before_any_run() {
        let ng = Ngspice {
            path: PathBuf::from("target/convergence/does-not-exist-ngspice"),
            version: "ngspice-47".into(),
        };
        assert!(
            run(
                &ng,
                "mixer",
                "L6",
                "missing-tool",
                "invalid deck",
                LADDER[6]
            )
            .unwrap_err()
            .contains("missing ngspice")
        );
    }
    #[test]
    fn validation_rejects_nan_short_missing_and_wrong_rails() {
        let mut p = Plot {
            name: "Transient Analysis".into(),
            names: vec![
                "time".into(),
                "vp".into(),
                "vn".into(),
                "raw".into(),
                "mixed".into(),
            ],
            real: vec![
                vec![0., 1e-6, 2e-6, 3e-6],
                vec![15.; 4],
                vec![-15.; 4],
                vec![18.; 4],
                vec![0.; 4],
            ],
            complex: vec![],
        };
        assert!(validate(&p, 3e-6, 1e-6, "mixer").is_ok());
        assert!(validate(&p, 50e-3, 1e-6, "mixer").is_err());
        p.real[4][2] = f64::NAN;
        assert!(validate(&p, 3e-6, 1e-6, "mixer").is_err());
        p.real[4][2] = 0.;
        p.real[1][2] = 14.;
        assert!(validate(&p, 3e-6, 1e-6, "mixer").is_err());
        p.real[1][2] = 15.;
        p.names[4] = "absent".into();
        assert!(validate(&p, 3e-6, 1e-6, "mixer").is_err());
    }
}
