//! CPU-bounded note rendering with the solver settings recorded in each run.
use crate::{audio, convergence::SolverOptions, measurements, voice};
use plugin_kit_spice::{Ngspice, Plot};
use serde_json::{Value, json};
use std::{path::Path, process::Command, time::Instant};

fn command(program: &str, args: &[&str]) -> Result<String, String> {
    let out = Command::new(program)
        .args(args)
        .output()
        .map_err(|e| format!("{program}: {e}"))?;
    if !out.status.success() {
        return Err(format!("{program}: {}", out.status));
    }
    Ok(String::from_utf8(out.stdout)
        .map_err(|e| e.to_string())?
        .trim()
        .into())
}
pub fn write_json(path: &Path, value: &Value) -> Result<(), String> {
    std::fs::write(
        path,
        serde_json::to_string_pretty(value).map_err(|e| e.to_string())? + "\n",
    )
    .map_err(|e| e.to_string())
}

pub fn statistics(log: &str) -> Value {
    let mut values = serde_json::Map::new();
    for line in log.lines() {
        if let Some((key, value)) = line.split_once('=')
            && let Ok(number) = value.trim().parse::<f64>()
            && number.is_finite()
        {
            values.insert(key.trim().into(), json!(number));
        }
    }
    values.into()
}
pub fn time_steps(plot: &Plot) -> Result<Value, String> {
    let time = plot.get("time").ok_or("missing time")?;
    if time.len() < 2
        || time.iter().any(|v| !v.is_finite())
        || time.windows(2).any(|w| w[1] <= w[0])
    {
        return Err("invalid time steps".into());
    }
    let mut steps: Vec<_> = time.windows(2).map(|w| (w[1] - w[0], w[0])).collect();
    steps.sort_by(|a, b| a.0.total_cmp(&b.0));
    let smallest: Vec<_> = steps
        .iter()
        .take(10)
        .map(|s| json!({"step_seconds": s.0, "at_seconds": s.1}))
        .collect();
    Ok(
        json!({"saved_points": time.len(), "saved_steps": steps.len(), "reached_seconds": time.last(), "smallest_steps": smallest, "median_seconds": steps[steps.len()/2].0, "maximum_seconds": steps.last().ok_or("missing steps")?.0}),
    )
}

pub fn measure(
    ng: &Ngspice,
    setup: &voice::Setup,
    duration: f64,
    cpu_limit: u64,
    out: &Path,
) -> Result<(Plot, Value), String> {
    measure_with_options(ng, setup, duration, cpu_limit, out, None)
}

