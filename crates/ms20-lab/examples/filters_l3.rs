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
    if ng.version != plugin_kit_spice::REFERENCE || std::env::consts::OS != "linux" {
        return Err("D53 requires Linux workstation and ngspice 47".into());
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
    solver: convergence::SolverOptions,
    sources: Value,
) -> Result<(), String> {
    tool()?;
    let step = solver.maximum_step_seconds;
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
            "solver":solver,"control_offset_seconds":0.,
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
        convergence::LADDER[3],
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
        convergence::LADDER[3],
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
        convergence::L3H,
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
        convergence::LADDER[3],
        json!({"control":upstream[0].record["identity"],"oscillator":upstream.get(1).map(|r|&r.record)}),
    )
}
const OFFSET: f64 = 0.25e-6;

fn written_knots(deck: &str, node: &str) -> Result<Vec<f64>, String> {
    let marker = format!("v_replay_{node} {node} 0 PWL(\n");
    if deck.matches(&marker).count() != 1 {
        return Err("missing or duplicate replay source".into());
    }
    let body = deck
        .split_once(&marker)
        .ok_or("missing source")?
        .1
        .split_once("+ )\n")
        .ok_or("missing PWL end")?
        .0;
    let mut result = Vec::new();
    for line in body.lines() {
        let words: Vec<_> = line.split_whitespace().collect();
        if words.len() != 3 || words[0] != "+" {
            return Err("invalid written knot".into());
        }
        let time = words[1].parse::<f64>().map_err(|e| e.to_string())?;
        let value = words[2].parse::<f64>().map_err(|e| e.to_string())?;
        if !time.is_finite()
            || !value.is_finite()
            || time < 0.
            || result.last().is_some_and(|last| time <= *last)
        {
            return Err("nonfinite or unordered written replay".into());
        }
        result.push(time);
    }
    if result.len() < 4 {
        return Err("short written replay".into());
    }
    Ok(result)
}
fn separated_knots(deck: &str) -> Result<f64, String> {
    let audio = written_knots(deck, "mixed")?;
    let mut minimum = f64::INFINITY;
    for node in ["to_vcf", "eg2_vcf"] {
        let mut index = 0;
        for control in written_knots(deck, node)? {
            while index + 1 < audio.len() && audio[index + 1] <= control {
                index += 1;
            }
            let mut distance = (audio[index] - control).abs();
            if index + 1 < audio.len() {
                distance = distance.min((audio[index + 1] - control).abs());
            }
            if distance <= 1e-12 {
                return Err("control and audio knots lie within 1e-12 s".into());
            }
            minimum = minimum.min(distance);
        }
    }
    Ok(minimum)
}
#[allow(clippy::too_many_arguments)]
fn prepare_offset(
    baseline: &Path,
    study: &Path,
    out: &Path,
    label: &str,
    rung: &str,
    control_hz: f64,
    audio_hz: f64,
) -> Result<(), String> {
    let base_rung = rung.strip_suffix("-half").unwrap_or(rung);
    let mut solver = chain::RUNGS
        .iter()
        .find(|r| r.label == base_rung)
        .ok_or("unknown prescribed filter rung")?
        .options;
    if rung.ends_with("-half") {
        solver = solver.half_step();
    }
    if ![100_000., 200_000.].contains(&control_hz) || ![1e6, 2e6].contains(&audio_hz) {
        return Err("only the briefed decimal grid pairs are authorised".into());
    }
    let original = std::fs::read_to_string(baseline).map_err(|e| e.to_string())?;
    if hash(original.as_bytes()) != BASE_HASH {
        return Err("D49 baseline changed".into());
    }
    let original_body = original.split_once(".control\n").ok_or("analysis")?.0;
    let control = source(study, "fixed-control-input", out)?;
    let oscillator = source(study, "fixed-oscillator-input", out)?;
    let setup: voice::Setup =
        serde_json::from_value(oscillator.record["setup"].clone()).map_err(|e| e.to_string())?;
    let mut body = original_body.to_string();
    let mut before = original_body.to_string();
    let mut after_sources = Vec::new();
    let mut provenance = Vec::new();
    for (run, node, hz, offset) in [
        (&oscillator, "mixed", audio_hz, 0.),
        (&control, "to_vcf", control_hz, OFFSET),
        (&control, "eg2_vcf", control_hz, OFFSET),
    ] {
        let old_hz = if node == "mixed" { 1e6 } else { 100_000. };
        let old = chain::replay_at(&run.plot, node, SHORT, old_hz)?;
        let new = chain::replay_at_offset(&run.plot, node, SHORT, hz, offset)?;
        if body.matches(&old).count() != 1 {
            return Err("original replay does not reproduce".into());
        }
        body = body.replacen(&old, &new, 1);
        before = before.replacen(&old, "<replay>\n", 1);
        provenance.push(json!({"node":node,"rate_hz":hz,"offset_seconds":offset,
            "old_replay_sha256":hash(old.as_bytes()),"replay_sha256":hash(new.as_bytes()),"native_identity":run.record["identity"]}));
        after_sources.push(new);
    }
    let mut after = body.clone();
    for source in after_sources {
        after = after.replacen(&source, "<replay>\n", 1);
    }
    if before != after {
        return Err("fixture changed outside replays".into());
    }
    let old_options = convergence::L3Q.statement()?;
    if body.matches(&old_options).count() != 1 {
        return Err("original solver options changed".into());
    }
    body = body.replacen(&old_options, &solver.statement()?, 1);
    let minimum = separated_knots(&body)?;
    prepare(
        out,
        label,
        &body,
        chain::Group::Filters,
        &setup,
        SHORT,
        solver,
        json!({
        "baseline":baseline,"baseline_sha256":BASE_HASH,"sources":provenance,
        "other_fixture_bytes_identical":true,"other_fixture_bytes_sha256":hash(before.as_bytes())}),
    )?;
    let path = out.join(format!("{label}-fixture.json"));
    let mut fixture = read(&path)?;
    fixture["rung"] = json!(rung);
    fixture["control_hz"] = json!(control_hz);
    fixture["audio_hz"] = json!(audio_hz);
    fixture["control_offset_seconds"] = json!(OFFSET);
    fixture["minimum_written_control_audio_separation_seconds"] = json!(minimum);
    fixture["endpoint_policy"] = json!(
        "Offset grid has no zero or endpoint knot; native interval means use neighbour midpoints, with first and last cells clipped to [0, 0.3 s]. PWL holds each endpoint value beyond its first and last knots."
    );
    note::write_json(&path, &fixture)
}

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let words: Vec<_> = args.iter().map(String::as_str).collect();
    match words.as_slice() {
        ["prepare-short", baseline, study, out] => prepare_short(Path::new(baseline), Path::new(study), Path::new(out)),
        ["prepare-offset", baseline, study, out, label, rung, control, audio] => prepare_offset(
            Path::new(baseline), Path::new(study), Path::new(out), label, rung,
            control.parse::<f64>().map_err(|e| e.to_string())?,
            audio.parse::<f64>().map_err(|e| e.to_string())?),
        ["compare", out, first, second] => compare(Path::new(out), first, second, SHORT),
        ["grid", out] => compare(Path::new(out), "grid-1MHz", "grid-2MHz", SHORT),
        ["half", out] => compare(Path::new(out), "grid-1MHz", "half-240ms", WINDOW),
        ["prepare-note-oscillators", study, out] => prepare_note(Path::new(study), Path::new(out), chain::Group::Oscillators),
        ["prepare-note-filters", study, out] => prepare_note(Path::new(study), Path::new(out), chain::Group::Filters),
        ["validate", out, label] => validate(Path::new(out), label),
        _ => Err("usage: filters_l3 prepare-short BASELINE STUDY OUT | prepare-offset BASELINE STUDY OUT CASE RUNG CONTROL_HZ AUDIO_HZ | compare OUT FIRST SECOND | grid OUT | half OUT | prepare-note-oscillators STUDY OUT | prepare-note-filters STUDY OUT | validate OUT CASE".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn written_offset_decks_keep_every_control_knot_more_than_one_picosecond_from_audio() {
        let p = Plot {
            name: "linear native".into(),
            names: vec![
                "time".into(),
                "v(mixed)".into(),
                "v(to_vcf)".into(),
                "v(eg2_vcf)".into(),
            ],
            real: vec![
                vec![0., 0.1, 0.2, 0.3],
                vec![0., 0.1, 0.2, 0.3],
                vec![0., 0.1, 0.2, 0.3],
                vec![0., 0.1, 0.2, 0.3],
            ],
            complex: vec![],
        };
        for control_hz in [100_000., 200_000.] {
            for audio_hz in [1e6, 2e6] {
                let mut deck = String::from("Written D54 grid fixture\n");
                for (node, hz, offset) in [
                    ("mixed", audio_hz, 0.),
                    ("to_vcf", control_hz, OFFSET),
                    ("eg2_vcf", control_hz, OFFSET),
                ] {
                    deck.push_str(
                        &chain::replay_at_offset(&p, node, SHORT, hz, offset)
                            .expect("interval means"),
                    );
                }
                let file = tempfile::NamedTempFile::new().expect("written deck");
                std::fs::write(file.path(), &deck).expect("write");
                let written = std::fs::read_to_string(file.path()).expect("read written bytes");
                assert!(separated_knots(&written).expect("all written knots") > 0.249999e-6);
                let control = written_knots(&written, "to_vcf").expect("control");
                assert_eq!(control[0], OFFSET);
                assert!(*control.last().expect("last") < SHORT);
                for time in [0., 1e-12] {
                    let old = format!("+ {OFFSET:.17e}");
                    let bad = written.replacen(&old, &format!("+ {time:.17e}"), 1);
                    assert!(separated_knots(&bad).is_err());
                }
            }
        }
    }
    #[test]
    fn offset_interval_means_cover_the_native_window_and_reject_invalid_inputs() {
        let mut p = Plot {
            name: "ramp".into(),
            names: vec!["time".into(), "v(x)".into()],
            real: vec![vec![0., 0.1, 0.2, 0.3], vec![0., 0.1, 0.2, 0.3]],
            complex: vec![],
        };
        let points = chain::uniform_points_offset(&p, "x", SHORT, 100_000., OFFSET).expect("means");
        let step = 1e-5;
        for (k, &(center, mean)) in points.iter().enumerate() {
            let left = if k == 0 {
                0.
            } else {
                0.5 * (points[k - 1].0 + center)
            };
            let right = if k + 1 == points.len() {
                SHORT
            } else {
                0.5 * (center + points[k + 1].0)
            };
            assert!((mean - 0.5 * (left + right)).abs() < 1e-15);
            assert!((center - (k as f64 * step + OFFSET)).abs() < 1e-15);
        }
        for offset in [f64::NAN, -OFFSET, step, f64::INFINITY] {
            assert!(chain::uniform_points_offset(&p, "x", SHORT, 100_000., offset).is_err());
        }
        p.real[1][1] = f64::NAN;
        assert!(chain::uniform_points_offset(&p, "x", SHORT, 100_000., OFFSET).is_err());
        p.real[1][1] = 0.1;
        p.real[1].pop();
        assert!(chain::uniform_points_offset(&p, "x", SHORT, 100_000., OFFSET).is_err());
        assert!(chain::uniform_points_offset(&p, "missing", SHORT, 100_000., OFFSET).is_err());
    }
}
