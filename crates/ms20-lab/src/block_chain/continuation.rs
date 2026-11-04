//! Local input-stage checks and the uniform-replay continuation of D45.
use super::*;
use std::fs::OpenOptions;
mod korg35;

pub(super) fn pitch_stage(setup: &voice::Setup, section: Section) -> Result<Vec<Part>, String> {
    let ids: &[&str] = match section {
        Section::Vco1 => &[
            "VR2", "R29", "R203", "R201", "R202", "IC3", "Q6.a", "D5", "R28", "C5",
        ],
        Section::Vco2 => &[
            "VR5", "R42", "R205", "R204", "R206", "IC7", "Q7.a", "D6", "R45", "C8",
        ],
        _ => return Err("not a VCO input stage".into()),
    };
    let parts = selected(setup, section, ids)?;
    if parts.len() != ids.len() {
        return Err("missing pitch input-stage part".into());
    }
    Ok(parts)
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
struct ReplayRates {
    control_hz: f64,
    audio_hz: f64,
}
impl Default for ReplayRates {
    fn default() -> Self {
        Self {
            control_hz: CONTROL_REPLAY_HZ,
            audio_hz: AUDIO_REPLAY_HZ,
        }
    }
}
#[derive(Clone, Copy)]
enum CutKind {
    Control,
    Audio,
}
impl CutKind {
    fn id(self) -> &'static str {
        match self {
            Self::Control => "control",
            Self::Audio => "audio",
        }
    }
    fn rate(self, rates: ReplayRates) -> f64 {
        match self {
            Self::Control => rates.control_hz,
            Self::Audio => rates.audio_hz,
        }
    }
    fn double(self, mut rates: ReplayRates) -> ReplayRates {
        match self {
            Self::Control => rates.control_hz *= 2.,
            Self::Audio => rates.audio_hz *= 2.,
        }
        rates
    }
}