pub fn measure_with_options(
    ng: &Ngspice,
    setup: &voice::Setup,
    duration: f64,
    cpu_limit: u64,
    out: &Path,
    options: Option<SolverOptions>,
) -> Result<(Plot, Value), String> {
    let statement = options
        .map(SolverOptions::statement)
        .transpose()?
        .unwrap_or_else(|| voice::OPTIONS.into());
    let maximum_step = options.map_or(2e-6, |o| o.maximum_step_seconds);
    let uptime_before = command("uptime", &[])?;
    let load = std::fs::read_to_string("/proc/loadavg").map_err(|e| e.to_string())?;
    let load: f64 = load
        .split_whitespace()
        .next()
        .ok_or("missing load")?
        .parse::<f64>()
        .map_err(|e| e.to_string())?;
    if !load.is_finite() || load > 24.0 {
        return Err(format!("wait for load below 24: {uptime_before}"));
    }
    std::fs::create_dir(out).map_err(|e| format!("fresh run directory: {e}"))?;
    let out = out.canonicalize().map_err(|e| e.to_string())?;
    let mut info = json!({
        "created_utc": command("date", &["-u", "+%Y-%m-%dT%H:%M:%SZ"])?,
        "commit": command("git", &["rev-parse", "HEAD"])?,
        "ngspice": ng.version, "ngspice_path": ng.path,
        "machine": {"hostname": command("hostname", &[])?, "kernel": command("uname", &["-a"])?, "cpu": std::fs::read_to_string("/proc/cpuinfo").map_err(|e| e.to_string())?.lines().find_map(|s| s.strip_prefix("model name").and_then(|s| s.split_once(':')).map(|(_,s)|s.trim().to_owned())).ok_or("missing CPU model")?},
        "settings_source": "Panel from Controls::default at archive 2c66ae6; current Trims::FACTORY from service manual section 7 (D37); key timing measured here",
        "setup": setup, "cables": [], "sections": voice::sections(&[])?.iter().map(|s|s.id()).collect::<Vec<_>>(),
        "section_selection": "D29: the twelve voice sections plus the permanently connected modulation VCA; cable reachability adds sections for later documented patches",
        "omitted_sections": ["noise", "sh", "wheel", "esp", "power"],
        "noise": null,
        "eg1_load": "modulation VCA control input on EG1's J15 distribution branch; J15 has no normal contact",
        "output": "signal_output, the volume wiper; loaded by R42 and R47, 4.7k into virtual grounds; no external load",
        "duration_seconds": duration, "cpu_limit_seconds": cpu_limit,
        "options": statement, "solver": options, "temperature_celsius": 25, "maximum_step_seconds": maximum_step,
        "initial_state": "D28: previous note held from 0 to 20 ms of transient; release completes at 20.010 ms; settling measured after release; no .ic or UIC",
        "startup_kicks": {"amplitude_amperes": 1e-6, "vco_start_seconds": setup.vco_kick_seconds, "rise_seconds": 10e-6, "plateau_seconds": 10e-6, "fall_seconds": 10e-6, "nodes": ["vco1_ramp", "vco2_ramp"], "mg_kick": false},
        "ideal_rails_volts": {"vp": 15, "vn": -15, "raw": 18},
        "sample_rate_hz": audio::RATE, "volts_per_sample_unit": 1,
        "uptime_before": uptime_before, "status": "running"
    });
    write_json(&out.join("settings.json"), &info)?;
    eprintln!(
        "Running {duration} s of the typed voice, bounded to {cpu_limit} CPU s, in {}",
        out.display()
    );
    let start = Instant::now();
    let deck = voice::deck_for_duration(setup, duration)?.replacen(voice::OPTIONS, &statement, 1);
    let result = voice::run_deck(ng, &deck, duration, maximum_step, &out, cpu_limit);
    info["wall_seconds"] = json!(start.elapsed().as_secs_f64());
    info["uptime_after"] = json!(command("uptime", &[])?);
    let log = std::fs::read_to_string(out.join("ngspice.log")).map_err(|e| e.to_string())?;
    info["operating_point"] = match voice::validate_log(&log) {
        Ok(path) => {
            json!({"path": path, "policy": "D31: exact ordered homotopy completing normally"})
        }
        Err(error) => json!({"error": error}),
    };
    let stats = statistics(&log);
    info["ngspice_statistics"] = stats.clone();
    info["analysis_cpu_seconds"] = stats["Total analysis time (seconds)"].clone();
    info["accepted_timepoints"] = stats["Accepted timepoints"].clone();
    let plot = match result {
        Ok(plot) => plot,
        Err(error) => {
            info["status"] = json!("failed");
            info["error"] = json!(error);
            // An aborted analysis may still write a partial rawfile. Report its
            // actual coverage and smallest steps; never accept it as audio.
            if let Ok(bytes) = std::fs::read(out.join("plot0.raw"))
                && let Ok(plots) = plugin_kit_spice::parse_raw(&bytes)
                && let Some(plot) = plots.first()
            {
                info["partial_time_steps"] =
                    time_steps(plot).unwrap_or_else(|e| json!({"error":e}));
                info["previous_note"] = previous_note(plot);
            }
            write_json(&out.join("settings.json"), &info)?;
            return Err(error);
        }
    };
    let checked = (|| -> Result<(f64, f64), String> {
        let cpu = info["analysis_cpu_seconds"]
            .as_f64()
            .ok_or("ngspice did not report analysis CPU time")?;
        let accepted = info["accepted_timepoints"]
            .as_f64()
            .ok_or("ngspice did not report accepted timepoints")?;
        if cpu <= 0. || accepted < 2. {
            return Err("invalid CPU time or accepted count".into());
        }
        Ok((cpu, accepted))
    })();
    let (cpu, accepted) = match checked {
        Ok(values) => values,
        Err(error) => {
            info["status"] = json!("failed validation");
            info["error"] = json!(error);
            write_json(&out.join("settings.json"), &info)?;
            return Err(error);
        }
    };
    info["cpu_seconds_per_audio_second"] = json!(cpu / duration);
    info["time_steps"] = time_steps(&plot)?;
    info["previous_note"] = previous_note(&plot);
    info["status"] = json!("complete");
    write_json(&out.join("settings.json"), &info)?;
    eprintln!("{duration} s finished: {cpu:.3} CPU s, {accepted} accepted timepoints");
    Ok((plot, info))
}

