//! D48's single, four-case filter experiment on the exact retained fixtures.
use super::*;

const CASES: [(&str, SolverOptions, f64); 4] = [
    (
        "grid-filters-audio-100000-1000000",
        convergence::BASELINE,
        1e6,
    ),
    (
        "grid-filters-audio-100000-2000000",
        convergence::BASELINE,
        2e6,
    ),
    ("filters-L3h-c100000-a1000000", convergence::L3H, 1e6),
    ("filters-L3q-c100000-a1000000", convergence::L3Q, 1e6),
];

fn replace_models(deck: &str) -> Result<String, String> {
    let names = ["Q2SC1623", "Q2SA812", "J2SK94"];
    let cards = [
        models::bjt(&ms20_circuit::devices::Q2SC1623),
        models::bjt(&ms20_circuit::devices::Q2SA812),
        models::jfet(&ms20_circuit::devices::J2SK94),
    ];
    let mut counts = [0; 3];
    let mut result = String::new();
    for line in deck.split_inclusive('\n') {
        if let Some(i) = names
            .iter()
            .position(|name| line.starts_with(&format!(".model {name} ")))
        {
            counts[i] += 1;
            result.push_str(&cards[i]);
        } else {
            result.push_str(line);
        }
    }
    if counts != [1; 3] {
        return Err("recorded deck must have exactly the three Korg35 model definitions".into());
    }
    Ok(result)
}

struct Fixture {
    label: &'static str,
    original: Value,
    deck: String,
    source: Value,
}