struct Session {
    ng: Ngspice,
    out: PathBuf,
    root: PathBuf,
    phase: String,
    record: Value,
}
impl Session {
    fn new(phase: &str, out: &Path) -> Result<Self, String> {
        std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
        let out = out.canonicalize().map_err(|e| e.to_string())?;
        std::fs::write(
            out.join(".gitignore"),
            "cache/\n*.raw\nngspice-*.sh\n*.lock\n",
        )
        .map_err(|e| e.to_string())?;
        let ng = Ngspice::find().map_err(|e| e.to_string())?;
        check_tool(&ng)?;
        let record = json!({"machine":power::machine(),"ngspice":ng.version,"phase":phase,"status":"running","runs":{},"results":{},"targets":{"period_ppm":58.,"envelope_time_percent":0.1,"harmonic_db":0.1,"vco_residual_db":VCO_RESIDUAL_TARGET_DB,"other_residual_db":OTHER_RESIDUAL_TARGET_DB},"residual_policy":"D47, provisional pending the owner: -55 dB only for outputs containing VCOs; all other D40 targets unchanged.","oscillator_reset_floor_db":-56.590509});
        Ok(Self {
            ng,
            root: out.join("cache"),
            out,
            phase: phase.into(),
            record,
        })
    }
    fn checkpoint(&self) -> Result<(), String> {
        note::write_json(&self.out.join(format!("{}.json", self.phase)), &self.record)
    }
    fn stop_state(&self, result: Option<(&str, bool)>) -> Result<(), String> {
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(self.out.join("experiments.lock"))
            .map_err(|e| e.to_string())?;
        lock.lock().map_err(|e| e.to_string())?;
        let path = self.out.join("experiments.json");
        let mut state = if path.exists() {
            serde_json::from_str::<Value>(
                &std::fs::read_to_string(&path).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?
        } else {
            json!({"consecutive_unexplained_failures":0,"events":[]})
        };
        if let Some((name, pass)) = result
            && !state["events"]
                .as_array()
                .ok_or("invalid experiment events")?
                .iter()
                .any(|event| {
                    if event["experiment"] == name
                        && (name.starts_with("run:")
                            || name.starts_with("comparison:")
                            || event["phase"] == self.phase)
                    {
                        return true;
                    }
                    // Preserve the ledger of drivers already in flight before
                    // run identities replaced phase-local failure labels.
                    if !name.starts_with("run:") {
                        return false;
                    }
                    let Some(phase) = event["phase"].as_str() else {
                        return false;
                    };
                    let Some(label) = event["experiment"].as_str() else {
                        return false;
                    };
                    std::fs::read_to_string(self.out.join(format!("{phase}.json")))
                        .ok()
                        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
                        .is_some_and(|record| {
                            let identity = &record["runs"][label]["failure"]["identity"];
                            identity.is_object()
                                && format!("run:{}", hash(identity.to_string().as_bytes())) == name
                        })
                })
        {
            let count = state["consecutive_unexplained_failures"]
                .as_u64()
                .ok_or("invalid experiment count")?;
            state["consecutive_unexplained_failures"] = json!(if pass { 0 } else { count + 1 });
            state["events"]
                .as_array_mut()
                .ok_or("invalid experiment events")?
                .push(json!({"phase":self.phase,"experiment":name,"passes":pass}));
            note::write_json(&path, &state)?;
        }
        if state["consecutive_unexplained_failures"]
            .as_u64()
            .ok_or("missing experiment count")?
            >= 3
        {
            return Err("Task stop rule: three experiments without an identified cause; no further simulation is launched.".into());
        }
        Ok(())
    }
    #[allow(clippy::too_many_arguments)]
    fn run(
        &mut self,
        label: &str,
        group: Group,
        setup: &voice::Setup,
        duration: f64,
        solver: SolverOptions,
        upstream: &[Run],
        rates: ReplayRates,
        stage: Option<InputStage>,
    ) -> Result<Run, String> {
        self.stop_state(None)?;
        // AGENTS requires continuous simulations to run as long as needed.
        // Zero keeps the caller's inherited limits; the kit still owns slots.
        let limit = 0;
        let has_audio = group
            .inputs()
            .iter()
            .chain(stage.into_iter().flat_map(|s| s.extra_inputs()))
            .any(|node| !Group::Control.outputs().contains(node));
        let has_inputs =
            !group.inputs().is_empty() || stage.is_some_and(|s| !s.extra_inputs().is_empty());
        let result = run_with(
            &self.ng,
            group,
            setup,
            duration,
            solver,
            upstream,
            &self.root,
            RunOptions {
                replay_hz: if !has_inputs {
                    LEGACY_REPLAY_HZ
                } else if has_audio {
                    rates.audio_hz
                } else {
                    rates.control_hz
                },
                control_replay_hz: has_audio.then_some(rates.control_hz),
                input_stage: stage,
                cpu_limit_seconds: limit,
            },
        );
        match result {
            Ok(run) => {
                retain(&self.out, label, &run)?;
                self.record["runs"][label] = json!({"record":run.record,"start_guard":readiness(group,&run.plot,setup.key_on_seconds)});
                self.checkpoint()?;
                Ok(run)
            }
            Err(error) => {
                let failure = retain_failure(&self.out, &self.root, label, &error)?;
                // Several dependent phases can inspect one failed source cache.
                // That is one physics experiment, irrespective of its consumers.
                let experiment = if failure["identity"].is_object() {
                    format!("run:{}", hash(failure["identity"].to_string().as_bytes()))
                } else {
                    label.into()
                };
                self.record["runs"][label] = json!({"error":error,"failure":failure});
                self.checkpoint()?;
                self.stop_state(Some((&experiment, false)))?;
                Err(error)
            }
        }
    }
    fn result(&mut self, label: &str, value: Value, pass: bool) -> Result<(), String> {
        let experiment = format!("comparison:{label}:{}", hash(value.to_string().as_bytes()));
        self.record["results"][label] = value;
        self.checkpoint()?;
        self.stop_state(Some((&experiment, pass)))
    }
}

/// Project the two pitch-control errors through the circuit's sensitivity,
/// rather than approving a DC pitch cut with an unrelated envelope measure.
pub fn pitch_cut_comparison(
    model: &Plot,
    actual: &Plot,
    start: f64,
    end: f64,
) -> Result<Value, String> {
    if !start.is_finite() || !end.is_finite() || start < 0. || end <= start {
        return Err("invalid pitch-cut window".into());
    }
    audio::validate_with_step(model, end, end)?;
    audio::validate_with_step(actual, end, end)?;
    let mut cv_ppm: f64 = 0.;
    let mut exponential_ppm: f64 = 0.;
    let mut cv_delta: f64 = 0.;
    let mut exp_delta: f64 = 0.;
    let thermal_voltage = 1.380649e-23 * (273.15 + 25.) / 1.602176634e-19;
    let points = ((end - start) / 2e-6).ceil() as usize;
    if !(4..=10_000_000).contains(&points) {
        return Err("invalid pitch-cut sample count".into());
    }
    for k in 0..=points {
        let t = start + (end - start) * k as f64 / points as f64;
        let a = measurements::voltage_at(actual, "vco1_cv", t)?;
        let b = measurements::voltage_at(model, "vco1_cv", t)?;
        if a <= 0. || b <= 0. {
            return Err("pitch projection requires positive CV current".into());
        }
        let period_ppm = 1e6 * (a / b - 1.).abs();
        if !period_ppm.is_finite() {
            return Err("CV period projection overflow".into());
        }
        cv_ppm = cv_ppm.max(period_ppm);
        cv_delta = cv_delta.max((a - b).abs());
        let a = measurements::voltage_at(actual, "exp_control", t)?;
        let b = measurements::voltage_at(model, "exp_control", t)?;
        let delta = (a - b).abs();
        let ppm = 1e6 * (delta / thermal_voltage).exp_m1();
        if !ppm.is_finite() {
            return Err("exponential pitch projection overflow".into());
        }
        exponential_ppm = exponential_ppm.max(ppm);
        exp_delta = exp_delta.max(delta);
    }
    Ok(
        json!({"window_seconds":[start,end],"method":"maximum 2 us-grid voltage difference projected through reciprocal CV-current period and exp(abs(delta V) / thermal voltage)","vco1_cv_equivalent_period_ppm":cv_ppm,"exp_control_equivalent_period_ppm":exponential_ppm,"cv_maximum_difference_volts":cv_delta,"exp_maximum_difference_volts":exp_delta,"thermal_voltage_volts":thermal_voltage,"passes":cv_ppm<=58. && exponential_ppm<=58.}),
    )
}

pub fn envelope_cut_comparison(
    model: &Plot,
    actual: &Plot,
    node: &str,
    setup: &voice::Setup,
) -> Result<Value, String> {
    let on = setup.key_on_seconds;
    let off = on + setup.key_duration_seconds;
    let a = convergence::generator_envelope(actual, node, on, off)?;
    let b = convergence::generator_envelope(model, node, on, off)?;
    let mut errors = Vec::new();
    let mut pass = true;
    for (i, key) in TIMES.iter().enumerate() {
        match (a[*key].as_f64(), b[*key].as_f64()) {
            (Some(a), Some(b)) => {
                let error = relative(a, b, 100.)?;
                pass &= error <= 0.1;
                errors.push(json!(error));
            }
            (None, None) if i == 1 && a[*key].is_null() && b[*key].is_null() => {
                errors.push(Value::Null)
            }
            _ => return Err("missing or mismatched local envelope time".into()),
        }
    }
    Ok(json!({"node":node,"actual":a,"model":b,"time_errors_percent":errors,"passes":pass}))
}

fn modulation_comparison(model: &Run, actual: &Run, duration: f64) -> Result<Value, String> {
    let start = 0.3;
    let end = duration - 0.2;
    let period = |run: &Run| -> Result<f64, String> {
        let reading = measurements::ramp_pitch(&run.plot, "to_vcf", start, end)?;
        let hz = reading["frequency_hz"]
            .as_f64()
            .ok_or("missing modulation period")?;
        if !hz.is_finite() || hz <= 0. {
            return Err("invalid modulation period".into());
        }
        Ok(1. / hz)
    };
    let a = period(actual)?;
    let b = period(model)?;
    let samples = |run: &Run| audio::from_plot_with_step(&run.plot, "to_vcf", duration, 2e-6);
    let ar = samples(actual)?;
    let br = samples(model)?;
    let ah = convergence::harmonics(&ar, start, 1. / a)?;
    let bh = convergence::harmonics(&br, start, 1. / b)?;
    let errors = (0..10).map(|i| (ah[i] - bh[i]).abs()).collect::<Vec<_>>();
    if errors.iter().any(|v| !v.is_finite()) {
        return Err("nonfinite modulation harmonics".into());
    }
    let residual = convergence::aligned_residual(&ar, &br, start, end, a, b)?;
    let ppm = relative(a, b, 1e6)?;
    Ok(
        json!({"node":"to_vcf","actual_period_seconds":a,"model_period_seconds":b,"period_error_ppm":ppm,"harmonic_errors_db":errors,"residual_db":residual.0,"period_scale":residual.1,"phase_offset_seconds":residual.2,"passes":ppm<=58. && errors.iter().all(|e|*e<=0.1) && residual.0<=OTHER_RESIDUAL_TARGET_DB}),
    )
}

fn local_control(session: &mut Session) -> Result<(), String> {
    let setup = Case::SingleVco.setup();
    let model = session.run(
        "pitch-model",
        Group::Control,
        &setup,
        convergence::DURATION,
        RUNGS[1].options,
        &[],
        ReplayRates::default(),
        None,
    )?;
    let actual = session.run(
        "pitch-actual",
        Group::Control,
        &setup,
        convergence::DURATION,
        RUNGS[1].options,
        &[],
        ReplayRates::default(),
        Some(InputStage::Pitch),
    )?;
    let compared = pitch_cut_comparison(
        &model.plot,
        &actual.plot,
        setup.key_on_seconds + 0.06,
        setup.key_on_seconds + setup.key_duration_seconds - 0.005,
    )?;
    let pass = compared["passes"].as_bool().ok_or("pitch cut pass")?;
    session.result("pitch-inputs", compared, pass)?;
    local_filter_control(session)
}

fn local_filter_control(session: &mut Session) -> Result<(), String> {
    let setup = Case::SingleVco.setup();
    let duration = 2.5;
    let model = session.run(
        "filter-control-model",
        Group::Control,
        &setup,
        duration,
        RUNGS[1].options,
        &[],
        ReplayRates::default(),
        None,
    )?;
    let actual = session.run(
        "filter-control-actual",
        Group::Control,
        &setup,
        duration,
        RUNGS[1].options,
        &[],
        ReplayRates::default(),
        Some(InputStage::FilterControl),
    )?;
    let envelope = envelope_cut_comparison(&model.plot, &actual.plot, "eg2_vcf", &setup)?;
    let modulation = modulation_comparison(&model, &actual, duration)?;
    let pass = envelope["passes"] == true && modulation["passes"] == true;
    session.result(
        "filter-control-inputs",
        json!({"envelope":envelope,"modulation":modulation,"passes":pass}),
        pass,
    )
}

fn measured(run: &Run, setup: &voice::Setup, driving: Option<f64>) -> Result<Measured, String> {
    let duration = run.record["identity"]["duration_seconds"]
        .as_f64()
        .ok_or("run duration")?;
    let step = run.record["identity"]["solver"]["maximum_step_seconds"]
        .as_f64()
        .ok_or("run step")?;
    measure(run.group, &run.plot, setup, duration, step, driving)
}

#[allow(clippy::too_many_arguments)]
fn grid_pair(
    session: &mut Session,
    prefix: &str,
    group: Group,
    setup: &voice::Setup,
    solver: SolverOptions,
    upstream: &[Run],
    driving: Option<f64>,
    mut rates: ReplayRates,
    kind: CutKind,
) -> Result<(ReplayRates, Run), String> {
    loop {
        let doubled = kind.double(rates);
        let label = |r: ReplayRates| {
            format!(
                "{prefix}-{}-{}-{:.0}-{:.0}",
                group.id(),
                kind.id(),
                r.control_hz,
                r.audio_hz
            )
        };
        let coarse = session.run(
            &label(rates),
            group,
            setup,
            convergence::DURATION,
            solver,
            upstream,
            rates,
            None,
        );
        let fine = session.run(
            &label(doubled),
            group,
            setup,
            convergence::DURATION,
            solver,
            upstream,
            doubled,
            None,
        );
        session.stop_state(None)?;
        session.record["proposed_replay_rates_hz"] = json!(rates);
        let (coarse, fine) = match (coarse, fine) {
            (Ok(coarse), Ok(fine)) => (coarse, fine),
            (Err(error), Ok(fine)) => {
                readiness(group, &fine.plot, setup.key_on_seconds)?;
                session.record["results"][format!(
                    "{prefix}-{}-{}-{:.0}-incomplete-pair",
                    group.id(),
                    kind.id(),
                    kind.rate(rates)
                )] = json!({"passes":false,"coarse_error":error,"fine_identity":fine.record["identity"],"rates_hz":rates,"double_rates_hz":doubled,"solver":solver,"comparison_available":false});
                session.checkpoint()?;
                // The coarse source cannot pass a finite/full-trace check.
                // Prove the next octave against its own double rate.
                rates = doubled;
                continue;
            }
            (coarse, Err(error)) => {
                session.record["results"][format!(
                    "{prefix}-{}-{}-{:.0}-incomplete-pair",
                    group.id(),
                    kind.id(),
                    kind.rate(rates)
                )] = json!({"passes":false,"coarse_error":coarse.err(),"fine_error":error,"rates_hz":rates,"double_rates_hz":doubled,"solver":solver,"comparison_available":false});
                session.checkpoint()?;
                return Err("Receiving grid pair is incomplete; retained numerical failures do not approve a grid.".into());
            }
        };
        readiness(group, &fine.plot, setup.key_on_seconds)?;
        readiness(group, &coarse.plot, setup.key_on_seconds)?;
        let comparison = compare(
            &measured(&fine, setup, driving)?,
            &measured(&coarse, setup, driving)?,
            group,
            setup,
        )?;
        let pass = comparison.reference_pass;
        let name = format!(
            "{prefix}-{}-{}-{:.0}-against-double",
            group.id(),
            kind.id(),
            kind.rate(rates)
        );
        let value = json!({"comparison":comparison,"passes":pass,"rates_hz":rates,"double_rates_hz":doubled,"solver":solver,"identified_variable":format!("{} replay interval averaging",kind.id()),"coarse_identity":coarse.record["identity"],"fine_identity":fine.record["identity"]});
        session.result(&name, value, pass)?;
        if pass {
            return Ok((rates, coarse));
        }
        // The lead prescribes one octave finer for this cut only. Merely
        // changing the grid does not establish the cause of a residual miss;
        // unresolved misses still count toward the shared stop rule.
        eprintln!(
            "{} {} replay misses D40 at {} Hz; refine that cut to {} Hz",
            group.id(),
            kind.id(),
            kind.rate(rates),
            kind.rate(doubled)
        );
        rates = doubled;
    }
}
#[allow(clippy::too_many_arguments)]
fn grid_walk(
    session: &mut Session,
    prefix: &str,
    group: Group,
    setup: &voice::Setup,
    solver: SolverOptions,
    upstream: &[Run],
    driving: Option<f64>,
    rates: ReplayRates,
) -> Result<(ReplayRates, Run), String> {
    if group == Group::Oscillators {
        return grid_pair(
            session,
            prefix,
            group,
            setup,
            solver,
            upstream,
            driving,
            rates,
            CutKind::Control,
        );
    }
    let (rates, _) = grid_pair(
        session,
        prefix,
        group,
        setup,
        solver,
        upstream,
        driving,
        rates,
        CutKind::Audio,
    )?;
    grid_pair(
        session,
        prefix,
        group,
        setup,
        solver,
        upstream,
        driving,
        rates,
        CutKind::Control,
    )
}

fn inputs(session: &mut Session) -> Result<(), String> {
    let setup = Case::SingleVco.setup();
    let control = session.run(
        "input-control",
        Group::Control,
        &setup,
        convergence::DURATION,
        RUNGS[0].options,
        &[],
        ReplayRates::default(),
        None,
    )?;
    readiness(Group::Control, &control.plot, setup.key_on_seconds)?;
    let (rate, _) = grid_walk(
        session,
        "grid",
        Group::Oscillators,
        &setup,
        RUNGS[1].options,
        &[control],
        None,
        ReplayRates::default(),
    )?;
    session.record["replay_rates_hz"] = json!(rate);
    session.record["solver"] = json!(RUNGS[1].options);
    session.checkpoint()
}

fn phase_record(session: &Session, name: &str) -> Result<Value, String> {
    serde_json::from_str(
        &std::fs::read_to_string(session.out.join(format!("{name}.json")))
            .map_err(|e| format!("missing {name} phase: {e}"))?,
    )
    .map_err(|e| e.to_string())
}
fn load_inputs(session: &mut Session) -> Result<Vec<Run>, String> {
    let inputs = phase_record(session, "inputs")?;
    let rate: ReplayRates = serde_json::from_value(inputs["replay_rates_hz"].clone())
        .map_err(|_| "missing proved input replay rates")?;
    let setup = Case::SingleVco.setup();
    let control = session.run(
        "fixed-control-input",
        Group::Control,
        &setup,
        convergence::DURATION,
        RUNGS[0].options,
        &[],
        ReplayRates::default(),
        None,
    )?;
    let oscillator = session.run(
        "fixed-oscillator-input",
        Group::Oscillators,
        &setup,
        convergence::DURATION,
        RUNGS[1].options,
        std::slice::from_ref(&control),
        rate,
        None,
    )?;
    readiness(Group::Control, &control.plot, setup.key_on_seconds)?;
    readiness(Group::Oscillators, &oscillator.plot, setup.key_on_seconds)?;
    session.record["fixed_input_replay_rates_hz"] = json!(rate);
    session.record["fixed_input_grid_proved"] = json!(inputs["status"] == "complete");
    session.checkpoint()?;
    Ok(vec![control, oscillator])
}

fn load_filter_inputs(session: &mut Session) -> Result<Vec<Run>, String> {
    let inputs = phase_record(session, "inputs")?;
    if inputs["status"] != "complete" {
        return Err("receiving studies require the proved control-to-oscillator input grid".into());
    }
    let runs = load_inputs(session)?;
    session.record["fixed_input_origin"] = json!(
        "Corrected control model and oscillator trace at the proved control replay grid, held fixed for the receiving grid and solver comparisons."
    );
    session.checkpoint()?;
    Ok(runs)
}

#[derive(Clone, Copy)]
struct Choice {
    reference: Option<SolverOptions>,
    preview: Option<SolverOptions>,
}
fn solver_ladder(
    session: &mut Session,
    group: Group,
    setup: &voice::Setup,
    upstream: &[Run],
    driving: f64,
    rate: ReplayRates,
) -> Result<Choice, String> {
    let mut values = Vec::new();
    let mut guards = Vec::new();
    let mut entries = json!({});
    let baseline = session.run(
        &format!(
            "{}-L3e-c{:.0}-a{:.0}",
            group.id(),
            rate.control_hz,
            rate.audio_hz
        ),
        group,
        setup,
        convergence::DURATION,
        convergence::BASELINE,
        upstream,
        rate,
        None,
    );
    session.stop_state(None)?;
    let baseline_guard = baseline
        .as_ref()
        .is_ok_and(|run| readiness(group, &run.plot, setup.key_on_seconds).is_ok());
    let baseline_identity = baseline
        .as_ref()
        .map(|run| run.record["identity"].clone())
        .ok();
    let baseline_measured = baseline.and_then(|run| {
        entries["L3e"] =
            json!({"run":run.record,"start_guard":readiness(group,&run.plot,setup.key_on_seconds)});
        measured(&run, setup, Some(driving))
    });
    if let Err(error) = &baseline_measured {
        entries["L3e"] = json!({"error":error});
    }
    for (index, rung) in RUNGS.into_iter().enumerate() {
        if index == 4 {
            guards.push(baseline_guard);
            values.push(baseline_measured.clone());
            continue;
        }
        match session.run(
            &format!(
                "{}-{}-c{:.0}-a{:.0}",
                group.id(),
                rung.label,
                rate.control_hz,
                rate.audio_hz
            ),
            group,
            setup,
            convergence::DURATION,
            rung.options,
            upstream,
            rate,
            None,
        ) {
            Ok(run) => {
                let guard = readiness(group, &run.plot, setup.key_on_seconds);
                let measured = measured(&run, setup, Some(driving));
                entries[rung.label] = json!({"run":run.record,"start_guard":guard,"measures":measured.as_ref().map(|v|&v.values)});
                guards.push(guard.is_ok());
                values.push(measured);
            }
            Err(error) => {
                entries[rung.label] = json!({"error":error});
                guards.push(false);
                values.push(Err(error));
                session.stop_state(None)?;
            }
        }
        if index < 4
            && let (Ok(reference), Some(Ok(candidate))) = (&baseline_measured, values.last())
        {
            let comparison = compare(reference, candidate, group, setup)?;
            let pass = comparison.reference_pass && baseline_guard && guards[index];
            entries[rung.label]["comparison_to_L3e"] = json!({"Ok":comparison});
            session.result(&format!("{}-{}-ladder-c{:.0}-a{:.0}",group.id(),rung.label,rate.control_hz,rate.audio_hz),json!({"comparison":comparison,"passes":pass,"baseline_identity":baseline_identity,"candidate_identity":entries[rung.label]["run"]["identity"]}),pass)?;
        }
        session.record["rungs"] = entries.clone();
        session.checkpoint()?;
    }
    let mut choice = Choice {
        reference: None,
        preview: None,
    };
    for (index, rung) in RUNGS.iter().enumerate() {
        let compared = values[4].as_ref().map_err(Clone::clone).and_then(|a| {
            values[index]
                .as_ref()
                .map_err(Clone::clone)
                .and_then(|b| compare(a, b, group, setup))
        });
        entries[rung.label]["comparison_to_L3e"] = json!(compared);
        if index < 4
            && guards[index]
            && let Ok(comparison) = compared
        {
            if choice.preview.is_none() && comparison.preview_pass {
                choice.preview = Some(rung.options);
            }
            if choice.reference.is_none() && comparison.reference_pass {
                let half = session.run(
                    &format!(
                        "{}-{}-half-c{:.0}-a{:.0}",
                        group.id(),
                        rung.label,
                        rate.control_hz,
                        rate.audio_hz
                    ),
                    group,
                    setup,
                    convergence::DURATION,
                    rung.options.half_step(),
                    upstream,
                    rate,
                    None,
                );
                let proof = half.and_then(|run| {
                    readiness(group, &run.plot, setup.key_on_seconds)?;
                    let measured = measured(&run, setup, Some(driving))?;
                    compare(
                        values[index].as_ref().map_err(Clone::clone)?,
                        &measured,
                        group,
                        setup,
                    )
                });
                entries[rung.label]["half_step_proof"] = json!(proof);
                if proof.as_ref().is_ok_and(|p| p.reference_pass) {
                    choice.reference = Some(rung.options);
                }
            }
        }
        session.record["rungs"] = entries.clone();
        session.checkpoint()?;
    }
    session.record["reference_options"] = json!(choice.reference);
    session.record["preview_options"] = json!(choice.preview);
    session.checkpoint()?;
    Ok(choice)
}

fn prove_chosen_grid(
    session: &mut Session,
    group: Group,
    setup: &voice::Setup,
    solver: SolverOptions,
    upstream: &[Run],
    driving: f64,
    rates: ReplayRates,
) -> Result<ReplayRates, String> {
    let (proved, _) = grid_walk(
        session,
        "chosen",
        group,
        setup,
        solver,
        upstream,
        Some(driving),
        rates,
    )?;
    session.record["results"][format!("{}-chosen-grid-proof", group.id())] = json!({"solver":solver,"rates_hz":proved,"passes":true,"method":"Each cut against twice its own rate, holding the other cut fixed."});
    session.checkpoint()?;
    Ok(proved)
}

fn group_phase(session: &mut Session, group: Group) -> Result<(), String> {
    let setup = Case::SingleVco.setup();
    let mut upstream = load_filter_inputs(session)?;
    if group == Group::Output {
        let filters = phase_record(session, "filters")?;
        let solver = chosen_solver(&filters)?;
        let rate: ReplayRates = serde_json::from_value(filters["replay_rates_hz"].clone())
            .map_err(|_| "missing filter replay rates")?;
        let filter = session.run(
            "fixed-filter-input",
            Group::Filters,
            &setup,
            convergence::DURATION,
            solver,
            &upstream,
            rate,
            None,
        )?;
        upstream.push(filter);
    }
    qualify_group(session, group, &setup, &upstream)
}

fn qualify_group(
    session: &mut Session,
    group: Group,
    setup: &voice::Setup,
    upstream: &[Run],
) -> Result<(), String> {
    let driving = frequency(&upstream[1].plot, setup, "vco1_ramp")?;
    let preliminary = grid_walk(
        session,
        "grid",
        group,
        setup,
        convergence::BASELINE,
        upstream,
        Some(driving),
        ReplayRates::default(),
    );
    let mut rate = match preliminary {
        Ok((rate, _)) => rate,
        Err(error) => {
            session.record["preliminary_grid_error"] = json!(error);
            session.checkpoint()?;
            session.stop_state(None)?;
            serde_json::from_value(session.record["proposed_replay_rates_hz"].clone())
                .unwrap_or_default()
        }
    };
    loop {
        let choice = solver_ladder(session, group, setup, upstream, driving, rate)?;
        session.record["replay_rates_hz"] = json!(rate);
        let solver = choice
            .reference
            .or(choice.preview)
            .ok_or("no group setting or preview qualifies")?;
        let proved = prove_chosen_grid(session, group, setup, solver, upstream, driving, rate)?;
        if proved == rate {
            session.record["chosen_grid_proved"] = json!(true);
            session.checkpoint()?;
            return Ok(());
        }
        // A refined cut changes the source, so its solver ladder is proved
        // again with that exact source rather than promoting the old ladder.
        let previous = json!({"rates_hz":rate,"rungs":session.record["rungs"],"reference_options":session.record["reference_options"],"preview_options":session.record["preview_options"]});
        if !session.record["ladder_history"].is_array() {
            session.record["ladder_history"] = json!([]);
        }
        session.record["ladder_history"]
            .as_array_mut()
            .ok_or("invalid ladder history")?
            .push(previous);
        rate = proved;
    }
}

fn chosen_solver(record: &Value) -> Result<SolverOptions, String> {
    let setting = if record["reference_options"].is_null() {
        &record["preview_options"]
    } else {
        &record["reference_options"]
    };
    serde_json::from_value(setting.clone())
        .map_err(|_| "group reference or preview setting unavailable".into())
}

fn local_mixer(session: &mut Session) -> Result<(), String> {
    let setup = Case::SingleVco.setup();
    let upstream = load_inputs(session)?;
    let inputs = phase_record(session, "inputs")?;
    let rate: ReplayRates = serde_json::from_value(inputs["replay_rates_hz"].clone())
        .map_err(|_| "missing proved input replay rates")?;
    // L3 is the oscillator group's chosen tight setting; its separate
    // reset floor is provisionally accepted by D47, independent of load cost.
    let oscillator_solver = RUNGS[1].options;
    let model = session.run(
        "mixed-model",
        Group::Oscillators,
        &setup,
        convergence::DURATION,
        oscillator_solver,
        &upstream[..1],
        rate,
        None,
    )?;
    let actual = session.run(
        "mixed-actual",
        Group::Oscillators,
        &setup,
        convergence::DURATION,
        oscillator_solver,
        &upstream[..1],
        rate,
        Some(InputStage::Mixer),
    )?;
    let compared = compare(
        &measured(&actual, &setup, None)?,
        &measured(&model, &setup, None)?,
        Group::Oscillators,
        &setup,
    )?;
    let pass = compared.reference_pass
        && readiness(Group::Oscillators, &actual.plot, setup.key_on_seconds).is_ok()
        && readiness(Group::Oscillators, &model.plot, setup.key_on_seconds).is_ok();
    session.result(
        "mixed-load",
        json!({"comparison":compared,"passes":pass,"model_identity":model.record["identity"],"actual_identity":actual.record["identity"]}),
        pass,
    )?;
    Ok(())
}

fn local_signal(session: &mut Session) -> Result<(), String> {
    let setup = Case::SingleVco.setup();
    let upstream = load_inputs(session)?;
    let filters = phase_record(session, "filters")?;
    let filter_rate: ReplayRates = serde_json::from_value(filters["replay_rates_hz"].clone())
        .map_err(|_| "missing filter grids")?;
    let driving = frequency(&upstream[1].plot, &setup, "vco1_ramp")?;
    let model = session.run(
        "lp-out-model",
        Group::Filters,
        &setup,
        convergence::DURATION,
        convergence::BASELINE,
        &upstream,
        filter_rate,
        None,
    )?;
    let actual = session.run(
        "lp-out-actual",
        Group::Filters,
        &setup,
        convergence::DURATION,
        convergence::BASELINE,
        &upstream,
        filter_rate,
        Some(InputStage::VcaSignal),
    )?;
    let compared = compare(
        &measured(&actual, &setup, Some(driving))?,
        &measured(&model, &setup, Some(driving))?,
        Group::Filters,
        &setup,
    )?;
    let pass = compared.reference_pass;
    session.result(
        "lp-out-load",
        json!({"comparison":compared,"passes":pass,"model_identity":model.record["identity"],"actual_identity":actual.record["identity"]}),
        pass,
    )?;
    Ok(())
}

fn local_vca_envelope(session: &mut Session) -> Result<(), String> {
    let setup = Case::SingleVco.setup();
    let mut upstream = load_inputs(session)?;
    let filters = phase_record(session, "filters")?;
    let filter_rate: ReplayRates = serde_json::from_value(filters["replay_rates_hz"].clone())
        .map_err(|_| "missing filter grids")?;
    let model = session.run(
        "lp-out-model",
        Group::Filters,
        &setup,
        convergence::DURATION,
        convergence::BASELINE,
        &upstream,
        filter_rate,
        None,
    )?;
    upstream.push(model);
    let model = session.run(
        "eg2-vca-model",
        Group::Control,
        &setup,
        convergence::DURATION,
        convergence::BASELINE,
        &[],
        ReplayRates::default(),
        None,
    )?;
    let actual = session.run(
        "eg2-vca-actual",
        Group::Control,
        &setup,
        convergence::DURATION,
        convergence::BASELINE,
        &upstream,
        filter_rate,
        Some(InputStage::VcaControl),
    )?;
    let mut compared = envelope_cut_comparison(&model.plot, &actual.plot, "eg2_vca", &setup)?;
    compared["model_identity"] = model.record["identity"].clone();
    compared["actual_identity"] = actual.record["identity"].clone();
    let pass = compared["passes"] == true;
    session.result("eg2-vca-load", compared, pass)
}

fn local_audio(session: &mut Session) -> Result<(), String> {
    type LocalCheck = fn(&mut Session) -> Result<(), String>;
    let checks: [(&str, LocalCheck); 3] = [
        ("mixed", local_mixer),
        ("lp_out", local_signal),
        ("eg2_vca", local_vca_envelope),
    ];
    let mut errors = Vec::new();
    for (name, check) in checks {
        session.stop_state(None)?;
        if let Err(error) = check(session) {
            session.record["local_check_errors"][name] = json!(error);
            session.checkpoint()?;
            errors.push(format!("{name}: {error}"));
            session.stop_state(None)?;
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "Local checks retained with gaps: {}",
            errors.join("; ")
        ))
    }
}