fn previous_note(plot: &Plot) -> Value {
    let voltage = measurements::voltage_at(plot, "keyboard_key_storage", voice::PREVIOUS_NOTE_HOLD);
    match voltage {
        Ok(v) => {
            json!({"hold_capacitor_node":"keyboard_key_storage", "measured_at_seconds":voice::PREVIOUS_NOTE_HOLD, "hold_capacitor_volts":v})
        }
        Err(error) => {
            json!({"hold_capacitor_node":"keyboard_key_storage", "measured_at_seconds":voice::PREVIOUS_NOTE_HOLD, "error":error})
        }
    }
}

pub fn prefix(out: &Path) -> Result<(), String> {
    let ng = Ngspice::find().map_err(|e| e.to_string())?;
    std::fs::create_dir(out).map_err(|e| format!("fresh output directory: {e}"))?;
    let setup = voice::Setup {
        key_on_seconds: 10.0,
        ..Default::default()
    };
    measure(
        &ng,
        &setup,
        voice::GATE_DURATION,
        120,
        &out.join("25ms-gate"),
    )?;
    measure(
        &ng,
        &setup,
        voice::PREVIOUS_NOTE_RELEASED + 0.05,
        120,
        &out.join("startup"),
    )?;
    Ok(())
}

pub fn execute(out: &Path) -> Result<(), String> {
    execute_with_options(out, None)
}

pub fn selected_options(preview: bool) -> Result<SolverOptions, String> {
    let (kind, options) = if preview {
        ("preview", crate::convergence::PREVIEW_OPTIONS)
    } else {
        ("reference", crate::convergence::REFERENCE_OPTIONS)
    };
    let options = options
        .ok_or_else(|| format!("no {kind} solver is proved by the calibrated convergence study"))?;
    options.statement()?;
    Ok(options)
}

pub fn execute_preview(out: &Path) -> Result<(), String> {
    execute_with_options(out, Some(selected_options(true)?))
}

