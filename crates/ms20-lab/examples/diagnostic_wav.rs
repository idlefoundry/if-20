//! Export a retained whole-voice diagnostic; this never promotes it to a reference.
use ms20_lab::{audio, convergence, note, power, voice};
use plugin_kit_spice::Ngspice;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, path::Path};

fn hash(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}
fn read(path: &Path) -> Result<Value, String> {
    serde_json::from_slice(&std::fs::read(path).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())
}
fn listening(samples: &[f32]) -> Result<(Vec<f32>, f64), String> {
    let fade = (0.005 * f64::from(audio::RATE)) as usize;
    if samples.len() <= 2 * fade {
        return Err("short diagnostic listening input".into());
    }
    let (mut samples, dc) = audio::remove_dc(samples)?;
    let length = samples.len();
    for (i, sample) in samples.iter_mut().enumerate() {
        *sample *= (i as f64 / fade as f64)
            .min((length - 1 - i) as f64 / fade as f64)
            .min(1.) as f32;
    }
    Ok((samples, dc))
}
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [source, out] = args.as_slice() else {
        return Err("usage: diagnostic_wav RETAINED_CHAIN_NOTE_EVIDENCE OUTPUT_DIRECTORY".into());
    };
    let root = Path::new(source);
    let out = Path::new(out);
    let ng = Ngspice::find().map_err(|e| e.to_string())?;
    if ng.version != plugin_kit_spice::REFERENCE || std::env::consts::OS != "linux" {
        return Err("diagnostic source requires Linux workstation and ngspice 47".into());
    }
    let fixture = read(&root.join("whole-L1-fixture.json"))?;
    let record = read(&root.join("whole-L1.json"))?;
    if fixture["whole_voice"] != true || record["status"] != "completed" {
        return Err("requires a completed retained whole-voice diagnostic".into());
    }
    let work = root.join("cache/whole-L1");
    for (name, key) in [
        ("circuit.cir", "executable_deck_sha256"),
        ("ngspice.log", "log_sha256"),
        ("plot0.raw", "raw_sha256"),
    ] {
        let actual = hash(&std::fs::read(work.join(name)).map_err(|e| e.to_string())?);
        if record[key] != actual || (name == "circuit.cir" && fixture[key] != actual) {
            return Err(format!("changed retained {name}"));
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
        return Err("expected one retained native transient".into());
    }
    let plot = plots.remove(0);
    let saved = fixture["saved_nodes"]
        .as_array()
        .ok_or("missing saved nodes")?;
    let saved: Vec<_> = saved
        .iter()
        .map(|s| s.as_str().ok_or("invalid node"))
        .collect::<Result<_, _>>()?;
    let expected: BTreeSet<_> = std::iter::once("time".to_string())
        .chain(saved.iter().map(|n| format!("v({n})")))
        .collect();
    let actual: BTreeSet<_> = plot.names.iter().map(|n| n.to_ascii_lowercase()).collect();
    if expected != actual || actual.len() != plot.names.len() {
        return Err("retained native columns changed".into());
    }
    let duration = fixture["duration_seconds"].as_f64().ok_or("duration")?;
    let step = fixture["maximum_step_seconds"]
        .as_f64()
        .ok_or("maximum step")?;
    voice::validate_nodes_with_step(&plot, duration, step, &saved)?;
    let setup: voice::Setup =
        serde_json::from_value(fixture["setup"].clone()).map_err(|e| e.to_string())?;
    if setup.key_duration_seconds != 0.5 || duration < setup.key_on_seconds + 1.5 {
        return Err("diagnostic must retain a half-second hold and one-second release".into());
    }
    let samples = audio::from_plot_with_step(&plot, "signal_output", duration, step)?;
    let first = ((setup.key_on_seconds - 0.005).max(0.) * f64::from(audio::RATE)).floor() as usize;
    let (listen, dc) = listening(samples.get(first..).ok_or("short listening source")?)?;
    let peak = listen.iter().map(|v| v.abs()).fold(0_f32, f32::max);
    if peak < 1e-6 {
        return Err("silent diagnostic output".into());
    }
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    audio::write_wav(&out.join("diagnostic-raw.wav"), &samples)?;
    audio::write_wav(&out.join("diagnostic-listen.wav"), &listen)?;
    note::write_json(
        &out.join("diagnostic.json"),
        &json!({
            "kind":"Unvalidated whole-circuit single-VCO listening diagnostic",
            "validated_reference":false,"qualified_default_chain_preview":false,
            "limitations":"The whole-L1 oscillator readiness and period comparison fail; the qualified two-VCO default chain remains incomplete. This file is provided only to hear the retained diagnostic.",
            "new_transient_simulations":0,"machine":power::machine(),"ngspice":ng.version,
            "source_root":root,"source_record":record,"fixture":fixture,
            "source_validation":read(&root.join("whole-L1-validation.json"))?,
            "whole_comparison":read(&root.join("whole-comparison.json"))?,
            "format":{"sample_rate_hz":audio::RATE,"channels":1,"bits":32,"type":"IEEE float","volts_per_sample_unit":1.,"normalization":false},
            "raw_frames":samples.len(),"raw_duration_seconds":samples.len() as f64 / f64::from(audio::RATE),
            "listening_frames":listen.len(),"listening_start_in_raw_seconds":first as f64 / f64::from(audio::RATE),
            "listening_dc_removed_volts":dc,"fade_seconds":0.005,"listening_peak":peak,
            "tail":"The complete retained one-second release is kept; only the earlier held-start preparation is removed from the listening file.",
            "raw_sha256":hash(&std::fs::read(out.join("diagnostic-raw.wav")).map_err(|e| e.to_string())?),
            "listening_sha256":hash(&std::fs::read(out.join("diagnostic-listen.wav")).map_err(|e| e.to_string())?)
        }),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn diagnostic_listening_keeps_length_fades_and_rejects_nan_or_short_audio() {
        let source: Vec<_> = (0..10_000)
            .map(|i| 0.2 + 0.01 * (i as f32 * 0.1).sin())
            .collect();
        let (out, dc) = listening(&source).expect("listening preparation");
        assert_eq!(out.len(), source.len());
        assert_eq!(out[0], 0.);
        assert_eq!(out[out.len() - 1], 0.);
        assert!((dc - 0.2).abs() < 1e-4);
        assert!(listening(&source[..500]).is_err());
        let mut bad = source;
        bad[1000] = f32::NAN;
        assert!(listening(&bad).is_err());
    }
}