fn control_proof(session: &mut Session) -> Result<(), String> {
    let setup = Case::SingleVco.setup();
    let candidate = session.run(
        "control-L1",
        Group::Control,
        &setup,
        convergence::DURATION,
        RUNGS[0].options,
        &[],
        ReplayRates::default(),
        None,
    )?;
    let finest = session.run(
        "control-L3e",
        Group::Control,
        &setup,
        convergence::DURATION,
        convergence::BASELINE,
        &[],
        ReplayRates::default(),
        None,
    )?;
    let half = session.run(
        "control-L1-half",
        Group::Control,
        &setup,
        convergence::DURATION,
        RUNGS[0].options.half_step(),
        &[],
        ReplayRates::default(),
        None,
    )?;
    let a = measured(&candidate, &setup, None)?;
    let baseline = compare(
        &measured(&finest, &setup, None)?,
        &a,
        Group::Control,
        &setup,
    )?;
    let proof = compare(&measured(&half, &setup, None)?, &a, Group::Control, &setup)?;
    let pass = baseline.reference_pass
        && proof.reference_pass
        && readiness(Group::Control, &candidate.plot, setup.key_on_seconds).is_ok()
        && readiness(Group::Control, &half.plot, setup.key_on_seconds).is_ok();
    session.result(
        "updated-control-timing",
        json!({"against_L3e":baseline,"half_step_proof":proof,"passes":pass}),
        pass,
    )
}