pub fn execute_with_options(out: &Path, options: Option<SolverOptions>) -> Result<(), String> {
    let options = Some(match options {
        Some(options) => options,
        None => selected_options(false)?,
    });
    let ng = Ngspice::find().map_err(|e| e.to_string())?;
    std::fs::create_dir(out).map_err(|e| format!("fresh output directory: {e}"))?;
    let out = out.canonicalize().map_err(|e| e.to_string())?;
    // Retain potentially large native rawfiles for diagnosis and regeneration,
    // but commit only the decks, logs, settings and exported audio.
    std::fs::write(out.join(".gitignore"), "*.raw\nngspice-bounded.sh\n")
        .map_err(|e| e.to_string())?;
    let mut summary = json!({"status":"running", "runs":[], "settings_source":"Panel from Controls::default at archive 2c66ae6; current Trims::FACTORY (D37)", "auxiliary_sections_pending":false, "solver":options});
    write_json(&out.join("note.json"), &summary)?;
    let result = (|| -> Result<(), String> {
        let mut setup = voice::Setup {
            key_on_seconds: 10.0,
            ..Default::default()
        };
        let (_, first) = measure_with_options(
            &ng,
            &setup,
            voice::GATE_DURATION,
            120,
            &out.join("25ms-gate"),
            options,
        )?;
        summary["runs"]
            .as_array_mut()
            .ok_or("run array")?
            .push(first);
        write_json(&out.join("note.json"), &summary)?;
        let startup_end = voice::PREVIOUS_NOTE_RELEASED + 0.05;
        let (mut plot, second) =
            measure_with_options(&ng, &setup, startup_end, 120, &out.join("startup"), options)?;
        summary["runs"]
            .as_array_mut()
            .ok_or("run array")?
            .push(second.clone());
        let observations:Vec<_>=["keyboard_cv","vco1_ramp","vco2_ramp"].into_iter().map(|name|{
            let y=plot.vec(name);
            json!({"node":name,"first_volts":y[0],"last_volts":y[y.len()-1],"minimum_volts":y.iter().copied().fold(f64::INFINITY,f64::min),"maximum_volts":y.iter().copied().fold(f64::NEG_INFINITY,f64::max)})
        }).collect();
        summary["startup_observations"] = json!(observations);
        let mut measured_until = startup_end;
        for (i, node) in ["vco1_ramp", "vco2_ramp"].into_iter().enumerate() {
            let time = plot.vec("time");
            let a = time.partition_point(|t| *t < startup_end - 0.01);
            let y = &plot.vec(node)[a..];
            let swing = y.iter().copied().fold(f64::NEG_INFINITY, f64::max)
                - y.iter().copied().fold(f64::INFINITY, f64::min);
            // A full last 10 ms within 1 uV identifies equilibrium, rather
            // than merely failing the ten-cycle frequency requirement.
            if swing < 1e-6 {
                setup.vco_kick_seconds[i] = Some(startup_end + 20e-6);
            }
        }
        if setup.vco_kick_seconds.iter().any(Option::is_some) {
            let kicked_end = voice::PREVIOUS_NOTE_RELEASED + 0.1;
            let (kicked, info) = measure_with_options(
                &ng,
                &setup,
                kicked_end,
                120,
                &out.join("startup-kicked"),
                options,
            )?;
            plot = kicked;
            measured_until = kicked_end;
            summary["runs"]
                .as_array_mut()
                .ok_or("run array")?
                .push(info);
        }
        summary["startup"] = measurements::readiness(&plot, measured_until)?;
        setup.key_on_seconds = measured_until + 4e-6;
        let duration = setup.key_on_seconds + setup.key_duration_seconds + 1.;
        let cost = second["cpu_seconds_per_audio_second"]
            .as_f64()
            .ok_or("missing measured cost")?;
        let cpu_limit = (4. * cost * duration + 30.).ceil().max(120.) as u64;
        summary["setup"] = json!(setup);
        summary["full_note_cpu_limit_seconds"] = json!(cpu_limit);
        write_json(&out.join("note.json"), &summary)?;
        let (plot, full) =
            measure_with_options(&ng, &setup, duration, cpu_limit, &out.join("full"), options)?;
        summary["runs"]
            .as_array_mut()
            .ok_or("run array")?
            .push(full);
        summary["full_run_startup"] = measurements::readiness(&plot, setup.key_on_seconds)?;
        let ready = summary["full_run_startup"]["all_conditions_met_at_seconds"]
            .as_f64()
            .ok_or("missing full-run readiness")?;
        if ready >= setup.key_on_seconds {
            return Err("key pressed before both startup conditions were met".into());
        }
        export_audio(
            &plot,
            &setup,
            duration,
            &out,
            &mut summary,
            options.map_or(2e-6, |o| o.maximum_step_seconds),
        )?;
        Ok(())
    })();
    summary["status"] = json!(if result.is_ok() { "complete" } else { "failed" });
    if let Err(error) = &result {
        summary["error"] = json!(error);
    }
    write_json(&out.join("note.json"), &summary)?;
    write_timing(&out.join("timing.md"), &summary)?;
    result
}

