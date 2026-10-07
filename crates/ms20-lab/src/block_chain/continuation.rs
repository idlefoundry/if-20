//! Local input-stage checks and the uniform-replay continuation of D45.
use super::*;
use std::fs::OpenOptions;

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
        let record = json!({"machine":power::machine(),"ngspice":ng.version,"phase":phase,"status":"running","runs":{},"results":{},"targets":{"period_ppm":58.,"envelope_time_percent":0.1,"harmonic_db":0.1,"residual_db":-60.},"oscillator_reference_gap":"The first study's L3 residual of -56.590509 dB remains unproved against -60 dB."});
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
                .any(|event| event["phase"] == self.phase && event["experiment"] == name)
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
        hz: f64,
        stage: Option<InputStage>,
    ) -> Result<Run, String> {
        self.stop_state(None)?;
        // The 2 ms enforcing test measured about 5.8 CPU s for oscillators at
        // 8 MHz. This bound covers 16 MHz studies without truncating a note.
        let limit = if duration > convergence::DURATION {
            7200
        } else {
            3600
        };
        let result = run_with(
            &self.ng,
            group,
            setup,
            duration,
            solver,
            upstream,
            &self.root,
            RunOptions {
                replay_hz: hz,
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
                self.record["runs"][label] = json!({"error":error,"failure":retain_failure(&self.out,&self.root,label,&error)?});
                self.checkpoint()?;
                self.stop_state(Some((label, false)))?;
                Err(error)
            }
        }
    }
    fn result(&mut self, label: &str, value: Value, pass: bool) -> Result<(), String> {
        self.record["results"][label] = value;
        self.checkpoint()?;
        self.stop_state(Some((label, pass)))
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
        cv_ppm = cv_ppm.max(relative(a, b, 1e6)?);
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
        json!({"window_seconds":[start,end],"method":"maximum 2 us-grid voltage difference projected through CV current proportionality and exp(delta V / thermal voltage)","vco1_cv_equivalent_period_ppm":cv_ppm,"exp_control_equivalent_period_ppm":exponential_ppm,"cv_maximum_difference_volts":cv_delta,"exp_maximum_difference_volts":exp_delta,"thermal_voltage_volts":thermal_voltage,"passes":cv_ppm<=58. && exponential_ppm<=58.}),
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
        json!({"node":"to_vcf","actual_period_seconds":a,"model_period_seconds":b,"period_error_ppm":ppm,"harmonic_errors_db":errors,"residual_db":residual.0,"phase_offset_seconds":residual.1,"passes":ppm<=58. && errors.iter().all(|e|*e<=0.1) && residual.0<=-60.}),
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
        REPLAY_HZ,
        None,
    )?;
    let actual = session.run(
        "pitch-actual",
        Group::Control,
        &setup,
        convergence::DURATION,
        RUNGS[1].options,
        &[],
        REPLAY_HZ,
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
        REPLAY_HZ,
        None,
    )?;
    let actual = session.run(
        "filter-control-actual",
        Group::Control,
        &setup,
        duration,
        RUNGS[1].options,
        &[],
        REPLAY_HZ,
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

fn grid_walk(
    session: &mut Session,
    group: Group,
    setup: &voice::Setup,
    solver: SolverOptions,
    upstream: &[Run],
    driving: Option<f64>,
) -> Result<(f64, Run), String> {
    let mut rate = REPLAY_HZ;
    let mut last = session.run(
        &format!("grid-{}-8000000", group.id()),
        group,
        setup,
        convergence::DURATION,
        solver,
        upstream,
        rate,
        None,
    )?;
    let mut last_measured = measured(&last, setup, driving)?;
    let fine = session.run(
        &format!("grid-{}-16000000", group.id()),
        group,
        setup,
        convergence::DURATION,
        solver,
        upstream,
        2. * rate,
        None,
    )?;
    readiness(group, &fine.plot, setup.key_on_seconds)?;
    let fine_measured = measured(&fine, setup, driving)?;
    let comparison = compare(&fine_measured, &last_measured, group, setup)?;
    let pass =
        comparison.reference_pass && readiness(group, &last.plot, setup.key_on_seconds).is_ok();
    session.result(
        &format!("grid-{}-8-against-16", group.id()),
        json!({"comparison":comparison,"passes":pass}),
        pass,
    )?;
    if !pass {
        return Err(format!(
            "{} 8 MHz replay misses D40 against 16 MHz; grid remains unproved",
            group.id()
        ));
    }
    loop {
        let next_rate = rate / 2.;
        if next_rate < 96_000. {
            break;
        }
        let next = session.run(
            &format!("grid-{}-{next_rate:.0}", group.id()),
            group,
            setup,
            convergence::DURATION,
            solver,
            upstream,
            next_rate,
            None,
        )?;
        let values = measured(&next, setup, driving)?;
        let finest = compare(&fine_measured, &values, group, setup)?;
        let half = compare(&last_measured, &values, group, setup)?;
        let pass = finest.reference_pass
            && half.reference_pass
            && readiness(group, &next.plot, setup.key_on_seconds).is_ok();
        session.record["results"][format!("grid-{}-{next_rate:.0}", group.id())] = json!({"against_16_MHz":finest,"against_double_rate":half,"passes":pass,"identified_variable":"replay grid resolution"});
        session.checkpoint()?;
        if !pass {
            break;
        }
        last = next;
        last_measured = values;
        rate = next_rate;
    }
    session.record["results"][format!("{}-grid-choice", group.id())] = json!({"rate_hz":rate,"coarsest_tested_passing_grid":true,"solver":solver,"status":"proved at double its rate and against 16 MHz"});
    session.checkpoint()?;
    Ok((rate, last))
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
        REPLAY_HZ,
        None,
    )?;
    readiness(Group::Control, &control.plot, setup.key_on_seconds)?;
    let (rate, _) = grid_walk(
        session,
        Group::Oscillators,
        &setup,
        RUNGS[1].options,
        &[control],
        None,
    )?;
    session.record["replay_rate_hz"] = json!(rate);
    session.record["solver"] = json!(RUNGS[1].options);
    session.checkpoint()
}

pub fn execute(phase: &str, out: &Path) -> Result<(), String> {
    let mut session = Session::new(phase, out)?;
    session.stop_state(None)?;
    let result = match phase {
        "local-control" => local_control(&mut session),
        "local-filter-control" => local_filter_control(&mut session),
        "inputs" => inputs(&mut session),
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
        session.stop_state(Some(("first", false))).expect("one");
        session
            .stop_state(Some(("first", false)))
            .expect("cached first");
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
                REPLAY_HZ,
                None,
            )
            .expect_err("must not launch");
        assert!(error.contains("Task stop rule"));
        assert!(!session.root.exists());
    }
}