fn default_note_setup() -> (voice::Setup, f64) {
    let mut setup = Case::Plain.setup();
    setup.key_duration_seconds = 0.5;
    let duration = setup.key_on_seconds + setup.key_duration_seconds + 1.;
    (setup, duration)
}

fn note_control(session: &mut Session) -> Result<(), String> {
    let (setup, duration) = default_note_setup();
    session.record["setup"] = json!(setup);
    session.record["duration_seconds"] = json!(duration);
    session.record["classification"] = json!(
        "Control prefix of the prescribed default chain note; reused by the complete note phase."
    );
    session.checkpoint()?;
    let run = session.run(
        "note-control",
        Group::Control,
        &setup,
        duration,
        RUNGS[0].options,
        &[],
        ReplayRates::default(),
        None,
    )?;
    readiness(Group::Control, &run.plot, setup.key_on_seconds)?;
    Ok(())
}

fn note_phase(session: &mut Session) -> Result<(), String> {
    let inputs = phase_record(session, "inputs")?;
    let filters = phase_record(session, "filters")?;
    let output = phase_record(session, "output")?;
    if inputs["status"] != "complete"
        || filters["chosen_grid_proved"] != true
        || output["chosen_grid_proved"] != true
    {
        return Err("note requires the receiving groups' proved replay grids".into());
    }
    let rates = [
        ReplayRates::default(),
        serde_json::from_value(inputs["replay_rates_hz"].clone()).map_err(|_| "oscillator grid")?,
        serde_json::from_value(filters["replay_rates_hz"].clone()).map_err(|_| "filter grids")?,
        serde_json::from_value(output["replay_rates_hz"].clone()).map_err(|_| "output grids")?,
    ];
    let options = [
        RUNGS[0].options,
        RUNGS[1].options,
        chosen_solver(&filters)?,
        chosen_solver(&output)?,
    ];
    let (setup, duration) = default_note_setup();
    session.record["setup"] = json!(setup);
    session.record["duration_seconds"] = json!(duration);
    session.record["group_solvers"] = json!(options);
    session.record["group_reference_qualified"] = json!([
        true,
        false,
        filters["reference_options"].is_object(),
        output["reference_options"].is_object()
    ]);
    session.record["receiving_grid_rates_hz"] = json!(rates);
    session.record["validated_reference"] = json!(false);
    session.record["classification"] = json!(
        "Default chain note under provisional D47, with all solver and local-cut qualifications disclosed; not an owner-approved reference."
    );
    for phase in [
        "local-control",
        "local-filter-control",
        "local-audio",
        "control-proof",
    ] {
        session.record["local_checks"][phase] = phase_record(session, phase)
            .unwrap_or_else(|e| json!({"status":"unavailable","error":e}));
    }
    session.checkpoint()?;
    let mut runs = Vec::new();
    for (index, group) in Group::ALL.into_iter().enumerate() {
        let run = session.run(
            &format!("note-{}", group.id()),
            group,
            &setup,
            duration,
            options[index],
            &runs,
            rates[index],
            None,
        )?;
        readiness(group, &run.plot, setup.key_on_seconds)?;
        runs.push(run);
    }
    let hz = frequency(&runs[1].plot, &setup, "vco1_ramp")?;
    let samples = audio::from_plot_with_step(
        &runs[3].plot,
        "signal_output",
        duration,
        options[3].maximum_step_seconds,
    )?;
    let envelope = measurements::envelope(
        &samples,
        hz,
        setup.key_on_seconds,
        setup.key_on_seconds + setup.key_duration_seconds,
    )?;
    let end = envelope["export_end_seconds"]
        .as_f64()
        .unwrap_or(duration)
        .min(duration);
    let frames = (end * f64::from(audio::RATE)).ceil() as usize;
    let samples = &samples[..frames.min(samples.len())];
    let (mut listen, dc) = audio::remove_dc(samples)?;
    let fade = (0.005 * f64::from(audio::RATE)) as usize;
    let length = listen.len();
    for (index, sample) in listen.iter_mut().enumerate() {
        *sample *= (index as f64 / fade as f64)
            .min((length - 1 - index) as f64 / fade as f64)
            .min(1.) as f32;
    }
    audio::write_wav(&session.out.join("voice.wav"), samples)?;
    audio::write_wav(&session.out.join("voice-listen.wav"), &listen)?;
    session.record["audio"] = json!({"sample_rate_hz":audio::RATE,"sample_type":"32-bit IEEE float","volts_per_sample_unit":1,"normalisation":false,"full_release_trace_seconds":1.,"envelope":envelope,"exported_duration_seconds":samples.len() as f64/f64::from(audio::RATE),"dc_removed_volts":dc,"listening_fade_seconds":0.005,"voltage_wav_sha256":hash(&std::fs::read(session.out.join("voice.wav")).map_err(|e|e.to_string())?),"listening_wav_sha256":hash(&std::fs::read(session.out.join("voice-listen.wav")).map_err(|e|e.to_string())?)});
    session.checkpoint()
}

