//! Prepare D51's fixed filter fixture; this program never starts a simulation.
use ms20_lab::{block_chain, note};
use plugin_kit_spice::{Ngspice, Plot};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::path::Path;

const NATIVE_END: f64 = 0.3;
const STOP: f64 = 39322. / 131072.;
const BASE_HASH: &str = "41b6272552460ab292adb3203ff5ecc4c158bdbfd4520faee7f4c100eac33a2e";
const TRAN: &str = "tran 5.000000000000e-7 3.000000000000e-1 0 5.000000000000e-7\n";

fn hash(data: &[u8]) -> String {
    Sha256::digest(data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn extend_endpoint(plot: &Plot, stop: f64) -> Result<Plot, String> {
    ms20_lab::audio::validate_with_step(plot, NATIVE_END, NATIVE_END)?;
    let time = plot.get("time").ok_or("missing time")?;
    if time.last() != Some(&NATIVE_END) || stop <= NATIVE_END || !stop.is_finite() {
        return Err("unexpected native endpoint or extension".into());
    }
    let mut result = plot.clone();
    for (name, values) in result.names.iter().zip(&mut result.real) {
        values.push(if name == "time" {
            stop
        } else {
            *values.last().ok_or("empty native vector")?
        });
    }
    Ok(result)
}

fn prepare(baseline: &Path, study: &Path, out: &Path) -> Result<(), String> {
    let original = std::fs::read_to_string(baseline).map_err(|e| e.to_string())?;
    if hash(original.as_bytes()) != BASE_HASH || original.matches(TRAN).count() != 1 {
        return Err("original L3q executable differs from D50".into());
    }
    let ng = Ngspice::find().map_err(|e| e.to_string())?;
    let root = study.join("cache");
    let control_path = study.join("fixed-control-input/run.json");
    let control = block_chain::load_recorded(&ng, &control_path, &root)?;
    let mut chosen = None;
    // Require complete byte equality at the old grids, not merely similar traces.
    for name in ["fixed-oscillator-input", "archived-L3-oscillator-input"] {
        let path = study.join(name).join("run.json");
        if !path.is_file() {
            continue;
        }
        let run = block_chain::load_recorded(&ng, &path, &root)?;
        let old = block_chain::replay_at(&run.plot, "mixed", NATIVE_END, 1e6)?;
        if original.contains(&old) {
            chosen = Some((run, path));
            break;
        }
    }
    let (oscillator, oscillator_path) = chosen.ok_or("no exact original audio source")?;
    let mut deck = original.clone();
    let mut common_before = original.clone();
    let mut sources = Vec::<Value>::new();
    for (run, node, old_hz, exponent, record_path) in [
        (&oscillator, "mixed", 1e6, 20, &oscillator_path),
        (&control, "to_vcf", 1e5, 17, &control_path),
        (&control, "eg2_vcf", 1e5, 17, &control_path),
    ] {
        let old = block_chain::replay_at(&run.plot, node, NATIVE_END, old_hz)?;
        if deck.matches(&old).count() != 1 {
            return Err(format!("{node}: original replay not reproduced exactly"));
        }
        let extended = extend_endpoint(&run.plot, STOP)?;
        let new = block_chain::replay_at(&extended, node, STOP, 2_f64.powi(exponent))?;
        check_written_grid(&new, exponent, STOP)?;
        deck = deck.replacen(&old, &new, 1);
        common_before = common_before.replacen(&old, "<replay>\n", 1);
        sources.push(json!({"node":node,"exponent":exponent,"rate_hz":2_f64.powi(exponent),
            "knots":new.lines().count()-2,"old_replay_sha256":hash(old.as_bytes()),
            "new_replay_sha256":hash(new.as_bytes()),"native_record":record_path,
            "native_identity":run.record["identity"],
            "native_raw_sha256":hash(&std::fs::read(run.work.join("plot0.raw")).map_err(|e|e.to_string())?)}));
    }
    let new_tran = format!("tran 5.000000000000e-7 {STOP:.17e} 0 5.000000000000e-7\n");
    deck = deck.replacen(TRAN, &new_tran, 1);
    let mut common_after = deck.clone();
    for source in &sources {
        let node = source["node"].as_str().ok_or("source node")?;
        let start = common_after
            .find(&format!("v_replay_{node} "))
            .ok_or("replay start")?;
        let end = start + common_after[start..].find("+ )\n").ok_or("replay end")? + 4;
        common_after.replace_range(start..end, "<replay>\n");
    }
    common_before = common_before.replace(TRAN, "<analysis>\n");
    common_after = common_after.replace(&new_tran, "<analysis>\n");
    if common_before != common_after {
        return Err("fixture changed outside replays and tran stop".into());
    }
    let work = out.join("cache/L3q");
    std::fs::create_dir_all(&work).map_err(|e| e.to_string())?;
    let path = work.join("circuit.cir");
    if path.exists() || out.join("L3q.json").exists() {
        return Err("refuse to overwrite a prepared experiment".into());
    }
    std::fs::write(path, &deck).map_err(|e| e.to_string())?;
    note::write_json(
        &out.join("fixture.json"),
        &json!({"machine":"lab-linux",
        "baseline_deck":baseline,"baseline_executable_sha256":BASE_HASH,
        "L3q_executable_sha256":hash(deck.as_bytes()),"native_duration_seconds":NATIVE_END,
        "stop_seconds":STOP,"endpoint_extension_seconds":STOP-NATIVE_END,
        "method":"Existing centered native interval integration v1, native endpoint held to common dyadic stop",
        "other_fixture_bytes_identical":true,"other_fixture_bytes_sha256":hash(common_before.as_bytes()),
        "unchanged_nondyadic_times":"L3q print increment and maximum step 5e-7 s; L3e 2.5e-7 s if permitted; fixed device model time constants",
        "sources":sources}),
    )
}

fn check_written_grid(source: &str, exponent: i32, stop: f64) -> Result<(), String> {
    let step = 2_f64.powi(-exponent);
    let count = (stop / step) as usize + 1;
    let mut previous = None;
    let mut seen = 0;
    for (k, line) in source.lines().skip(1).take(count).enumerate() {
        let tokens: Vec<_> = line.split_whitespace().collect();
        if tokens.len() != 3 || tokens[0] != "+" {
            return Err("short or malformed written replay".into());
        }
        let time: f64 = tokens[1].parse::<f64>().map_err(|e| e.to_string())?;
        let voltage: f64 = tokens[2].parse::<f64>().map_err(|e| e.to_string())?;
        if time.to_bits() != (k as f64 * step).to_bits()
            || !voltage.is_finite()
            || previous.is_some_and(|p| time - p != step)
        {
            return Err("written knot or interval is not exact and finite".into());
        }
        previous = Some(time);
        seen += 1;
    }
    if seen != count || source.lines().count() != count + 2 || previous != Some(stop) {
        return Err("written grid is incomplete".into());
    }
    Ok(())
}

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    match args.as_slice() {
        [baseline, study, out] => prepare(Path::new(baseline), Path::new(study), Path::new(out)),
        _ => Err("usage: dyadic_grid BASELINE_DECK SOURCE_STUDY NEW_EVIDENCE_DIR".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ramp(stop: f64) -> Plot {
        Plot {
            name: "linear native trace".into(),
            names: vec!["time".into(), "v(input)".into()],
            real: vec![
                vec![0., stop / 3., 2. * stop / 3., stop],
                vec![0., stop / 3., 2. * stop / 3., stop],
            ],
            complex: vec![],
        }
    }

    #[test]
    fn written_dyadic_knots_and_differences_are_exact_across_clock_boundaries() {
        for exponent in [17, 20] {
            let source = block_chain::replay_at(&ramp(STOP), "input", STOP, 2_f64.powi(exponent))
                .expect("replay");
            check_written_grid(&source, exponent, STOP).expect("every written knot");
            let stamps: Vec<f64> = source
                .lines()
                .skip(1)
                .take(source.lines().count() - 2)
                .filter_map(|s| s.split_whitespace().nth(1))
                .map(|s| s.parse().expect("time"))
                .collect();
            for a in [0, 1, 8191, 8192, 16383, 16384] {
                let b = stamps.len() - 1;
                assert_eq!(
                    stamps[b] - stamps[a],
                    (b - a) as f64 * 2_f64.powi(-exponent)
                );
            }
        }
        let written_stop = format!("{STOP:.17e}").parse::<f64>().expect("stop");
        assert_eq!(written_stop, STOP);
        assert!(written_stop >= NATIVE_END);
    }

    #[test]
    fn dyadic_replay_keeps_centered_interval_means_and_endpoint_hold() {
        let plot = extend_endpoint(&ramp(NATIVE_END), STOP).expect("extend");
        for exponent in [17, 20] {
            let hz = 2_f64.powi(exponent);
            let points = block_chain::uniform_points(&plot, "input", STOP, hz).expect("means");
            assert_eq!(points[0].1, 0.25 / hz);
            for &(time, value) in &points[1..] {
                if time + 0.5 / hz <= NATIVE_END {
                    assert!((time - value).abs() < 2e-16);
                }
            }
            assert!(points.last().expect("last").1 <= NATIVE_END);
        }
    }

    #[test]
    fn dyadic_preparation_rejects_nonfinite_short_and_changed_native_endpoints() {
        for bad in 0..4 {
            let mut plot = ramp(NATIVE_END);
            match bad {
                0 => plot.real[1][1] = f64::NAN,
                1 => {
                    plot.real[1].pop();
                }
                2 => plot.real[0][1] = 0.,
                _ => plot.real[0][3] -= 1e-4,
            }
            assert!(extend_endpoint(&plot, STOP).is_err());
        }
    }
}