fn export_audio(
    plot: &Plot,
    setup: &voice::Setup,
    duration: f64,
    out: &Path,
    summary: &mut Value,
    maximum_step: f64,
) -> Result<(), String> {
    let samples = audio::from_plot_with_step(plot, "signal_output", duration, maximum_step)?;
    let start = setup.key_on_seconds + 0.2;
    let end = setup.key_on_seconds + 0.45;
    let (cross_hz, spread, cross_periods) = audio::pitch(&samples, start, end)?;
    summary["mean_crossing_diagnostic"] = json!({"frequency_hz":cross_hz,"maximum_relative_period_spread":spread,"periods":cross_periods,"accepted_as_pitch":false});
    let (hz, correlation, periods) = audio::periodic_pitch(&samples, start, end)?;
    summary["output_pitch"] = json!({"frequency_hz":hz,"normalised_correlation":correlation,"periods":periods,"window_seconds":[start,end],"method":"shortest strong normalised autocorrelation peak, with parabolic interpolation; two VCO pitches are also measured separately"});
    for node in ["vco1_ramp", "vco2_ramp"] {
        summary[node] = measurements::ramp_pitch(plot, node, start, end)?;
    }
    let frequency = summary["vco1_ramp"]["frequency_hz"]
        .as_f64()
        .ok_or("missing VCO pitch")?;
    let envelope = measurements::envelope(
        &samples,
        frequency,
        setup.key_on_seconds,
        setup.key_on_seconds + setup.key_duration_seconds,
    )?;
    let end = envelope["export_end_seconds"]
        .as_f64()
        .unwrap_or(duration)
        .min(duration);
    let frames = (end * f64::from(audio::RATE)).ceil() as usize;
    let samples = &samples[..frames.min(samples.len())];
    let (mut listening, dc) = audio::remove_dc(samples)?;
    let fade = (0.005 * f64::from(audio::RATE)) as usize;
    let count = listening.len();
    for (i, sample) in listening.iter_mut().enumerate() {
        let gain = (i as f64 / fade as f64)
            .min((count - 1 - i) as f64 / fade as f64)
            .min(1.);
        *sample *= gain as f32;
    }
    audio::write_wav(&out.join("voice.wav"), samples)?;
    audio::write_wav(&out.join("voice-listen.wav"), &listening)?;
    summary["envelope"] = envelope;
    summary["exported_frames"] = json!(samples.len());
    summary["exported_duration_seconds"] = json!(samples.len() as f64 / f64::from(audio::RATE));
    summary["dc_removed_volts"] = json!(dc);
    summary["listening_fade_seconds"] = json!(0.005);
    summary["audio_format"] = json!({"sample_rate_hz":audio::RATE,"sample_type":"32-bit IEEE float","channels":1,"volts_per_sample_unit":1,"normalisation":false});
    summary["factory_trim_source"] = json!(
        "Trims::FACTORY: the service manual's 8-foot pitch, successive keyboard halving and 500 Hz filter adjustments. Other scales are reported checks under D37."
    );
    summary["machine"] = summary["runs"][0]["machine"].clone();
    summary["ngspice"] = summary["runs"][0]["ngspice"].clone();
    Ok(())
}