pub fn execute(phase: &str, out: &Path) -> Result<(), String> {
    let mut session = Session::new(phase, out)?;
    session.stop_state(None)?;
    let result = match phase {
        "local-control" => local_control(&mut session),
        "local-filter-control" => local_filter_control(&mut session),
        "inputs" => inputs(&mut session),
        "filters" => group_phase(&mut session, Group::Filters),
        "korg35-filters" => korg35::execute(&mut session),
        "output" => group_phase(&mut session, Group::Output),
        "local-mixer" => local_mixer(&mut session),
        "local-audio" => local_audio(&mut session),
        "control-proof" => control_proof(&mut session),
        "note-control" => note_control(&mut session),
        "note" => note_phase(&mut session),
        _ => Err("unknown uniform-chain phase".into()),
    };
    session.record["status"] = json!(if result.is_ok() { "complete" } else { "gap" });
    if let Err(error) = &result {
        session.record["error"] = json!(error);
    }
    session.checkpoint()?;
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn refining_one_replay_cut_leaves_other_rate_unchanged() {
        let rates = ReplayRates::default();
        assert_eq!(rates.control_hz, 100_000.);
        assert_eq!(rates.audio_hz, 1_000_000.);
        let control = CutKind::Control.double(rates);
        assert_eq!(control.control_hz, 200_000.);
        assert_eq!(control.audio_hz, rates.audio_hz);
        let audio = CutKind::Audio.double(rates);
        assert_eq!(audio.audio_hz, 2_000_000.);
        assert_eq!(audio.control_hz, rates.control_hz);
    }
    #[test]
    fn third_unexplained_experiment_blocks_launch_and_cached_failure_is_not_counted_twice() {
        let dir = tempfile::tempdir().expect("ledger");
        let mut session = Session {
            ng: Ngspice {
                path: dir.path().join("missing"),
                version: plugin_kit_spice::REFERENCE.into(),
            },
            out: dir.path().into(),
            root: dir.path().join("cache"),
            phase: "gate".into(),
            record: json!({}),
        };
        let evidence =
            json!({"model_identity":"model", "actual_identity":"actual", "passes":false});
        session
            .result("shared-load", evidence.clone(), false)
            .expect("one comparison");
        session.phase = "consumer".into();
        session
            .result("shared-load", evidence, false)
            .expect("same comparison in another phase");
        let state: Value = serde_json::from_str(
            &std::fs::read_to_string(dir.path().join("experiments.json")).expect("ledger"),
        )
        .expect("JSON");
        assert_eq!(state["consecutive_unexplained_failures"], 1);
        session
            .stop_state(Some(("comparison-reset", true)))
            .expect("reset");
        session.phase = "gate".into();
        session.stop_state(Some(("first", false))).expect("one");
        session
            .stop_state(Some(("first", false)))
            .expect("cached first");
        session
            .stop_state(Some(("run:shared", true)))
            .expect("reset");
        session
            .stop_state(Some(("run:failed", false)))
            .expect("one shared failure");
        session.phase = "consumer".into();
        session
            .stop_state(Some(("run:failed", false)))
            .expect("same failure in another phase");
        session.stop_state(Some(("reset", true))).expect("reset");
        let identity = json!({"fixture":"legacy"});
        note::write_json(
            &dir.path().join("legacy.json"),
            &json!({"runs":{"old-label":{"failure":{"identity":identity}}}}),
        )
        .expect("legacy phase");
        session.phase = "legacy".into();
        session
            .stop_state(Some(("old-label", false)))
            .expect("one legacy failure");
        session.phase = "consumer".into();
        session
            .stop_state(Some((
                &format!("run:{}", hash(identity.to_string().as_bytes())),
                false,
            )))
            .expect("same legacy failure inspected by new driver");
        session.stop_state(Some(("second", false))).expect("two");
        assert!(session.stop_state(Some(("third", false))).is_err());
        let error = session
            .run(
                "blocked",
                Group::Control,
                &voice::Setup::default(),
                0.3,
                RUNGS[0].options,
                &[],
                ReplayRates::default(),
                None,
            )
            .expect_err("must not launch");
        assert!(error.contains("Task stop rule"));
        assert!(!session.root.exists());
    }
}