fn fixture(
    source: &Path,
    label: &'static str,
    solver: SolverOptions,
    audio: f64,
) -> Result<Fixture, String> {
    let original: Value = serde_json::from_str(
        &std::fs::read_to_string(source.join(label).join("run.json")).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    let id = &original["identity"];
    if original["group"] != "Filters"
        || original["status"] != "failed"
        || id["machine"] != power::machine()
        || id["ngspice"] != plugin_kit_spice::REFERENCE
        || id["duration_seconds"] != convergence::DURATION
        || id["solver"] != json!(solver)
        || id["replay"]["rate_hz"] != audio
        || id["replay"]["control_rate_hz"] != 100_000.0
        || !id["input_stage"].is_null()
    {
        return Err(format!("{label}: recorded fixture conditions changed"));
    }
    let work = source.join("cache").join(hash(id.to_string().as_bytes()));
    let retained: Value = serde_json::from_str(
        &std::fs::read_to_string(work.join("failed.json")).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    if retained != original {
        return Err("retained failure record differs from cache".into());
    }
    let executable =
        std::fs::read_to_string(work.join("circuit.cir")).map_err(|e| e.to_string())?;
    let (body, _) = executable
        .split_once(".control\n")
        .ok_or("missing recorded analysis")?;
    let input = &body[body.find("v_replay_").ok_or("missing recorded replay")?
        ..body.rfind(".save ").ok_or("missing saves")?];
    if json!(hash(body.as_bytes())) != id["netlist_sha256"]
        || json!(hash(input.as_bytes())) != id["input_sha256"]
    {
        return Err("recorded deck or replay hash mismatch".into());
    }
    let deck = replace_models(body)?;
    let source = json!({"record":source.join(label).join("run.json"),"identity":id,"executable_deck_sha256":hash(executable.as_bytes()),"log_sha256":hash(&std::fs::read(work.join("ngspice.log")).map_err(|e|e.to_string())?),"change":"Only Q2SC1623, Q2SA812 and J2SK94 model lines are replaced; all other fixture bytes and analysis settings are retained."});
    Ok(Fixture {
        label,
        original,
        deck,
        source,
    })
}

fn run_fixture(ng: &Ngspice, out: &Path, root: &Path, fixture: &Fixture) -> Result<Value, String> {
    let mut identity = fixture.original["identity"].clone();
    identity["netlist_sha256"] = json!(hash(fixture.deck.as_bytes()));
    let work = root.join(hash(identity.to_string().as_bytes()));
    std::fs::create_dir_all(&work).map_err(|e| e.to_string())?;
    let mut record = json!({"identity":identity,"group":"Filters","setup":fixture.original["setup"],"status":"running","cpu_limit_seconds":0,"source_fixture":fixture.source});
    let done = ["complete.json", "failed.json"]
        .into_iter()
        .map(|name| work.join(name))
        .find(|path| path.is_file());
    if let Some(path) = done {
        record = serde_json::from_str(&std::fs::read_to_string(path).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        if record["identity"] != identity
            || record["source_fixture"] != fixture.source
            || record["executable_deck_sha256"]
                != json!(hash(
                    &std::fs::read(work.join("circuit.cir")).map_err(|e| e.to_string())?
                ))
            || record["log_sha256"]
                != json!(hash(
                    &std::fs::read(work.join("ngspice.log")).map_err(|e| e.to_string())?
                ))
        {
            return Err("D48 cache identity, fixture, deck or log mismatch".into());
        }
    } else {
        let solver: SolverOptions =
            serde_json::from_value(identity["solver"].clone()).map_err(|e| e.to_string())?;
        note::write_json(&work.join("running.json"), &record)?;
        eprintln!(
            "D48 {} on {} in {}",
            fixture.label,
            power::machine(),
            work.display()
        );
        let start = Instant::now();
        // D48 explicitly shares the kit's slots on a busy machine. No CPU cap,
        // load-average wait, altered tolerances or private simulator invocation.
        let result = voice::run_deck_saved(
            ng,
            &fixture.deck,
            convergence::DURATION,
            solver.maximum_step_seconds,
            &work,
            0,
            &saved(Group::Filters),
        );
        record["wall_seconds"] = json!(start.elapsed().as_secs_f64());
        let log = std::fs::read_to_string(work.join("ngspice.log")).map_err(|e| e.to_string())?;
        record["statistics"] = note::statistics(&log);
        record["operating_point"] = json!(voice::validate_log(&log));
        record["executable_deck_sha256"] = json!(hash(
            &std::fs::read(work.join("circuit.cir")).map_err(|e| e.to_string())?
        ));
        record["log_sha256"] = json!(hash(log.as_bytes()));
        record["raw_sha256"] = json!(hash(
            &std::fs::read(work.join("plot0.raw")).map_err(|e| e.to_string())?
        ));
        match result {
            Ok(plot) => {
                record["time_steps"] = note::time_steps(&plot)?;
                record["rejected_step_fraction"] = json!(convergence::rejected_step_fraction(
                    &note::statistics(&log)
                )?);
                record["status"] = json!("complete");
            }
            Err(error) => {
                record["status"] = json!("failed");
                record["error"] = json!(error);
                record["collapse"] = json!(convergence::collapse_diagnostic(&log));
                if let Ok(plot) = read_plot(&work) {
                    record["partial_time_steps"] = json!(note::time_steps(&plot));
                }
            }
        }
        note::write_json(
            &work.join(if record["status"] == "complete" {
                "complete.json"
            } else {
                "failed.json"
            }),
            &record,
        )?;
    }
    let retained = out.join(fixture.label);
    std::fs::create_dir_all(&retained).map_err(|e| e.to_string())?;
    note::write_json(&retained.join("run.json"), &record)?;
    std::fs::copy(work.join("ngspice.log"), retained.join("ngspice.log"))
        .map_err(|e| e.to_string())?;
    Ok(record)
}

pub(super) fn execute(session: &mut Session) -> Result<(), String> {
    let source =
        PathBuf::from(std::env::var_os("MS20_KORG35_SOURCE_STUDY").ok_or(
            "MS20_KORG35_SOURCE_STUDY must name the original uniform study with its cache",
        )?);
    let fixtures: Vec<_> = CASES
        .into_iter()
        .map(|(label, solver, audio)| fixture(&source, label, solver, audio))
        .collect::<Result<_, _>>()?;
    for fixture in &fixtures {
        session.record["source_fixtures"][fixture.label] = fixture.source.clone();
    }
    session.record["residual_policy"] = json!(
        "D47 accepted by the owner on 2026-11-04; -55 dB for outputs containing VCOs, all other D40 targets unchanged."
    );
    session.record["experiment"] = json!(
        "D48 single four-case batch, with all fixtures verified before any run. No ladder follows any collapsed member."
    );
    session.checkpoint()?;
    let results = std::thread::scope(|scope| {
        let jobs: Vec<_> = fixtures
            .iter()
            .map(|fixture| {
                let ng = &session.ng;
                let out = &session.out;
                let root = &session.root;
                scope.spawn(move || run_fixture(ng, out, root, fixture))
            })
            .collect();
        jobs.into_iter()
            .map(|job| {
                job.join()
                    .map_err(|_| "D48 runner thread panicked".to_string())
                    .and_then(|r| r)
            })
            .collect::<Vec<_>>()
    });
    let mut pass = true;
    for (fixture, result) in fixtures.iter().zip(results) {
        match result {
            Ok(record) => {
                pass &= record["status"] == "complete";
                session.record["runs"][fixture.label] = json!({"record":record});
            }
            Err(error) => {
                pass = false;
                session.record["runs"][fixture.label] = json!({"error":error});
            }
        }
    }
    session.result("korg35-four-filter-cases", json!({"passes":pass}), pass)?;
    if !pass {
        return Err("D48: a member of the four-case filter experiment failed; stop without further diagnosis or ladder runs.".into());
    }
    continue_filters(session, &source, &fixtures[0])
}

fn continue_filters(session: &mut Session, source: &Path, fixture: &Fixture) -> Result<(), String> {
    let root = source.join("cache");
    let control = load_recorded(
        &session.ng,
        &source.join("fixed-control-input/run.json"),
        &root,
    )?;
    let setup: voice::Setup =
        serde_json::from_value(fixture.original["setup"].clone()).map_err(|e| e.to_string())?;
    for name in ["fixed-oscillator-input", "archived-L3-oscillator-input"] {
        let path = source.join(name).join("run.json");
        if !path.is_file() {
            continue;
        }
        let oscillator = load_recorded(&session.ng, &path, &root)?;
        let upstream = vec![control.clone(), oscillator];
        let deck = deck_with(
            Group::Filters,
            &setup,
            convergence::DURATION,
            convergence::BASELINE,
            &upstream,
            RunOptions {
                replay_hz: 1e6,
                control_replay_hz: Some(100_000.0),
                input_stage: None,
                cpu_limit_seconds: 0,
            },
        )?;
        if deck == fixture.deck {
            session.record["fixed_input_origin"] = json!(path);
            return qualify_group(session, Group::Filters, &setup, &upstream);
        }
    }
    Err("Recorded upstream sources do not reproduce the exact retest fixture; no continuation launched.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn korg35_replacement_changes_only_three_model_definitions() {
        let body = "title\n.model Q2SC1623 NPN (BF=200)\nR1 a b 10\n.model Q2SA812 PNP (BF=150)\n.model J2SK94 NJF (RD=0)\nv_replay_a a 0 PWL(0 1 1 2)\n.save v(a)\n";
        let result = replace_models(body).expect("replace");
        for line in body.lines().filter(|line| !line.starts_with(".model")) {
            assert!(result.lines().any(|found| found == line));
        }
        assert_eq!(result.matches(".model").count(), 3);
        assert!(result.contains(" RD=1e0 RS=1e0"));
        assert!(replace_models(&body.replace(".model Q2SA812 PNP (BF=150)\n", "")).is_err());
        assert!(replace_models(&format!("{body}.model J2SK94 NJF (RD=0)\n")).is_err());
    }
}
