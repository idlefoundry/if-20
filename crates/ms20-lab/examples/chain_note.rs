//! Bounded D56 continuation: exact prepared decks, metered runs, native checks.
use ms20_lab::{audio, block_chain as chain, convergence, measurements, note, power, voice};
use plugin_kit_spice::Ngspice;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::path::Path;

const OFFSET: f64 = 0.25e-6;
fn hash(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
fn read(path: &Path) -> Result<Value, String> {
    serde_json::from_str(
        &std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?,
    )
    .map_err(|e| e.to_string())
}
fn tool() -> Result<Ngspice, String> {
    let ng = Ngspice::find().map_err(|e| e.to_string())?;
    if ng.version != plugin_kit_spice::REFERENCE || std::env::consts::OS != "linux" {
        return Err("chain-note requires Linux workstation and ngspice 47".into());
    }
    Ok(ng)
}
fn knots(deck: &str, node: &str) -> Result<Vec<f64>, String> {
    let marker = format!("v_replay_{node} {node} 0 PWL(\n");
    if deck.matches(&marker).count() != 1 {
        return Err("missing or duplicate replay".into());
    }
    let body = deck
        .split_once(&marker)
        .ok_or("source")?
        .1
        .split_once("+ )\n")
        .ok_or("PWL end")?
        .0;
    let mut times = Vec::new();
    for line in body.lines() {
        let words: Vec<_> = line.split_whitespace().collect();
        if words.len() != 3 || words[0] != "+" {
            return Err("invalid written knot".into());
        }
        let time: f64 = words[1].parse::<f64>().map_err(|e| e.to_string())?;
        let value: f64 = words[2].parse::<f64>().map_err(|e| e.to_string())?;
        if !time.is_finite()
            || !value.is_finite()
            || time < 0.
            || times.last().is_some_and(|last| time <= *last)
        {
            return Err("nonfinite or unordered written replay".into());
        }
        times.push(time);
    }
    if times.len() < 4 {
        return Err("short written replay".into());
    }
    Ok(times)
}
fn separation(deck: &str, controls: &[&str], audios: &[&str]) -> Result<Option<f64>, String> {
    let mut minimum = f64::INFINITY;
    for control in controls {
        let controls = knots(deck, control)?;
        for audio in audios {
            let audio = knots(deck, audio)?;
            let mut index = 0;
            for &control in &controls {
                while index + 1 < audio.len() && audio[index + 1] <= control {
                    index += 1;
                }
                let mut distance = (audio[index] - control).abs();
                if index + 1 < audio.len() {
                    distance = distance.min((audio[index + 1] - control).abs());
                }
                if distance <= 1e-12 {
                    return Err("D54: written control and audio knots within 1 ps".into());
                }
                minimum = minimum.min(distance);
            }
        }
    }
    Ok(minimum.is_finite().then_some(minimum))
}
fn artifact(root: &Path, label: &str) -> Result<(chain::Run, Value), String> {
    tool()?;
    let fixture = read(&root.join(format!("{label}-fixture.json")))?;
    let record = read(&root.join(format!("{label}.json")))?;
    let work = root.join("cache").join(label);
    if record["status"] != "completed" || record["machine"] != power::machine() {
        return Err("incomplete or foreign artifact".into());
    }
    for (file, key) in [
        ("circuit.cir", "executable_deck_sha256"),
        ("plot0.raw", "raw_sha256"),
        ("ngspice.log", "log_sha256"),
    ] {
        let actual = hash(&std::fs::read(work.join(file)).map_err(|e| e.to_string())?);
        if record[key] != actual || (file == "circuit.cir" && fixture[key] != actual) {
            return Err(format!("{label}: changed {file}"));
        }
    }
    let log = std::fs::read_to_string(work.join("ngspice.log")).map_err(|e| e.to_string())?;
    voice::validate_log(&log)?;
    convergence::rejected_step_fraction(&note::statistics(&log))?;
    let mut plots = plugin_kit_spice::parse_raw(
        &std::fs::read(work.join("plot0.raw")).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    if plots.len() != 1 {
        return Err("expected one native plot".into());
    }
    let plot = plots.remove(0);
    let group: chain::Group =
        serde_json::from_value(fixture["group"].clone()).map_err(|e| e.to_string())?;
    let saved = saved_nodes(
        &std::fs::read_to_string(work.join("circuit.cir")).map_err(|e| e.to_string())?,
    )?;
    if fixture["saved_variables"] != json!(saved.len() + 1) {
        return Err("fixture column count differs from the written saves".into());
    }
    let expected: std::collections::BTreeSet<_> = std::iter::once("time".to_string())
        .chain(saved.iter().map(|n| format!("v({n})")))
        .collect();
    let actual: std::collections::BTreeSet<_> =
        plot.names.iter().map(|n| n.to_ascii_lowercase()).collect();
    if expected != actual || actual.len() != plot.names.len() {
        return Err("raw columns differ from the complete written save list".into());
    }
    let saved_refs: Vec<_> = saved.iter().map(String::as_str).collect();
    voice::validate_nodes_with_step(
        &plot,
        number(&fixture, "duration_seconds")?,
        number(&fixture, "maximum_step_seconds")?,
        &saved_refs,
    )?;
    Ok((
        chain::Run {
            group,
            plot,
            record,
            work,
        },
        fixture,
    ))
}
fn number(value: &Value, key: &str) -> Result<f64, String> {
    value[key].as_f64().ok_or_else(|| format!("missing {key}"))
}
fn saved_nodes(deck: &str) -> Result<Vec<String>, String> {
    let mut nodes = std::collections::BTreeSet::new();
    for line in deck.lines().filter_map(|line| line.strip_prefix(".save ")) {
        for word in line.split_whitespace() {
            let node = word
                .strip_prefix("v(")
                .and_then(|s| s.strip_suffix(')'))
                .filter(|s| !s.is_empty())
                .ok_or("expected a written voltage save")?;
            nodes.insert(node.to_ascii_lowercase());
        }
    }
    if nodes.is_empty() {
        return Err("missing written saves".into());
    }
    Ok(nodes.into_iter().collect())
}
fn source(value: &Value) -> Result<chain::Run, String> {
    let root = Path::new(value["root"].as_str().ok_or("source root")?);
    let label = value["label"].as_str().ok_or("source label")?;
    if value["kind"] == "recorded" {
        chain::load_recorded(
            &tool()?,
            &root.join(label).join("run.json"),
            &root.join("cache"),
        )
    } else {
        Ok(artifact(root, label)?.0)
    }
}
fn prepare(out: &Path, label: &str, spec: &Value) -> Result<(), String> {
    tool()?;
    let group: chain::Group =
        serde_json::from_value(spec["group"].clone()).map_err(|e| e.to_string())?;
    let setup: voice::Setup =
        serde_json::from_value(spec["setup"].clone()).map_err(|e| e.to_string())?;
    let solver: convergence::SolverOptions =
        serde_json::from_value(spec["solver"].clone()).map_err(|e| e.to_string())?;
    let duration = number(spec, "duration_seconds")?;
    let control_hz = number(spec, "control_hz")?;
    let audio_hz = number(spec, "audio_hz")?;
    if ![100_000., 200_000.].contains(&control_hz) || ![1e6, 2e6].contains(&audio_hz) {
        return Err("unbriefed replay grid".into());
    }
    let sources = spec["sources"].as_array().ok_or("sources")?;
    let upstream = sources.iter().map(source).collect::<Result<Vec<_>, _>>()?;
    let stage = serde_json::from_value::<Option<chain::InputStage>>(spec["input_stage"].clone())
        .map_err(|e| e.to_string())?;
    let whole = spec["whole_voice"] == true;
    let mut body = if whole {
        voice::deck_for_duration(&setup, duration)?.replacen(
            voice::OPTIONS,
            &solver.statement()?,
            1,
        )
    } else {
        chain::deck_with(
            group,
            &setup,
            duration,
            solver,
            &upstream,
            chain::RunOptions {
                replay_hz: audio_hz,
                control_replay_hz: Some(control_hz),
                input_stage: stage,
                cpu_limit_seconds: 0,
            },
        )?
    };
    let mut controls = Vec::new();
    let mut audios = Vec::new();
    let mut provenance = Vec::new();
    for run in &upstream {
        let deck = std::fs::read(run.work.join("circuit.cir")).map_err(|e| e.to_string())?;
        let raw = std::fs::read(run.work.join("plot0.raw")).map_err(|e| e.to_string())?;
        provenance.push(json!({"source":sources[provenance.len()],"deck_sha256":hash(&deck),"raw_sha256":hash(&raw),"record":run.record}));
        for &node in run.group.outputs() {
            if !body.contains(&format!("v_replay_{node} ")) {
                continue;
            }
            if run.group == chain::Group::Control {
                let old = chain::replay_at(&run.plot, node, duration, control_hz)?;
                let new = chain::replay_at_offset(&run.plot, node, duration, control_hz, OFFSET)?;
                if body.matches(&old).count() != 1 {
                    return Err("control replay replacement mismatch".into());
                }
                body = body.replacen(&old, &new, 1);
                controls.push(node);
            } else {
                audios.push(node);
            }
        }
    }
    let minimum = separation(&body, &controls, &audios)?;
    let work = out.join("cache").join(label);
    if work.exists() || out.join(format!("{label}.json")).exists() {
        return Err("refuse to overwrite prepared or started case".into());
    }
    let step = solver.maximum_step_seconds;
    let deck = format!(
        "{body}.control\nset filetype=binary\nset noaskquit\ntran {step:.12e} {duration:.12e} 0 {step:.12e}\nrusage all\nwrite plot0.raw all\nquit\n.endc\n.end\n"
    );
    let inputs = body.find("v_replay_").map_or("", |start| {
        &body[start..body.rfind(".save ").expect("saved vectors")]
    });
    let identity = json!({"deck_sha256":hash(deck.as_bytes()),"inputs_sha256":hash(inputs.as_bytes()),"native_sources":provenance.iter().map(|p|&p["raw_sha256"]).collect::<Vec<_>>(),"machine":power::machine(),"ngspice":tool()?.version});
    let key = hash(identity.to_string().as_bytes());
    let hashed = out.join("cache").join("by-hash").join(&key);
    let mut reused = None;
    if hashed.exists() {
        for entry in std::fs::read_dir(out).map_err(|e| e.to_string())? {
            let path = entry.map_err(|e| e.to_string())?.path();
            let Some(name) = path
                .file_name()
                .and_then(|s| s.to_str())
                .and_then(|s| s.strip_suffix("-fixture.json"))
            else {
                continue;
            };
            if read(&path)?["cache_key"] == key {
                let (run, _) = artifact(out, name)?;
                reused = Some((name.to_string(), run.record));
                break;
            }
        }
        if reused.is_none() {
            return Err("an incomplete identical cache is never launched again".into());
        }
    } else {
        std::fs::create_dir_all(&hashed).map_err(|e| e.to_string())?;
    }
    link_cache(&key, &work)?;
    if reused.is_none() {
        std::fs::write(work.join("circuit.cir"), &deck).map_err(|e| e.to_string())?;
    }
    // Check the bytes read back from disk, rather than only the in-memory sources.
    let written = std::fs::read_to_string(work.join("circuit.cir")).map_err(|e| e.to_string())?;
    if separation(&written, &controls, &audios)? != minimum {
        return Err("written separation changed".into());
    }
    if written != deck {
        return Err("cached executable deck differs".into());
    }
    let written_saved = saved_nodes(&deck)?;
    let mut fixture = json!({"machine":power::machine(),"ngspice":tool()?.version,"group":group,"setup":setup,"solver":solver,"duration_seconds":duration,"maximum_step_seconds":step,"saved_variables":written_saved.len()+1,"saved_nodes":written_saved,"whole_voice":whole,"control_hz":control_hz,"audio_hz":audio_hz,"control_offset_seconds":OFFSET,"has_audio_and_control":minimum.is_some(),"minimum_written_control_audio_separation_seconds":minimum,"executable_deck_sha256":hash(deck.as_bytes()),"body_sha256":hash(body.as_bytes()),"sources":provenance,"spec":spec,"source_commit":std::env::var("CHAIN_NOTE_COMMIT").ok()});
    fixture["cache_identity"] = identity;
    fixture["cache_key"] = json!(key);
    note::write_json(&out.join(format!("{label}-fixture.json")), &fixture)?;
    if let Some((original, mut record)) = reused {
        record["case"] = json!(label);
        record["reused_from"] = json!(original);
        record["original_cpu_seconds"] = json!(
            number(&record, "child_user_cpu_seconds")?
                + number(&record, "child_system_cpu_seconds")?
        );
        record["child_user_cpu_seconds"] = json!(0.);
        record["child_system_cpu_seconds"] = json!(0.);
        record["wall_seconds"] = json!(0.);
        record["cpu_basis"] =
            json!("Cache hit. CPU and wall time belong to the original run named in reused_from.");
        note::write_json(&out.join(format!("{label}.json")), &record)?;
    }
    Ok(())
}

#[cfg(unix)]
fn link_cache(key: &str, work: &Path) -> Result<(), String> {
    std::os::unix::fs::symlink(Path::new("by-hash").join(key), work).map_err(|e| e.to_string())
}

#[cfg(not(unix))]
fn link_cache(_: &str, _: &Path) -> Result<(), String> {
    Err("chain-note evidence is made on Linux".into())
}

fn validate(root: &Path, label: &str) -> Result<(), String> {
    let (run, fixture) = artifact(root, label)?;
    let setup: voice::Setup =
        serde_json::from_value(fixture["setup"].clone()).map_err(|e| e.to_string())?;
    let ready = if fixture["whole_voice"] == true {
        chain::readiness(chain::Group::Control, &run.plot, setup.key_on_seconds).and_then(
            |control| {
                chain::readiness(chain::Group::Oscillators, &run.plot, setup.key_on_seconds)
                    .map(|oscillators| json!({"control":control,"oscillators":oscillators}))
            },
        )
    } else {
        chain::readiness(run.group, &run.plot, setup.key_on_seconds)
    };
    // D45's all-L1 diagnostic measures the cuts at that common setting even
    // though D41 already rejects L1 as an oscillator reference setting.
    if fixture["spec"]["start_guard_required"] != false {
        ready.as_ref().map_err(Clone::clone)?;
    }
    note::write_json(
        &root.join(format!("{label}-validation.json")),
        &json!({"passes":true,"start_guard_passes":ready.is_ok(),"start_guard":ready,"time_steps":note::time_steps(&run.plot)?}),
    )
}
fn compare(
    group: chain::Group,
    root: &Path,
    first: &str,
    other: &Path,
    second: &str,
) -> Result<(), String> {
    let (a, fa) = artifact(root, first)?;
    let (b, fb) = artifact(other, second)?;
    if fa["setup"] != fb["setup"] || fa["duration_seconds"] != fb["duration_seconds"] {
        return Err("comparison setups or durations differ".into());
    }
    let setup: voice::Setup =
        serde_json::from_value(fa["setup"].clone()).map_err(|e| e.to_string())?;
    let spectral_setup = measurement_setup(&setup)?;
    let mut outputs = json!({});
    let mut passes = true;
    let nodes = match group {
        chain::Group::Filters => vec!["hp_out", "lp_out"],
        chain::Group::Output => vec!["signal_output"],
        _ => vec![""],
    };
    for node in nodes {
        let mut measured = Vec::new();
        for (run, f) in [(&a, &fa), (&b, &fb)] {
            let duration = number(f, "duration_seconds")?;
            let step = number(f, "maximum_step_seconds")?;
            let start = spectral_setup.key_on_seconds + 0.06;
            let end = spectral_setup.key_on_seconds + spectral_setup.key_duration_seconds - 0.005;
            let mut m = if group == chain::Group::Output {
                output_measure(&run.plot, &spectral_setup, duration, step)?
            } else if group == chain::Group::Control {
                chain::measure(group, &run.plot, &setup, duration, step, None)?
            } else if node.is_empty() {
                chain::measure(group, &run.plot, &spectral_setup, duration, step, None)?
            } else {
                let pitch = measurements::ramp_pitch(&run.plot, node, start, end)?;
                let hz = number(&pitch, "frequency_hz")?;
                let samples = audio::from_plot_with_step(&run.plot, node, duration, step)?;
                chain::Measured {
                    values: chain::Measures {
                        periods_seconds: vec![1. / hz],
                        envelopes: json!({}),
                        harmonics_db_volts: Some(convergence::harmonics(&samples, start, hz)?),
                        frequency_hz: Some(hz),
                    },
                    samples,
                }
            };
            // The public comparison requires both oscillator periods only for that group.
            if group == chain::Group::Control {
                m.samples.clear();
            }
            measured.push(m);
        }
        let comparison = chain::compare(&measured[1], &measured[0], group, &spectral_setup)?;
        passes &= comparison.reference_pass;
        outputs[if node.is_empty() { group.id() } else { node }] =
            json!({"first":measured[0].values,"second":measured[1].values,"comparison":comparison});
    }
    note::write_json(
        &root.join(format!("{first}-against-{second}-{}.json", group.id())),
        &json!({"first":first,"second":second,"other_root":other,"group":group,"outputs":outputs,"passes":passes,"first_deck_sha256":fa["executable_deck_sha256"],"second_deck_sha256":fb["executable_deck_sha256"],"machine":power::machine(),"steady_window_seconds":[spectral_setup.key_on_seconds+0.06,spectral_setup.key_on_seconds+spectral_setup.key_duration_seconds-0.005],"harmonic_cycles":20,"residual_window":"The complete stated steady window, with DC removed and primary period aligned.","native_generator_key_off_seconds":setup.key_on_seconds+setup.key_duration_seconds}),
    )
}
fn measurement_setup(setup: &voice::Setup) -> Result<voice::Setup, String> {
    if !setup.key_on_seconds.is_finite()
        || setup.key_on_seconds < 0.
        || !setup.key_duration_seconds.is_finite()
        || setup.key_duration_seconds <= 0.
    {
        return Err("invalid measurement key times".into());
    }
    let mut measured = setup.clone();
    // Retain the D40 fixture's steady window for the longer note comparison.
    // Native generator timing continues to use the actual key release.
    measured.key_duration_seconds = measured.key_duration_seconds.min(0.12);
    Ok(measured)
}
fn output_measure(
    plot: &plugin_kit_spice::Plot,
    setup: &voice::Setup,
    duration: f64,
    step: f64,
) -> Result<chain::Measured, String> {
    // Output has no oscillator. Its saved input supplies the driving period;
    // the 0.1 V ramp guard remains at the oscillator measurement.
    let pitch = measurements::ramp_pitch(
        plot,
        "lp_out",
        setup.key_on_seconds + 0.06,
        setup.key_on_seconds + setup.key_duration_seconds - 0.005,
    )?;
    chain::measure(
        chain::Group::Output,
        plot,
        setup,
        duration,
        step,
        Some(number(&pitch, "frequency_hz")?),
    )
}
fn export(root: &Path) -> Result<(), String> {
    let mut runs = Vec::new();
    let mut fixtures = Vec::new();
    for group in chain::Group::ALL {
        let (run, fixture) = artifact(root, &format!("note-{}", group.id()))?;
        if fixture["group"] != json!(group)
            || fixture["setup"]["trims"] != json!(ms20_circuit::panel::Trims::FACTORY)
        {
            return Err("note group or factory trims changed".into());
        }
        if fixtures.first().is_some_and(|f: &Value| {
            f["setup"] != fixture["setup"] || f["duration_seconds"] != fixture["duration_seconds"]
        }) {
            return Err("note setups differ".into());
        }
        fixtures.push(fixture);
        runs.push(run);
    }
    let duration = number(&fixtures[0], "duration_seconds")?;
    let setup: voice::Setup =
        serde_json::from_value(fixtures[0]["setup"].clone()).map_err(|e| e.to_string())?;
    if setup.key_duration_seconds != 0.5 || (duration - setup.key_on_seconds - 1.5).abs() > 1e-12 {
        return Err("note must include a 0.5 s hold and a full 1 s release".into());
    }
    chain::export(&runs, duration, root)?;
    let oscillator = measurements::ramp_pitch(
        &runs[1].plot,
        "vco1_ramp",
        setup.key_on_seconds + 0.06,
        setup.key_on_seconds + 0.495,
    )?;
    let samples = audio::from_plot_with_step(
        &runs[3].plot,
        "signal_output",
        duration,
        number(&fixtures[3], "maximum_step_seconds")?,
    )?;
    let envelope = measurements::envelope(
        &samples,
        number(&oscillator, "frequency_hz")?,
        setup.key_on_seconds,
        setup.key_on_seconds + 0.5,
    )?;
    let mut metadata = read(&root.join("audio.json"))?;
    metadata["settings"] = json!(setup);
    metadata["ngspice"] = json!(tool()?.version);
    metadata["ngspice_executable"] = json!(tool()?.path);
    metadata["volts_per_sample_unit"] = json!(1.);
    metadata["sample_type"] = json!("32-bit IEEE float");
    metadata["frames"] = json!(samples.len());
    metadata["wav_duration_seconds"] = json!(samples.len() as f64 / f64::from(audio::RATE));
    metadata["export_commit"] = json!(std::env::var("CHAIN_NOTE_COMMIT").ok());
    metadata["groups"] = json!(fixtures);
    metadata["runs"] = json!(runs.iter().map(|r| &r.record).collect::<Vec<_>>());
    metadata["envelope"] = envelope;
    metadata["tail_policy"] = json!("The complete 1 s release is retained; no threshold trim.");
    metadata["voltage_wav_sha256"] = json!(hash(
        &std::fs::read(root.join("voice.wav")).map_err(|e| e.to_string())?
    ));
    metadata["listening_wav_sha256"] = json!(hash(
        &std::fs::read(root.join("voice-listen.wav")).map_err(|e| e.to_string())?
    ));
    note::write_json(&root.join("note.json"), &metadata)
}
fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["settings", out] => {
            let out = Path::new(out);
            for (name, case) in [("plain", convergence::Case::Plain),("single-vco",convergence::Case::SingleVco)] {
                let mut setup = case.setup(); setup.key_duration_seconds = 0.5;
                note::write_json(&out.join(format!("{name}-setup.json")), &json!(setup))?;
            }
            note::write_json(&out.join("measurement-protocol.json"), &json!({"period_and_spectral_window_after_key_on_seconds":[0.06,0.115],"harmonic_cycles":20,"residual_window":"The complete stated steady window, with DC removed and primary period aligned.","generator_timing":"Native generator nodes at the actual key-on and key-off events of the full note.","generator_nodes":convergence::ENVELOPE_NODES,"period_target_ppm":58.,"generator_time_target_percent":0.1,"harmonic_target_db":0.1,"main_output_residual_target_db":chain::VCO_RESIDUAL_TARGET_DB,"whole_comparison_acceptance":"Both native VCO periods, native generator times, and the main output's ten harmonics and aligned residual. Mixer spectra and voltage projections are diagnostics."}))?;
            note::write_json(&out.join("solvers.json"), &json!(chain::RUNGS))
        }
        ["prepare", out, label, spec] => prepare(Path::new(out),label,&read(Path::new(spec))?),
        ["validate", root, label] => validate(Path::new(root),label),
        ["export", root] => export(Path::new(root)),
        ["pitch-cut", root, model, actual] => {
            let root = Path::new(root);
            let (model, fm) = artifact(root, model)?;
            let (actual, fa) = artifact(root, actual)?;
            if fm["setup"] != fa["setup"] || fm["duration_seconds"] != fa["duration_seconds"] {
                return Err("pitch-cut setups or durations differ".into());
            }
            let setup: voice::Setup = serde_json::from_value(fm["setup"].clone()).map_err(|e| e.to_string())?;
            let measured = measurement_setup(&setup)?;
            let mut result = chain::continuation::pitch_cut_comparison(&model.plot,&actual.plot,measured.key_on_seconds+0.06,measured.key_on_seconds+measured.key_duration_seconds-0.005)?;
            result["model_deck_sha256"] = fm["executable_deck_sha256"].clone();
            result["whole_deck_sha256"] = fa["executable_deck_sha256"].clone();
            note::write_json(&root.join("whole-L1-pitch-cuts.json"), &result)
        }
        ["envelope-cut", root, model, actual] => {
            let root = Path::new(root);
            let (a, fa) = artifact(root, model)?;
            let (b, fb) = artifact(root, actual)?;
            if fa["setup"] != fb["setup"] { return Err("envelope-cut setups differ".into()); }
            let setup: voice::Setup = serde_json::from_value(fa["setup"].clone()).map_err(|e| e.to_string())?;
            let result = chain::continuation::envelope_cut_comparison(&a.plot, &b.plot, "eg2_vca", &setup)?;
            note::write_json(&root.join("local-vca-control-comparison.json"), &result)
        }
        ["compare", group, root, first, other, second] => {
            let group = chain::Group::ALL.into_iter().find(|g|g.id()==*group).ok_or("unknown group")?;
            compare(group,Path::new(root),first,Path::new(other),second)
        }
        _ => Err("usage: chain_note settings OUT | prepare OUT LABEL SPEC | validate ROOT LABEL | compare GROUP ROOT FIRST OTHER_ROOT SECOND | pitch-cut ROOT MODEL WHOLE | envelope-cut ROOT MODEL ACTUAL | export ROOT".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use plugin_kit_spice::Plot;
    #[test]
    fn whole_voice_column_metadata_includes_panel_normals_from_every_save_statement() {
        let Some(_) = plugin_kit_spice::for_test("whole-voice prepared columns") else {
            return;
        };
        let root = tempfile::tempdir().expect("prepared whole voice");
        let spec = json!({"group":chain::Group::Output,"setup":convergence::Case::SingleVco.setup(),"solver":convergence::LADDER[1],"duration_seconds":0.3,"control_hz":100000.,"audio_hz":1000000.,"sources":[],"whole_voice":true});
        prepare(root.path(), "whole", &spec).expect("prepare without a transient run");
        let fixture = read(&root.path().join("whole-fixture.json")).expect("fixture");
        let nodes = saved_nodes(
            &std::fs::read_to_string(root.path().join("cache/whole/circuit.cir")).expect("deck"),
        )
        .expect("all save statements");
        assert_eq!(fixture["saved_variables"], 42);
        assert_eq!(nodes.len() + 1, 42);
        for node in voice::SAVED {
            assert!(nodes.iter().any(|n| n == node));
        }
        for node in [
            "ext_signal",
            "external_pitch",
            "hp_eg",
            "initial",
            "lp_eg",
            "mvca_input",
            "mvca_output",
            "total_modulation",
        ] {
            assert!(nodes.iter().any(|n| n == node));
        }
        assert_eq!(
            saved_nodes(".save v(a)\n.save v(b) v(a)\n").expect("union"),
            vec!["a", "b"]
        );
        for bad in ["", ".save v()\n", ".save i(a)\n"] {
            assert!(saved_nodes(bad).is_err());
        }
    }
    #[test]
    fn the_full_note_keeps_the_d40_steady_window_and_actual_generator_key_off_separate() {
        let mut actual = convergence::Case::SingleVco.setup();
        actual.key_duration_seconds = 0.5;
        let measured = measurement_setup(&actual).expect("D40 steady window");
        assert_eq!(measured.key_duration_seconds, 0.12);
        assert_eq!(actual.key_duration_seconds, 0.5);
        assert_eq!(measured.key_on_seconds, actual.key_on_seconds);
        for bad in [f64::NAN, f64::INFINITY, -1.] {
            let mut invalid = actual.clone();
            invalid.key_on_seconds = bad;
            assert!(measurement_setup(&invalid).is_err());
            let mut invalid = actual.clone();
            invalid.key_duration_seconds = bad;
            assert!(measurement_setup(&invalid).is_err());
        }
        actual.key_duration_seconds = 0.;
        assert!(measurement_setup(&actual).is_err());
    }
    #[test]
    fn output_harmonics_use_the_drive_period_without_weakening_the_oscillator_amplitude_guard() {
        let setup = convergence::Case::SingleVco.setup();
        let time: Vec<_> = (0..=60_000).map(|k| k as f64 * 5e-6).collect();
        let signal: Vec<_> = time
            .iter()
            .map(|t| (std::f64::consts::TAU * 500. * t).sin())
            .collect();
        let mut plot = Plot {
            name: "small output".into(),
            names: vec!["time".into(), "v(lp_out)".into(), "v(signal_output)".into()],
            real: vec![
                time,
                signal.iter().map(|v| v * 0.14).collect(),
                signal.iter().map(|v| v * 0.033).collect(),
            ],
            complex: vec![],
        };
        assert!(measurements::ramp_pitch(&plot, "signal_output", 0.13, 0.18).is_err());
        let measured = output_measure(&plot, &setup, 0.3, 5e-6).expect("attenuated output");
        assert!(measured.values.periods_seconds.is_empty());
        assert!((measured.values.frequency_hz.expect("drive frequency") - 500.).abs() < 1e-8);
        assert!(
            measured
                .values
                .harmonics_db_volts
                .expect("harmonics")
                .iter()
                .all(|v| v.is_finite())
        );
        for mutation in 0..4 {
            let clean = plot.clone();
            match mutation {
                0 => plot.real[2][100] = f64::NAN,
                1 => {
                    plot.real[2].pop();
                }
                2 => plot.names[1] = "missing drive".into(),
                _ => plot.names[2] = "missing output".into(),
            }
            assert!(output_measure(&plot, &setup, 0.3, 5e-6).is_err());
            plot = clean;
        }
    }
    #[test]
    fn the_default_and_single_vco_notes_have_identical_control_decks_for_cache_reuse() {
        let plain = convergence::Case::Plain.setup();
        let single = convergence::Case::SingleVco.setup();
        assert_ne!(json!(plain), json!(single));
        let deck = |setup| {
            chain::deck_with(
                chain::Group::Control,
                setup,
                0.3,
                convergence::LADDER[1],
                &[],
                chain::RunOptions {
                    cpu_limit_seconds: 0,
                    ..Default::default()
                },
            )
            .expect("control deck")
        };
        assert_eq!(deck(&plain), deck(&single));
    }
    #[test]
    fn every_written_output_and_local_cut_replay_keeps_control_knots_away_from_audio() {
        let nodes = ["lp_out", "mixed", "to_vcf", "eg2_vcf", "eg2_vca"];
        let p = Plot {
            name: "linear".into(),
            names: std::iter::once("time".to_string())
                .chain(nodes.iter().map(|n| format!("v({n})")))
                .collect(),
            real: vec![vec![0., 0.1, 0.2, 0.3]; 6],
            complex: vec![],
        };
        for control_hz in [100_000., 200_000.] {
            for audio_hz in [1e6, 2e6] {
                let mut deck = String::new();
                for (node, hz, offset) in [
                    ("lp_out", audio_hz, 0.),
                    ("mixed", audio_hz, 0.),
                    ("to_vcf", control_hz, OFFSET),
                    ("eg2_vcf", control_hz, OFFSET),
                    ("eg2_vca", control_hz, OFFSET),
                ] {
                    deck.push_str(
                        &chain::replay_at_offset(&p, node, 0.3, hz, offset).expect("replay"),
                    );
                }
                let file = tempfile::NamedTempFile::new().expect("written deck");
                std::fs::write(file.path(), deck).expect("write");
                let deck = std::fs::read_to_string(file.path()).expect("read");
                assert!(
                    separation(&deck, &nodes[2..], &nodes[..2])
                        .expect("separation")
                        .expect("mixed grids")
                        > 0.249999e-6
                );
                for bad in ["0.00000000000000000e0", "NaN"] {
                    let broken = deck.replacen(&format!("+ {OFFSET:.17e}"), &format!("+ {bad}"), 1);
                    assert!(separation(&broken, &nodes[2..], &nodes[..2]).is_err());
                }
                assert!(separation(&deck.replace("+ )\n", ""), &nodes[2..], &nodes[..2]).is_err());
            }
        }
    }
}
