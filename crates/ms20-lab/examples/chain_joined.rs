//! Bounded L3 control/oscillator join; no simulator launch or waveform export.
use ms20_circuit::{circuit, part::Section};
use ms20_lab::{
    audio, block_chain as chain, convergence, measurements, netlist, note, power, voice,
};
use plugin_kit_spice::{Ngspice, Plot};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, path::Path};

const DURATION: f64 = 0.3;
const START: f64 = 0.130014;
const END: f64 = 0.185014;
const OFFSET: f64 = 0.25e-6;
const CASES: [&str; 3] = ["joined-L3", "control-L3", "split-L3"];
fn hash(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
fn read(path: &Path) -> Result<Value, String> {
    serde_json::from_slice(&std::fs::read(path).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())
}
fn tool() -> Result<Ngspice, String> {
    let ng = Ngspice::find().map_err(|e| e.to_string())?;
    if ng.version != plugin_kit_spice::REFERENCE || std::env::consts::OS != "linux" {
        return Err("requires Linux workstation and ngspice 47".into());
    }
    Ok(ng)
}
fn setup() -> voice::Setup {
    convergence::Case::SingleVco.setup()
}
fn selected(section: Section, ids: &[&str]) -> Result<String, String> {
    let setup = setup();
    let parts = circuit::section(section, &setup.panel, &setup.trims)?;
    let parts: Vec<_> = parts
        .into_iter()
        .filter(|p| p.instance.is_empty() && ids.contains(&p.refdes.as_str()))
        .collect();
    if parts.len() != ids.len() {
        return Err("missing drawn input load".into());
    }
    netlist::elements(&parts)
}
fn downstream() -> Result<String, String> {
    Ok(selected(
        Section::HighPass,
        &[
            "R96",
            "VR20",
            "R91",
            "VR7",
            "R76",
            "VR17",
            "R78",
            "VR18",
            "R79",
            "J14.normal",
        ],
    )? + &selected(
        Section::LowPass,
        &[
            "R95",
            "VR21",
            "R129",
            "VR8",
            "R128",
            "VR24",
            "R130",
            "VR23",
            "R131",
            "J21.normal",
        ],
    )? + &selected(Section::VcaOutput, &["R125", "R122"])?)
}
fn sections(group: chain::Group) -> Result<String, String> {
    let setup = setup();
    group
        .sections()
        .iter()
        .map(|&s| netlist::elements(&circuit::section(s, &setup.panel, &setup.trims)?))
        .collect()
}
fn nodes(control: bool, oscillators: bool) -> Vec<&'static str> {
    let mut nodes = BTreeSet::new();
    if control {
        nodes.extend(chain::saved(chain::Group::Control));
        nodes.extend(["keyboard_key_hold_gate", "key_pressed"]);
    }
    if oscillators {
        nodes.extend(chain::saved(chain::Group::Oscillators));
        nodes.extend([
            "vco1_buffer",
            "vco2_buffer",
            "vco1_reset_drive",
            "vco2_reset_drive",
        ]);
    }
    nodes.into_iter().collect()
}
fn body(label: &str, upstream: &[chain::Run]) -> Result<String, String> {
    if !CASES.contains(&label) {
        return Err("unbriefed case".into());
    }
    let setup = setup();
    let control = label != "split-L3";
    let oscillators = label != "control-L3";
    let group = if control {
        chain::Group::Control
    } else {
        chain::Group::Oscillators
    };
    let mut deck = chain::deck_with(
        group,
        &setup,
        DURATION,
        chain::RUNGS[1].options,
        upstream,
        chain::RunOptions {
            cpu_limit_seconds: 0,
            ..Default::default()
        },
    )?;
    if label == "joined-L3" {
        let old = chain::loads(chain::Group::Control, &setup)?;
        if deck.matches(&old).count() != 1 {
            return Err("nonunique control loads".into());
        }
        let replacement = downstream()?
            + &sections(chain::Group::Oscillators)?
            + &chain::loads(chain::Group::Oscillators, &setup)?;
        deck = deck.replacen(&old, &replacement, 1);
    } else if label == "split-L3" {
        if upstream.len() != 1 || upstream[0].group != chain::Group::Control {
            return Err("requires isolated control source".into());
        }
        for &node in group.inputs() {
            let old =
                chain::replay_at(&upstream[0].plot, node, DURATION, chain::CONTROL_REPLAY_HZ)?;
            if deck.matches(&old).count() != 1 {
                return Err("missing control replay".into());
            }
            deck = deck.replacen(
                &old,
                &chain::replay_at_offset(
                    &upstream[0].plot,
                    node,
                    DURATION,
                    chain::CONTROL_REPLAY_HZ,
                    OFFSET,
                )?,
                1,
            );
        }
    }
    let saved = nodes(control, oscillators);
    deck.push_str(&format!(
        ".save {}\n",
        saved
            .iter()
            .map(|n| format!("v({n})"))
            .collect::<Vec<_>>()
            .join(" ")
    ));
    Ok(deck)
}
fn artifact(root: &Path, label: &str) -> Result<chain::Run, String> {
    tool()?;
    let f = read(&root.join(format!("{label}-fixture.json")))?;
    let record = read(&root.join(format!("{label}.json")))?;
    if record["status"] != "completed"
        || record["machine"] != "lab-linux"
        || f["setup"] != json!(setup())
        || f["solver"] != json!(chain::RUNGS[1].options)
        || f["duration_seconds"] != DURATION
    {
        return Err("incomplete or unmatched fixture".into());
    }
    let work = root.join("cache").join(label);
    for (file, key) in [
        ("circuit.cir", "executable_deck_sha256"),
        ("plot0.raw", "raw_sha256"),
        ("ngspice.log", "log_sha256"),
    ] {
        let actual = hash(&std::fs::read(work.join(file)).map_err(|e| e.to_string())?);
        if record[key] != actual || (file == "circuit.cir" && f[key] != actual) {
            return Err(format!("changed {file}"));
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
        return Err("expected one native transient".into());
    }
    let plot = plots.remove(0);
    let saved = nodes(label != "split-L3", label != "control-L3");
    let expected: BTreeSet<_> = std::iter::once("time".to_string())
        .chain(saved.iter().map(|n| format!("v({n})")))
        .collect();
    let actual: BTreeSet<_> = plot.names.iter().map(|n| n.to_ascii_lowercase()).collect();
    if actual != expected || actual.len() != plot.names.len() {
        return Err("native columns differ from declared inventory".into());
    }
    voice::validate_nodes_with_step(
        &plot,
        DURATION,
        chain::RUNGS[1].options.maximum_step_seconds,
        &saved,
    )?;
    Ok(chain::Run {
        group: if label == "control-L3" {
            chain::Group::Control
        } else {
            chain::Group::Oscillators
        },
        plot,
        record,
        work,
    })
}
fn prepare(root: &Path, label: &str) -> Result<(), String> {
    let ng = tool()?;
    let mut upstream = Vec::new();
    if label == "split-L3" {
        upstream.push(artifact(root, "control-L3")?);
    }
    let body = body(label, &upstream)?;
    let step = chain::RUNGS[1].options.maximum_step_seconds;
    let deck = format!(
        "{body}.control\nset filetype=binary\nset noaskquit\ntran {step:.12e} {DURATION:.12e} 0 {step:.12e}\nrusage all\nwrite plot0.raw all\nquit\n.endc\n.end\n"
    );
    let work = root.join("cache").join(label);
    if work.exists() || root.join(format!("{label}-fixture.json")).exists() {
        return Err("refuse to overwrite prepared case".into());
    }
    std::fs::create_dir_all(&work).map_err(|e| e.to_string())?;
    std::fs::write(work.join("circuit.cir"), &deck).map_err(|e| e.to_string())?;
    let saved = nodes(label != "split-L3", label != "control-L3");
    let source_fixture = if upstream.is_empty() {
        Value::Null
    } else {
        read(&root.join("control-L3-fixture.json"))?
    };
    let inventory = [chain::Group::Control, chain::Group::Oscillators].into_iter()
        .filter(|g| if label == "joined-L3" {true} else if label == "control-L3" {*g == chain::Group::Control} else {*g == chain::Group::Oscillators})
        .flat_map(|g| g.sections().iter().copied()).map(|section| {
            let parts = circuit::section(section, &setup().panel, &setup().trims)?;
            Ok(json!({"section":section.id(),"typed_parts":parts.len(),"elements_sha256":hash(netlist::elements(&parts)?.as_bytes())}))
        }).collect::<Result<Vec<_>,String>>()?;
    let sources = upstream
        .iter()
        .map(|r| json!({"label":"control-L3","record":r.record,"fixture":source_fixture}))
        .collect::<Vec<_>>();
    note::write_json(
        &root.join(format!("{label}-fixture.json")),
        &json!({"machine":power::machine(),"ngspice":ng.version,"group":if label=="control-L3" {chain::Group::Control}else{chain::Group::Oscillators},"joined":label=="joined-L3","whole_voice":false,"setup":setup(),"solver":chain::RUNGS[1].options,"duration_seconds":DURATION,"maximum_step_seconds":step,"saved_nodes":saved,"saved_variables":saved.len()+1,"executable_deck_sha256":hash(deck.as_bytes()),"sources":sources,"inventory":inventory,"external_control_loads_sha256":hash(downstream()?.as_bytes()),"mixer_load_sha256":hash(chain::loads(chain::Group::Oscillators,&setup())?.as_bytes()),"source_commit":std::env::var("CHAIN_JOINED_COMMIT").ok(),"control_hz":chain::CONTROL_REPLAY_HZ,"control_offset_seconds":OFFSET,"has_audio_and_control":false,"spec":{"start_guard_required":true}}),
    )
}
fn readiness(plot: &Plot, control: bool, oscillators: bool) -> Result<Value, String> {
    let setup = setup();
    let mut result = json!({});
    if control {
        result["control"] = chain::readiness(chain::Group::Control, plot, setup.key_on_seconds)?;
        let held = measurements::voltage_at(plot, "keyboard_key_storage", 0.020)?;
        let keyed = measurements::voltage_at(plot, "keyboard_cv", 0.020)?;
        result["held_storage_volts"] = json!(held);
        result["held_keyboard_volts"] = json!(keyed);
    }
    if oscillators {
        result["oscillators"] =
            chain::readiness(chain::Group::Oscillators, plot, setup.key_on_seconds)?;
    }
    Ok(result)
}
fn steady(plot: &Plot) -> Result<Value, String> {
    let mut result = json!({});
    for node in ["vco1_ramp", "vco2_ramp"] {
        let pitch = measurements::ramp_pitch(plot, node, START, END)?;
        let spread = pitch["maximum_relative_period_spread"]
            .as_f64()
            .ok_or("missing stability")?;
        if !spread.is_finite() || spread > 0.001 {
            return Err("unstable native steady periods".into());
        }
        result[node] = pitch;
    }
    Ok(result)
}
fn validate(root: &Path, label: &str) -> Result<(), String> {
    let run = artifact(root, label)?;
    let ready =
        readiness(&run.plot, label != "split-L3", label != "control-L3").and_then(|mut r| {
            if label != "control-L3" {
                r["steady_native_periods"] = steady(&run.plot)?;
            }
            Ok(r)
        });
    let result = json!({"passes":ready.is_ok(),"start_guard":ready,"time_steps":note::time_steps(&run.plot)?,"initial_volts":run.plot.names.iter().zip(&run.plot.real).map(|(n,v)|(n.clone(),json!(v[0]))).collect::<serde_json::Map<_,_>>()});
    note::write_json(&root.join(format!("{label}-validation.json")), &result)?;
    if result["passes"] != true {
        return Err("native readiness failed; no further diagnostic".into());
    }
    Ok(())
}
fn compare(root: &Path) -> Result<(), String> {
    let a = artifact(root, "joined-L3")?;
    let b = artifact(root, "split-L3")?;
    let c = artifact(root, "control-L3")?;
    let setup = setup();
    let step = chain::RUNGS[1].options.maximum_step_seconds;
    let mut results = Vec::new();
    let mut oscillator_samples = Vec::new();
    for (group, plots) in [
        (chain::Group::Oscillators, [&a.plot, &b.plot]),
        (chain::Group::Control, [&a.plot, &c.plot]),
    ] {
        let first = chain::measure(group, plots[0], &setup, DURATION, step, None)?;
        let second = chain::measure(group, plots[1], &setup, DURATION, step, None)?;
        let comparison = chain::compare(&first, &second, group, &setup)?;
        results.push(json!({"group":group,"joined":first.values,"split":second.values,"comparison":comparison}));
        if group == chain::Group::Oscillators {
            oscillator_samples = vec![first, second];
        }
    }
    let first = &oscillator_samples[0];
    let second = &oscillator_samples[1];
    let (db, scale, offset) = convergence::aligned_residual(
        &first.samples,
        &second.samples,
        START,
        END,
        first.values.periods_seconds[0],
        second.values.periods_seconds[0],
    )?;
    let left = (START * f64::from(audio::RATE)).ceil() as usize;
    let right = (END * f64::from(audio::RATE)).floor() as usize;
    let (x, _) = audio::remove_dc(&first.samples[left..right])?;
    let (y, _) = audio::remove_dc(&second.samples[left..right])?;
    let energy = x.iter().map(|&v| f64::from(v).powi(2)).sum::<f64>();
    let error = x
        .iter()
        .zip(&y)
        .map(|(&a, &b)| (f64::from(a) - f64::from(b)).powi(2))
        .sum::<f64>();
    let unaligned = 10. * (error / energy).max(f64::MIN_POSITIVE).log10();
    if !unaligned.is_finite() {
        return Err("invalid unaligned diagnostic".into());
    }
    let passes = results
        .iter()
        .all(|r| r["comparison"]["reference_pass"] == true);
    note::write_json(
        &root.join("comparison.json"),
        &json!({"passes":passes,"window_seconds":[START,END],"results":results,"alignment":{"residual_db":db,"scale":scale,"offset_seconds":offset},"unaligned_dc_removed_residual_db":unaligned,"targets":{"period_ppm":58.,"harmonics_db":0.1,"timings_percent":0.1,"residual_db":-55.}}),
    )?;
    if !passes {
        return Err("matched fixture misses unchanged targets; native work stops".into());
    }
    Ok(())
}
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["prepare", root, label] => prepare(Path::new(root), label),
        ["validate", root, label] => validate(Path::new(root), label),
        ["compare", root] => compare(Path::new(root)),
        _ => Err("usage: chain_joined prepare|validate ROOT CASE, or compare ROOT".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn inventory(deck: &str) -> std::collections::BTreeMap<String, String> {
        let mut result = std::collections::BTreeMap::new();
        let mut model = false;
        for line in deck.lines() {
            if line.starts_with(".subckt ") {
                model = true;
            }
            if line.starts_with(".ends") {
                model = false;
                continue;
            }
            if model
                || line.is_empty()
                || line.starts_with(['.', '*', '+'])
                || line.starts_with("MS-20")
            {
                continue;
            }
            let name = line.split_whitespace().next().expect("element");
            assert!(
                result.insert(name.into(), line.into()).is_none(),
                "duplicate {name}"
            );
        }
        result
    }
    #[test]
    fn joined_inventory_is_exactly_both_native_groups_and_all_drawn_external_loads() {
        let joined = body("joined-L3", &[]).expect("joined");
        let actual = inventory(&joined);
        let native = sections(chain::Group::Control).expect("controls")
            + &sections(chain::Group::Oscillators).expect("oscillators");
        let external = downstream().expect("loads")
            + &chain::loads(chain::Group::Oscillators, &setup()).expect("mixer load");
        let expected = inventory(&(native + &external));
        for (name, line) in &expected {
            assert_eq!(actual.get(name), Some(line), "{name}");
        }
        let extras: Vec<_> = actual
            .keys()
            .filter(|n| !expected.contains_key(*n))
            .map(String::as_str)
            .collect();
        assert_eq!(
            extras,
            ["v_note_key", "v_rail_raw", "v_rail_vn", "v_rail_vp"]
        );
        let control_loads = chain::loads(chain::Group::Control, &setup()).expect("builder loads");
        for (name, line) in inventory(&downstream().expect("downstream")) {
            assert_eq!(inventory(&control_loads).get(&name), Some(&line));
        }
        assert!(!joined.contains("g_load_exponential") && !joined.contains("v_load_"));
        assert!(
            !joined.contains("v_replay_") && !joined.contains(".ic ") && !joined.contains("uic")
        );
        assert!(joined.contains(&chain::RUNGS[1].options.statement().expect("L3")));
    }
    #[test]
    fn control_fixture_is_the_unchanged_group_and_native_readiness_rejects_bad_vectors() {
        let control = body("control-L3", &[]).expect("control");
        let base = chain::deck(
            chain::Group::Control,
            &setup(),
            DURATION,
            chain::RUNGS[1].options,
            &[],
        )
        .expect("base");
        assert_eq!(inventory(&control), inventory(&base));
        assert!(body("L4", &[]).is_err());
        assert!(body("split-L3", &[]).is_err());
        let bad = Plot {
            name: "bad".into(),
            names: vec!["time".into(), "v(vco1_ramp)".into()],
            real: vec![vec![0., 1e-6, 2e-6, 3e-6], vec![f64::NAN; 4]],
            complex: vec![],
        };
        assert!(readiness(&bad, true, true).is_err());
        let mut short = bad.clone();
        short.real[1] = vec![0.];
        assert!(readiness(&short, true, true).is_err());
        let mut missing = bad;
        missing.names[1] = "missing".into();
        assert!(readiness(&missing, true, true).is_err());
    }
    #[test]
    fn steady_period_gate_rejects_unstable_nan_short_and_missing_native_data() {
        let times: Vec<_> = (0..=30000).map(|i| i as f64 * 1e-5).collect();
        let waveform = |drift: f64| {
            times
                .iter()
                .map(|&t| (std::f64::consts::TAU * (500. * t + drift * t * t)).sin())
                .collect::<Vec<_>>()
        };
        let mut plot = Plot {
            name: "gate".into(),
            names: vec!["time".into(), "v(vco1_ramp)".into(), "v(vco2_ramp)".into()],
            real: vec![times.clone(), waveform(0.), waveform(0.)],
            complex: vec![],
        };
        assert!(steady(&plot).is_ok());
        plot.real[1] = waveform(100.);
        assert!(steady(&plot).is_err());
        plot.real[1] = waveform(0.);
        plot.real[1][0] = f64::NAN;
        assert!(steady(&plot).is_err());
        plot.real[1] = vec![0.];
        assert!(steady(&plot).is_err());
        plot.real[1] = waveform(0.);
        plot.names[1] = "missing".into();
        assert!(steady(&plot).is_err());
    }
    #[test]
    fn split_preserves_the_oscillator_inventory_and_only_offsets_the_accepted_control_replay() {
        let plot = Plot {
            name: "source".into(),
            names: vec!["time".into(), "v(vco1_cv)".into(), "v(exp_control)".into()],
            real: vec![vec![0., 0.1, 0.2, 0.3], vec![4.19; 4], vec![-1e-5; 4]],
            complex: vec![],
        };
        let source = chain::Run {
            group: chain::Group::Control,
            plot,
            record: json!({}),
            work: "unused".into(),
        };
        let split = body("split-L3", std::slice::from_ref(&source)).expect("split");
        let mut expected = chain::deck(
            chain::Group::Oscillators,
            &setup(),
            DURATION,
            chain::RUNGS[1].options,
            std::slice::from_ref(&source),
        )
        .expect("builder");
        for node in chain::Group::Oscillators.inputs() {
            expected = expected.replacen(
                &chain::replay_at(&source.plot, node, DURATION, 100000.).expect("old"),
                &chain::replay_at_offset(&source.plot, node, DURATION, 100000., OFFSET)
                    .expect("accepted"),
                1,
            );
        }
        assert_eq!(
            split.split(".save ").next(),
            expected.split(".save ").next()
        );
        for (label, sources) in [
            ("joined-L3", &[][..]),
            ("control-L3", &[][..]),
            ("split-L3", std::slice::from_ref(&source)),
        ] {
            let deck = body(label, sources).expect("fixture");
            let tokens: BTreeSet<_> = deck
                .lines()
                .filter(|l| !l.starts_with('.'))
                .flat_map(str::split_whitespace)
                .collect();
            for node in nodes(label != "split-L3", label != "control-L3") {
                assert!(tokens.contains(node), "missing saved node {node}");
            }
        }
    }
}
