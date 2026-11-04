//! D53's bounded decimal-grid study; deck preparation and read-only measurements.
use ms20_lab::{audio, block_chain as chain, convergence, measurements, note, power, voice};
use plugin_kit_spice::{Ngspice, Plot};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::path::Path;

const BASE_HASH: &str = "41b6272552460ab292adb3203ff5ecc4c158bdbfd4520faee7f4c100eac33a2e";
const SHORT: f64 = 0.3;
const WINDOW: f64 = 0.24;

fn hash(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
fn read(path: &Path) -> Result<Value, String> {
    serde_json::from_str(&std::fs::read_to_string(path).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())
}
fn tool() -> Result<Ngspice, String> {
    let ng = Ngspice::find().map_err(|e| e.to_string())?;
    if ng.version != plugin_kit_spice::REFERENCE || power::machine() != "omarchy" {
        return Err("D53 requires omarchy and ngspice 47".into());
    }
    Ok(ng)
}
fn source(study: &Path, label: &str, out: &Path) -> Result<chain::Run, String> {
    let run = chain::load_recorded(
        &tool()?,
        &study.join(label).join("run.json"),
        &study.join("cache"),
    )?;
    let retained = out.join("sources").join(label);
    std::fs::create_dir_all(&retained).map_err(|e| e.to_string())?;
    note::write_json(&retained.join("run.json"), &run.record)?;
    std::fs::copy(run.work.join("ngspice.log"), retained.join("ngspice.log"))
        .map_err(|e| e.to_string())?;
    note::write_json(
        &retained.join("provenance.json"),
        &json!({
            "machine":power::machine(), "cache":run.work,
            "raw_sha256":hash(&std::fs::read(run.work.join("plot0.raw")).map_err(|e|e.to_string())?),
            "log_sha256":hash(&std::fs::read(run.work.join("ngspice.log")).map_err(|e|e.to_string())?)
        }),
    )?;
    Ok(run)
}
#[allow(clippy::too_many_arguments)]
fn prepare(
    out: &Path,
    label: &str,
    body: &str,
    group: chain::Group,
    setup: &voice::Setup,
    duration: f64,
    step: f64,
    sources: Value,
) -> Result<(), String> {
    tool()?;
    let work = out.join("cache").join(label);
    if work.exists() || out.join(format!("{label}.json")).exists() {
        return Err("refuse to overwrite a prepared or started case".into());
    }
    std::fs::create_dir_all(&work).map_err(|e| e.to_string())?;
    let deck = format!(
        "{body}.control\nset filetype=binary\nset noaskquit\ntran {step:.12e} {duration:.12e} 0 {step:.12e}\nrusage all\nwrite plot0.raw all\nquit\n.endc\n.end\n"
    );
    std::fs::write(work.join("circuit.cir"), &deck).map_err(|e| e.to_string())?;
    note::write_json(
        &out.join(format!("{label}-fixture.json")),
        &json!({
            "machine":power::machine(),"ngspice":"ngspice-47","group":group,"setup":setup,
            "duration_seconds":duration,"maximum_step_seconds":step,
            "saved_variables":chain::saved(group).len()+1,
            "solver":if step==1e-6 {convergence::L3H} else {convergence::LADDER[3]},
            "control_hz":100_000.,"audio_hz":if label=="grid-2MHz" {2e6} else {1e6},
            "body_sha256":hash(body.as_bytes()),"executable_deck_sha256":hash(deck.as_bytes()),
            "sources":sources
        }),
    )
}
fn prepare_short(baseline: &Path, study: &Path, out: &Path) -> Result<(), String> {
    let original = std::fs::read_to_string(baseline).map_err(|e| e.to_string())?;
    if hash(original.as_bytes()) != BASE_HASH {
        return Err("D49 baseline fixture hash changed".into());
    }
    let (body, _) = original
        .split_once(".control\n")
        .ok_or("missing analysis")?;
    let control = source(study, "fixed-control-input", out)?;
    let oscillator = source(study, "fixed-oscillator-input", out)?;
    let setup: voice::Setup =
        serde_json::from_value(oscillator.record["setup"].clone()).map_err(|e| e.to_string())?;
    if serde_json::to_value(convergence::Case::SingleVco.setup()).map_err(|e| e.to_string())?
        != oscillator.record["setup"]
    {
        return Err("original single-VCO setup changed".into());
    }
    let upstream = [control, oscillator];
    let rebuilt = chain::deck_with(
        chain::Group::Filters,
        &setup,
        SHORT,
        convergence::LADDER[3],
        &upstream,
        chain::RunOptions {
            cpu_limit_seconds: 0,
            ..Default::default()
        },
    )?;
    if rebuilt != body {
        return Err("current builder does not reproduce every original fixture byte".into());
    }
    let provenance = json!({"baseline":baseline,"baseline_sha256":BASE_HASH,
        "control":upstream[0].record["identity"],"oscillator":upstream[1].record["identity"],
        "original_body_reproduced_byte_for_byte":true});
    prepare(
        out,
        "grid-1MHz",
        body,
        chain::Group::Filters,
        &setup,
        SHORT,
        2e-6,
        provenance.clone(),
    )?;
    let old = chain::replay_at(&upstream[1].plot, "mixed", SHORT, 1e6)?;
    let new = chain::replay_at(&upstream[1].plot, "mixed", SHORT, 2e6)?;
    if body.matches(&old).count() != 1 {
        return Err("original audio replay mismatch".into());
    }
    let finer = body.replacen(&old, &new, 1);
    prepare(
        out,
        "grid-2MHz",
        &finer,
        chain::Group::Filters,
        &setup,
        SHORT,
        2e-6,
        provenance.clone(),
    )?;
    // Retain every 0.3 s PWL knot, so the shared prefix is exactly the same
    // input function; only the analysis endpoint and its half step change.
    prepare(
        out,
        "half-240ms",
        body,
        chain::Group::Filters,
        &setup,
        WINDOW,
        1e-6,
        provenance,
    )
}
fn plot(out: &Path, label: &str) -> Result<(Plot, Value), String> {
    tool()?;
    let fixture = read(&out.join(format!("{label}-fixture.json")))?;
    let run = read(&out.join(format!("{label}.json")))?;
    let work = out.join("cache").join(label);
    for (name, key) in [
        ("circuit.cir", "executable_deck_sha256"),
        ("ngspice.log", "log_sha256"),
        ("plot0.raw", "raw_sha256"),
    ] {
        let actual = hash(&std::fs::read(work.join(name)).map_err(|e| e.to_string())?);
        if run[key] != actual || (name == "circuit.cir" && fixture[key] != actual) {
            return Err(format!("{label}: changed {name}"));
        }
    }
    let log = std::fs::read_to_string(work.join("ngspice.log")).map_err(|e| e.to_string())?;
    voice::validate_log(&log)?;
    if run["status"] != "completed" {
        return Err("case did not complete".into());
    }
    let mut plots = plugin_kit_spice::parse_raw(
        &std::fs::read(work.join("plot0.raw")).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    if plots.len() != 1 {
        return Err("expected exactly one plot".into());
    }
    let plot = plots.remove(0);
    let group: chain::Group =
        serde_json::from_value(fixture["group"].clone()).map_err(|e| e.to_string())?;
    voice::validate_nodes_with_step(
        &plot,
        fixture["duration_seconds"].as_f64().ok_or("duration")?,
        fixture["maximum_step_seconds"].as_f64().ok_or("step")?,
        &chain::saved(group),
    )?;
    Ok((plot, fixture))
}
fn validate(out: &Path, label: &str) -> Result<(), String> {
    let (p, f) = plot(out, label)?;
    let group: chain::Group =
        serde_json::from_value(f["group"].clone()).map_err(|e| e.to_string())?;
    let setup: voice::Setup =
        serde_json::from_value(f["setup"].clone()).map_err(|e| e.to_string())?;
    let ready = chain::readiness(group, &p, setup.key_on_seconds)?;
    note::write_json(
        &out.join(format!("{label}-validation.json")),
        &json!({"passes":true,"readiness":ready,"time_steps":note::time_steps(&p)?}),
    )
}
fn compare(out: &Path, first: &str, second: &str, duration: f64) -> Result<(), String> {
    let (a, fa) = plot(out, first)?;
    let (b, fb) = plot(out, second)?;
    if fa["setup"] != fb["setup"] {
        return Err("comparison setups differ".into());
    }
    let setup: voice::Setup =
        serde_json::from_value(fa["setup"].clone()).map_err(|e| e.to_string())?;
    let mut outputs = json!({});
    let mut passes = true;
    let start = setup.key_on_seconds + 0.06;
    let end = setup.key_on_seconds + setup.key_duration_seconds - 0.005;
    for node in ["hp_out", "lp_out"] {
        let mut measured = Vec::new();
        let mut readings = Vec::new();
        for (p, f) in [(&a, &fa), (&b, &fb)] {
            let step = f["maximum_step_seconds"].as_f64().ok_or("step")?;
            audio::validate_with_step(p, f["duration_seconds"].as_f64().ok_or("duration")?, step)?;
            let pitch = measurements::ramp_pitch(p, node, start, end)?;
            let hz = pitch["frequency_hz"].as_f64().ok_or("frequency")?;
            let samples = audio::from_plot_with_step(p, node, duration, step)?;
            let harmonics = convergence::harmonics(&samples, start, hz)?;
            readings.push(pitch);
            measured.push(chain::Measured {
                values: chain::Measures {
                    periods_seconds: vec![1. / hz],
                    envelopes: json!({}),
                    harmonics_db_volts: Some(harmonics),
                    frequency_hz: Some(hz),
                },
                samples,
            });
        }
        let comparison = chain::compare(&measured[1], &measured[0], chain::Group::Filters, &setup)?;
        passes &= comparison.reference_pass;
        outputs[node] = json!({"first":measured[0].values,"second":measured[1].values,
            "pitch_readings":readings,"comparison":comparison});
    }
    note::write_json(
        &out.join(format!("{first}-against-{second}.json")),
        &json!({
        "first":first,"second":second,"trace_window_seconds":[0.,duration],
        "steady_window_seconds":[start,end],"outputs":outputs,"passes":passes,
        "envelope_timing":"Unchanged native generators, measured at their generators by D40; no filter-output envelope timing claim.",
        "classification":if duration==WINDOW {"Half-step proof over the first 240 ms only, not over the whole note."} else {"Audio-grid comparison over complete 0.3 s traces."}}),
    )
}
fn prepare_note(study: &Path, out: &Path, group: chain::Group) -> Result<(), String> {
    let control = source(study, "note-control", out)?;
    let setup: voice::Setup =
        serde_json::from_value(control.record["setup"].clone()).map_err(|e| e.to_string())?;
    let duration = control.record["identity"]["duration_seconds"]
        .as_f64()
        .ok_or("note duration")?;
    if duration != 1.570014 || setup.key_duration_seconds != 0.5 {
        return Err("default note prefix changed".into());
    }
    let mut upstream = vec![control];
    if group == chain::Group::Filters {
        validate(out, "note-oscillators")?;
        let (p, f) = plot(out, "note-oscillators")?;
        upstream.push(chain::Run {
            group: chain::Group::Oscillators,
            plot: p,
            record: f,
            work: out.join("cache/note-oscillators"),
        });
    }
    let body = chain::deck_with(
        group,
        &setup,
        duration,
        convergence::LADDER[3],
        &upstream,
        chain::RunOptions {
            cpu_limit_seconds: 0,
            ..Default::default()
        },
    )?;
    prepare(
        out,
        &format!("note-{}", group.id()),
        &body,
        group,
        &setup,
        duration,
        2e-6,
        json!({"control":upstream[0].record["identity"],"oscillator":upstream.get(1).map(|r|&r.record)}),
    )
}
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice(){
        ["prepare-short",baseline,study,out]=>prepare_short(Path::new(baseline),Path::new(study),Path::new(out)),
        ["grid",out]=>compare(Path::new(out),"grid-1MHz","grid-2MHz",SHORT),
        ["half",out]=>compare(Path::new(out),"grid-1MHz","half-240ms",WINDOW),
        ["prepare-note-oscillators",study,out]=>prepare_note(Path::new(study),Path::new(out),chain::Group::Oscillators),
        ["prepare-note-filters",study,out]=>prepare_note(Path::new(study),Path::new(out),chain::Group::Filters),
        ["validate",out,label]=>validate(Path::new(out),label),
        _=>Err("usage: filters_l3 prepare-short BASELINE STUDY OUT | grid OUT | half OUT | prepare-note-oscillators STUDY OUT | prepare-note-filters STUDY OUT | validate OUT CASE".into())
    }
}