/// Reanalyse a retained native run without starting another simulation.
pub fn analyse(out: &Path) -> Result<(), String> {
    let path = out.join("note.json");
    let mut summary: Value =
        serde_json::from_str(&std::fs::read_to_string(&path).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
    let setup: voice::Setup =
        serde_json::from_value(summary["setup"].clone()).map_err(|e| e.to_string())?;
    let duration = summary["runs"]
        .as_array()
        .and_then(|r| r.last())
        .and_then(|r| r["duration_seconds"].as_f64())
        .ok_or("missing full run duration")?;
    let plots = plugin_kit_spice::parse_raw(
        &std::fs::read(out.join("full/plot0.raw")).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    if plots.len() != 1 {
        return Err("missing full transient".into());
    }
    let maximum_step = summary["runs"]
        .as_array()
        .and_then(|r| r.last())
        .and_then(|r| r["maximum_step_seconds"].as_f64())
        .ok_or("missing full-run maximum step")?;
    voice::validate_with_step(&plots[0], duration, maximum_step)?;
    export_audio(&plots[0], &setup, duration, out, &mut summary, maximum_step)?;
    summary["analysis_commit"] = json!(command("git", &["rev-parse", "HEAD"])?);
    summary["analysis_created_utc"] = json!(command("date", &["-u", "+%Y-%m-%dT%H:%M:%SZ"])?);
    write_json(&path, &summary)?;
    write_timing(&out.join("timing.md"), &summary)
}

fn write_timing(path: &Path, summary: &Value) -> Result<(), String> {
    use std::fmt::Write;
    let mut text = String::from(
        "# Typed voice timing\n\nThese measurements use the solver setting recorded below, at 25 degrees Celsius.\nThe operating point has no .ic or UIC. Each run uses plugin-kit-spice's four slots and shared timing lock.\n\n",
    );
    if let Some(runs) = summary["runs"].as_array() {
        if let Some(run) = runs.first() {
            writeln!(
                text,
                "Solver statement: `{}`; maximum step {} s.\n",
                run["options"].as_str().unwrap_or("missing"),
                run["maximum_step_seconds"]
            )
            .expect("write a string");
            writeln!(
                text,
                "The machine is {}, {}. The simulator is {}.\n",
                run["machine"]["hostname"].as_str().unwrap_or("unknown"),
                run["machine"]["cpu"].as_str().unwrap_or("unknown"),
                run["ngspice"].as_str().unwrap_or("unknown")
            )
            .expect("write a string");
        }
        text.push_str("| Simulated seconds | Analysis CPU seconds | CPU seconds per simulated second | Accepted points | Saved steps | CPU limit seconds |\n|---|---|---|---|---|---|\n");
        for run in runs {
            writeln!(
                text,
                "| {} | {} | {} | {} | {} | {} |",
                run["duration_seconds"],
                run["analysis_cpu_seconds"],
                run["cpu_seconds_per_audio_second"],
                run["accepted_timepoints"],
                run["time_steps"]["saved_steps"],
                run["cpu_limit_seconds"]
            )
            .expect("write a string");
        }
        for run in runs {
            writeln!(text,"\nFor the {} s run, uptime before was `{}`; uptime after was `{}`.\nThe smallest saved step was {} s at {} s. The wall time, including slot waits\nand parsing, was {} s.\n",run["duration_seconds"],run["uptime_before"].as_str().unwrap_or("missing"),run["uptime_after"].as_str().unwrap_or("missing"),run["time_steps"]["smallest_steps"][0]["step_seconds"],run["time_steps"]["smallest_steps"][0]["at_seconds"],run["wall_seconds"]).expect("write a string");
        }
    }
    if !summary["full_run_startup"].is_null() {
        let startup = &summary["full_run_startup"];
        writeln!(text,"\nD28 holds the previous note from 0 to 20 ms of transient, releasing it from\n20.000 to 20.010 ms. Settling is measured after release. VCO1 and VCO2\nmeet their ten-cycle 0.1 percent period limits at {} s and {} s. EG1 and EG2\ncomplete their 10 ms settling confirmations at {} s and {} s. The key is\npressed at {} s and held for 0.5 s. C6 at 20 ms is {} V.\n",startup["oscillators"]["vco1_ramp"]["condition_met_at_seconds"],startup["oscillators"]["vco2_ramp"]["condition_met_at_seconds"],startup["envelopes"]["eg1"]["condition_met_at_seconds"],startup["envelopes"]["eg2"]["condition_met_at_seconds"],summary["setup"]["key_on_seconds"],summary["runs"].as_array().and_then(|r| r.last()).map(|r| &r["previous_note"]["hold_capacitor_volts"]).unwrap_or(&Value::Null)).expect("write a string");
    }
    if !summary["output_pitch"].is_null() {
        writeln!(text,"\nOutput pitch is {} Hz by normalised autocorrelation. VCO1 and VCO2\nare {} Hz and {} Hz. Output attack from 10 to 90 percent is {} s,\ndecay toward sustain is {} s, and release from 90 to 10 percent is {} s.\nThe 60 dB release cutoff is {} s after key-off, using one-period centred\nRMS with {} s resolution. The WAV lasts {} s. This is shorter than the\nsimulated duration because the full tail verifies that the cutoff stays\nbelow its threshold. The processing rate uses simulated duration.\n",summary["output_pitch"]["frequency_hz"],summary["vco1_ramp"]["frequency_hz"],summary["vco2_ramp"]["frequency_hz"],summary["envelope"]["attack_10_to_90_seconds"],summary["envelope"]["decay_to_within_10_percent_of_sustain_seconds"],summary["envelope"]["release_90_to_10_seconds"],summary["envelope"]["release_60_db_after_key_off_seconds"],summary["envelope"]["resolution_seconds"],summary["exported_duration_seconds"]).expect("write a string");
    }
    writeln!(
        text,
        "\nThe command ended with status {}. {}\n",
        summary["status"].as_str().unwrap_or("unknown"),
        summary["error"]
            .as_str()
            .unwrap_or("The full note and audio measurements completed.")
    )
    .expect("write a string");
    text.push_str("\nThe output directory retains each exact executable deck, ngspice log and settings.\nThe rawfiles remain locally for diagnosis. D29 includes the twelve voice sections\nand KLM-128's modulation VCA, whose R22 loads EG1's J15 distribution branch.\nJ15 has no normal contact. Noise, sample-and-hold and wheel are unconnected\nand are excluded. The headphones' R42 and R47 loads are present.\n");
    std::fs::write(path, text).map_err(|e| e.to_string())
}
