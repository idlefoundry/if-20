//! Feed-forward, unpatched voice with native-time replay and explicit cut loads.
use crate::{audio, convergence, measurements, models, netlist, note, power, voice};
use convergence::{Case, SolverOptions};
use ms20_circuit::{
    circuit,
    part::{Part, Section},
};
use plugin_kit_spice::{Ngspice, Plot};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    fmt::Write,
    path::{Path, PathBuf},
    time::Instant,
};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum Group {
    Control,
    Oscillators,
    Filters,
    Output,
}
impl Group {
    pub const ALL: [Self; 4] = [
        Self::Control,
        Self::Oscillators,
        Self::Filters,
        Self::Output,
    ];
    pub fn id(self) -> &'static str {
        match self {
            Self::Control => "control",
            Self::Oscillators => "oscillators",
            Self::Filters => "filters",
            Self::Output => "output",
        }
    }
    pub fn sections(self) -> &'static [Section] {
        match self {
            Self::Control => &[
                Section::Keyboard,
                Section::TotalModulation,
                Section::ModulationGenerator,
                Section::Eg1,
                Section::Eg2,
                Section::ModulationVca,
            ],
            Self::Oscillators => &[Section::Vco1, Section::Vco2, Section::Ring, Section::Mixer],
            Self::Filters => &[Section::HighPass, Section::LowPass],
            Self::Output => &[Section::VcaOutput],
        }
    }
    pub fn inputs(self) -> &'static [&'static str] {
        match self {
            Self::Control => &[],
            Self::Oscillators => &["vco1_cv", "exp_control"],
            Self::Filters => &["mixed", "to_vcf", "eg2_vcf"],
            Self::Output => &["lp_out", "eg2_vca"],
        }
    }
    pub fn outputs(self) -> &'static [&'static str] {
        match self {
            Self::Control => &["vco1_cv", "exp_control", "to_vcf", "eg2_vcf", "eg2_vca"],
            Self::Oscillators => &["mixed"],
            Self::Filters => &["lp_out"],
            Self::Output => &["signal_output"],
        }
    }
}

pub const RUNGS: [convergence::Rung; 7] = [
    convergence::Rung {
        label: "L1",
        options: convergence::LADDER[1],
    },
    convergence::Rung {
        label: "L3",
        options: convergence::LADDER[3],
    },
    convergence::Rung {
        label: "L3h",
        options: convergence::L3H,
    },
    convergence::Rung {
        label: "L3q",
        options: convergence::L3Q,
    },
    convergence::Rung {
        label: "L3e",
        options: convergence::BASELINE,
    },
    convergence::Rung {
        label: "L5",
        options: convergence::RUNGS[6].options,
    },
    convergence::Rung {
        label: "L6",
        options: convergence::LADDER[7],
    },
];
// Filled only after an independent candidate and its half step pass.
pub const REFERENCE_OPTIONS: [Option<SolverOptions>; 4] = [None; 4];
pub const PREVIEW_OPTIONS: [Option<SolverOptions>; 4] = [None; 4];

fn selected(setup: &voice::Setup, section: Section, ids: &[&str]) -> Result<Vec<Part>, String> {
    Ok(circuit::section(section, &setup.panel, &setup.trims)?
        .into_iter()
        .filter(|p| ids.contains(&p.refdes.as_str()) && p.instance.is_empty())
        .collect())
}
/// Drawn passive networks only. Active terminal approximations are documented
/// in docs/circuit/block-chain.md and measured by the L1 comparison.
pub fn loads(group: Group, setup: &voice::Setup) -> Result<String, String> {
    let mut parts = Vec::new();
    let mut extra = String::new();
    match group {
        Group::Control => {
            for (section, first, rest) in [
                (
                    Section::Vco1,
                    "R25",
                    ["R27", "R26", "R24", "R23", "R22", "R21", "R20"],
                ),
                (
                    Section::Vco2,
                    "R41",
                    ["R54", "R52", "R53", "R48", "R49", "R50", "R51"],
                ),
            ] {
                let mut ids = vec![first];
                ids.extend(rest);
                ids.push(if section == Section::Vco1 {
                    "SW-2.contact"
                } else {
                    "SCALE2.contact"
                });
                if section == Section::Vco2 {
                    ids.push("J24.normal");
                }
                parts.extend(selected(setup, section, &ids)?);
                writeln!(
                    extra,
                    "v_load_{}_sum {}_sum 0 0",
                    section.id(),
                    section.id()
                )
                .expect("string");
            }
            // Complete passive noninverting cutoff sums, with drawn panel and
            // trim bias supplies. The removed op-amp's input is high impedance.
            parts.extend(selected(
                setup,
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
            )?);
            parts.extend(selected(
                setup,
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
            )?);
            // Q19's base is omitted; this retains the passive path to ground.
            parts.extend(selected(setup, Section::VcaOutput, &["R125", "R122"])?);
        }
        Group::Oscillators => parts.extend(selected(setup, Section::HighPass, &["R100", "R104"])?),
        Group::Filters => parts.extend(selected(setup, Section::VcaOutput, &["R123", "R121"])?),
        Group::Output => (),
    }
    Ok(netlist::elements(&parts)? + &extra)
}

/// One inline PWL pair for every accepted upstream point, with round-trip
/// precision. It is never decimated or replaced by an audio-rate source.
pub fn replay(plot: &Plot, node: &str, duration: f64) -> Result<String, String> {
    audio::validate_with_step(plot, duration, duration)?;
    let t = plot.get("time").ok_or("missing replay time")?;
    let y = plot
        .get(node)
        .ok_or_else(|| format!("missing replay {node}"))?;
    let mut s = format!("v_replay_{node} {node} 0 PWL(\n");
    for (&time, &voltage) in t.iter().zip(y) {
        writeln!(s, "+ {time:.17e} {voltage:.17e}").expect("string");
    }
    s.push_str("+ )\n");
    Ok(s)
}

#[derive(Debug, Clone)]
pub struct Run {
    pub group: Group,
    pub plot: Plot,
    pub record: Value,
    pub work: PathBuf,
}

pub fn deck(
    group: Group,
    setup: &voice::Setup,
    duration: f64,
    options: SolverOptions,
    upstream: &[Run],
) -> Result<String, String> {
    // Reuse the whole-voice input validation and exact D28 key sources.
    let whole = voice::deck_for_duration(setup, duration)?;
    if setup.panel.waveform_one == ms20_circuit::panel::WaveformOne::Noise {
        return Err("block chain currently requires the unpatched voice without noise".into());
    }
    let mut s = format!(
        "MS-20 block chain {}\n.temp 25\n{}\n",
        group.id(),
        options.statement()?
    );
    s.push_str(&models::library());
    for (rail, volts) in circuit::RAILS {
        writeln!(s, "v_rail_{rail} {rail} 0 {volts}").expect("string");
    }
    for &section in group.sections() {
        let mut parts = circuit::section(section, &setup.panel, &setup.trims)?;
        if section == Section::Keyboard && setup.key != 24 {
            parts = circuit::keyboard::parts_for_keys(
                &setup.panel,
                &setup.trims,
                circuit::keyboard::Ladder::DrawingRegular18,
                &[24, setup.key],
            );
            for p in &mut parts {
                if p.refdes == format!("KEY{}", setup.key) {
                    p.nodes[2] = "note_target".into();
                }
            }
        }
        s.push_str(&netlist::elements(&parts)?);
    }
    s.push_str(&loads(group, setup)?);
    for line in whole.lines().filter(|l| {
        (group == Group::Control && l.starts_with("v_note_"))
            || (group == Group::Oscillators && l.starts_with("i_note_"))
    }) {
        writeln!(s, "{line}").expect("string");
    }
    for node in group.inputs() {
        let parents: Vec<_> = upstream
            .iter()
            .filter(|r| r.group.outputs().contains(node))
            .collect();
        if parents.len() != 1 {
            return Err(format!("{node} needs exactly one upstream run"));
        }
        s.push_str(&replay(&parents[0].plot, node, duration)?);
    }
    let saved = saved(group);
    writeln!(
        s,
        ".save {}",
        saved
            .iter()
            .map(|n| format!("v({n})"))
            .collect::<Vec<_>>()
            .join(" ")
    )
    .expect("string");
    Ok(s)
}

pub fn saved(group: Group) -> Vec<&'static str> {
    let mut nodes: BTreeSet<_> = ["vp", "vn", "raw"].into_iter().collect();
    nodes.extend(group.inputs());
    nodes.extend(group.outputs());
    match group {
        Group::Control => nodes.extend([
            "keyboard_cv",
            "keyboard_key_storage",
            "eg1_negative",
            "eg1_reverse",
            "eg1_vco",
            "eg1_j12",
            "eg1_mvca",
            "eg2_reverse",
            "mg_triangle",
            "mg_pulse",
        ]),
        Group::Oscillators => nodes.extend(["vco1_ramp", "vco2_ramp", "wave1", "wave2"]),
        Group::Filters => nodes.extend(["hp_out", "filter_negative"]),
        Group::Output => (),
    }
    nodes.into_iter().collect()
}
fn hash(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
fn check_tool(ng: &Ngspice) -> Result<(), String> {
    if !ng.path.is_file() || ng.version != plugin_kit_spice::REFERENCE {
        return Err("block chain requires existing ngspice 47".into());
    }
    Ok(())
}
fn load_guard() -> Result<(), String> {
    let load = std::fs::read_to_string("/proc/loadavg").map_err(|e| e.to_string())?;
    let load: f64 = load
        .split_whitespace()
        .next()
        .ok_or("missing load")?
        .parse::<f64>()
        .map_err(|e| e.to_string())?;
    if !load.is_finite() || load >= 24. {
        return Err("omarchy load must be below 24".into());
    }
    Ok(())
}

/// The cache key includes both exact netlist and native replay hashes, plus
/// machine, ngspice version, duration and solver settings. Cache reads recheck
/// the tool, hashes, log, counters and full finite transient coverage.
pub fn run(
    ng: &Ngspice,
    group: Group,
    setup: &voice::Setup,
    duration: f64,
    options: SolverOptions,
    upstream: &[Run],
    root: &Path,
) -> Result<Run, String> {
    check_tool(ng)?;
    let deck = deck(group, setup, duration, options, upstream)?;
    let netlist_hash = hash(deck.as_bytes());
    let mut input = String::new();
    for node in group.inputs() {
        let parent = upstream
            .iter()
            .find(|r| r.group.outputs().contains(node))
            .ok_or("missing input")?;
        input.push_str(&replay(&parent.plot, node, duration)?);
    }
    let input_hash = hash(input.as_bytes());
    let identity = json!({"netlist_sha256":netlist_hash,"input_sha256":input_hash,"machine":power::machine(),"ngspice":ng.version,"duration_seconds":duration,"solver":options});
    let work = root.join(hash(identity.to_string().as_bytes()));
    std::fs::create_dir_all(&work).map_err(|e| e.to_string())?;
    let lock = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(work.join("cache.lock"))
        .map_err(|e| e.to_string())?;
    lock.lock().map_err(|e| e.to_string())?;
    let mut record = json!({"identity":identity,"group":group,"setup":setup,"status":"running","cpu_limit_seconds":1200});
    let saved = saved(group);
    let plot = if work.join("complete.json").exists() {
        record = serde_json::from_str(
            &std::fs::read_to_string(work.join("complete.json")).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        if record["identity"] != identity
            || hash(&std::fs::read(work.join("circuit.cir")).map_err(|e| e.to_string())?)
                != record["executable_deck_sha256"]
                    .as_str()
                    .ok_or("missing deck hash")?
        {
            return Err("cached chain identity mismatch".into());
        }
        voice::validate_log(
            &std::fs::read_to_string(work.join("ngspice.log")).map_err(|e| e.to_string())?,
        )?;
        let mut plots = plugin_kit_spice::parse_raw(
            &std::fs::read(work.join("plot0.raw")).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        if plots.len() != 1 {
            return Err("cached chain plot count".into());
        }
        plots.remove(0)
    } else {
        load_guard()?;
        note::write_json(&work.join("running.json"), &record)?;
        eprintln!("Block {} {:?} in {}", group.id(), options, work.display());
        let start = Instant::now();
        let result = voice::run_deck_saved(
            ng,
            &deck,
            duration,
            options.maximum_step_seconds,
            &work,
            1200,
            &saved,
        );
        record["wall_seconds"] = json!(start.elapsed().as_secs_f64());
        let log = std::fs::read_to_string(work.join("ngspice.log")).map_err(|e| e.to_string())?;
        record["statistics"] = note::statistics(&log);
        record["operating_point"] = json!(voice::validate_log(&log));
        match result {
            Ok(plot) => plot,
            Err(error) => {
                record["status"] = json!("failed");
                record["error"] = json!(error);
                record["collapse"] = json!(convergence::collapse_diagnostic(&log));
                note::write_json(&work.join("failed.json"), &record)?;
                return Err(format!("{error}; {}", work.display()));
            }
        }
    };
    voice::validate_nodes_with_step(&plot, duration, options.maximum_step_seconds, &saved)?;
    let log = std::fs::read_to_string(work.join("ngspice.log")).map_err(|e| e.to_string())?;
    record["rejected_step_fraction"] = json!(convergence::rejected_step_fraction(
        &note::statistics(&log)
    )?);
    record["time_steps"] = note::time_steps(&plot)?;
    record["executable_deck_sha256"] = json!(hash(
        &std::fs::read(work.join("circuit.cir")).map_err(|e| e.to_string())?
    ));
    record["status"] = json!("complete");
    note::write_json(&work.join("complete.json"), &record)?;
    Ok(Run {
        group,
        plot,
        record,
        work,
    })
}

pub fn chain(
    ng: &Ngspice,
    setup: &voice::Setup,
    duration: f64,
    options: [SolverOptions; 4],
    root: &Path,
) -> Result<Vec<Run>, String> {
    let mut runs = Vec::new();
    for (group, options) in Group::ALL.into_iter().zip(options) {
        runs.push(run(ng, group, setup, duration, options, &runs, root)?);
    }
    Ok(runs)
}

/// Exporting an explicit study setting does not promote it to a reference.
pub fn export(runs: &[Run], duration: f64, out: &Path) -> Result<(), String> {
    let last = runs.last().ok_or("empty chain")?;
    if last.group != Group::Output {
        return Err("missing output group".into());
    }
    let maximum_step = last.record["identity"]["solver"]["maximum_step_seconds"]
        .as_f64()
        .ok_or("missing output step")?;
    let samples = audio::from_plot_with_step(&last.plot, "signal_output", duration, maximum_step)?;
    audio::write_wav(&out.join("voice.wav"), &samples)?;
    let (mut listen, dc) = audio::remove_dc(&samples)?;
    let fade = (0.005 * f64::from(audio::RATE)) as usize;
    let length = listen.len();
    for (i, sample) in listen.iter_mut().enumerate() {
        *sample *= (i as f64 / fade as f64)
            .min((length - 1 - i) as f64 / fade as f64)
            .min(1.) as f32;
    }
    audio::write_wav(&out.join("voice-listen.wav"), &listen)?;
    note::write_json(
        &out.join("audio.json"),
        &json!({"duration_seconds":duration,"sample_rate_hz":audio::RATE,"dc_removed_volts":dc,"fade_seconds":0.005,"normalisation":false,"machine":power::machine(),"validated_reference":false}),
    )
}

pub fn execute_l1(out: &Path) -> Result<(), String> {
    let ng = Ngspice::find().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let setup = Case::Plain.setup();
    let runs = chain(
        &ng,
        &setup,
        convergence::DURATION,
        [convergence::LADDER[1]; 4],
        &out.join("cache"),
    )?;
    note::write_json(
        &out.join("chain.json"),
        &json!(runs.iter().map(|r| &r.record).collect::<Vec<_>>()),
    )?;
    export(&runs, convergence::DURATION, out)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Measures {
    pub periods_seconds: Vec<f64>,
    pub envelopes: Value,
    pub harmonics_db_volts: Option<[f64; 10]>,
    pub frequency_hz: Option<f64>,
}
#[derive(Debug, Clone)]
pub struct Measured {
    pub values: Measures,
    pub samples: Vec<f32>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Comparison {
    pub period_errors_ppm: Vec<f64>,
    pub envelope_time_errors_percent: Value,
    pub harmonic_errors_db: Option<[f64; 10]>,
    pub residual_db: Option<f64>,
    pub reference_pass: bool,
    pub preview_pass: bool,
}
const TIMES: [&str; 3] = [
    "attack_10_to_90_seconds",
    "decay_to_within_10_percent_of_sustain_seconds",
    "release_90_to_10_seconds",
];
fn frequency(plot: &Plot, setup: &voice::Setup, node: &str) -> Result<f64, String> {
    let reading = measurements::ramp_pitch(
        plot,
        node,
        setup.key_on_seconds + 0.06,
        setup.key_on_seconds + setup.key_duration_seconds - 0.005,
    )?;
    let hz = reading["frequency_hz"].as_f64().ok_or("missing period")?;
    if !hz.is_finite() || hz <= 0. {
        return Err("invalid period".into());
    }
    Ok(hz)
}
pub fn measure(
    group: Group,
    plot: &Plot,
    setup: &voice::Setup,
    duration: f64,
    maximum_step: f64,
    driving_hz: Option<f64>,
) -> Result<Measured, String> {
    audio::validate_with_step(plot, duration, maximum_step)?;
    let mut periods = Vec::new();
    let mut envelopes = serde_json::Map::new();
    if group == Group::Control {
        for node in convergence::ENVELOPE_NODES {
            envelopes.insert(
                node.into(),
                convergence::generator_envelope(
                    plot,
                    node,
                    setup.key_on_seconds,
                    setup.key_on_seconds + setup.key_duration_seconds,
                )?,
            );
        }
    }
    if group == Group::Oscillators {
        for node in ["vco1_ramp", "vco2_ramp"] {
            periods.push(1. / frequency(plot, setup, node)?);
        }
    }
    let node = match group {
        Group::Control => None,
        Group::Oscillators => Some("mixed"),
        Group::Filters => Some("lp_out"),
        Group::Output => Some("signal_output"),
    };
    let hz = if group == Group::Oscillators {
        Some(1. / periods[0])
    } else {
        driving_hz
    };
    let (samples, harmonics) = if let Some(node) = node {
        let hz = hz.ok_or("missing driving period")?;
        if !hz.is_finite() || hz <= 0. {
            return Err("invalid driving period".into());
        }
        let samples = audio::from_plot_with_step(plot, node, duration, maximum_step)?;
        let levels = convergence::harmonics(&samples, setup.key_on_seconds + 0.06, hz)?;
        (samples, Some(levels))
    } else {
        (vec![], None)
    };
    Ok(Measured {
        values: Measures {
            periods_seconds: periods,
            envelopes: envelopes.into(),
            harmonics_db_volts: harmonics,
            frequency_hz: if node.is_some() { hz } else { None },
        },
        samples,
    })
}
fn relative(a: f64, b: f64, scale: f64) -> Result<f64, String> {
    if !a.is_finite() || !b.is_finite() || a <= 0. || b <= 0. {
        return Err("invalid comparison value".into());
    }
    let result = scale * (b / a - 1.).abs();
    if !result.is_finite() {
        return Err("comparison overflow".into());
    }
    Ok(result)
}
pub fn compare(
    a: &Measured,
    b: &Measured,
    group: Group,
    setup: &voice::Setup,
) -> Result<Comparison, String> {
    if a.values.periods_seconds.len() != b.values.periods_seconds.len()
        || (group == Group::Oscillators && a.values.periods_seconds.len() != 2)
    {
        return Err("missing or mismatched periods".into());
    }
    let periods = a
        .values
        .periods_seconds
        .iter()
        .zip(&b.values.periods_seconds)
        .map(|(a, b)| relative(*a, *b, 1e6))
        .collect::<Result<Vec<_>, _>>()?;
    let mut envelope_errors = serde_json::Map::new();
    let mut times_pass = true;
    if group == Group::Control {
        for node in convergence::ENVELOPE_NODES {
            let mut errors = Vec::new();
            for (i, key) in TIMES.into_iter().enumerate() {
                let av = a.values.envelopes[node]
                    .get(key)
                    .ok_or("missing reference envelope time")?;
                let bv = b.values.envelopes[node]
                    .get(key)
                    .ok_or("missing candidate envelope time")?;
                match (av.as_f64(), bv.as_f64()) {
                    (Some(a), Some(b)) => {
                        let error = relative(a, b, 100.)?;
                        times_pass &= error <= 0.1;
                        errors.push(json!(error));
                    }
                    (None, None) if i == 1 && av.is_null() && bv.is_null() => {
                        errors.push(Value::Null)
                    }
                    _ => {
                        times_pass = false;
                        errors.push(json!({"mismatched_resolution":true}));
                    }
                }
            }
            envelope_errors.insert(node.into(), json!(errors));
        }
    }
    let (harmonic_errors, residual) = if group != Group::Control {
        let ah = a
            .values
            .harmonics_db_volts
            .ok_or("missing reference harmonics")?;
        let bh = b
            .values
            .harmonics_db_volts
            .ok_or("missing candidate harmonics")?;
        let mut errors = [0.; 10];
        for i in 0..10 {
            if !ah[i].is_finite() || !bh[i].is_finite() {
                return Err("nonfinite harmonic".into());
            }
            errors[i] = (ah[i] - bh[i]).abs();
        }
        let af = a.values.frequency_hz.ok_or("missing reference frequency")?;
        let bf = b.values.frequency_hz.ok_or("missing candidate frequency")?;
        relative(af, bf, 1.)?;
        let aligned = convergence::aligned_residual(
            &a.samples,
            &b.samples,
            setup.key_on_seconds + 0.06,
            setup.key_on_seconds + setup.key_duration_seconds - 0.005,
            1. / af,
            1. / bf,
        )?;
        (Some(errors), Some(aligned.0))
    } else {
        (None, None)
    };
    let reference_pass = periods.iter().all(|p| *p <= 58.)
        && times_pass
        && harmonic_errors.is_none_or(|h| h.iter().all(|v| *v <= 0.1))
        && residual.is_none_or(|r| r <= -60.);
    let preview_pass = a
        .values
        .periods_seconds
        .iter()
        .zip(&b.values.periods_seconds)
        .all(|(a, b)| (1200. * (b / a).log2()).abs() <= 1.)
        && residual.is_none_or(|r| r <= -40.);
    Ok(Comparison {
        period_errors_ppm: periods,
        envelope_time_errors_percent: envelope_errors.into(),
        harmonic_errors_db: harmonic_errors,
        residual_db: residual,
        reference_pass,
        preview_pass,
    })
}

fn prefix(plot: &Plot, before: f64) -> Result<Plot, String> {
    let time = plot.get("time").ok_or("missing time")?;
    if !before.is_finite() || time.last().is_none_or(|t| *t < before) {
        return Err("short pre-key coverage".into());
    }
    let length = time.partition_point(|t| *t <= before);
    let mut cut = plot.clone();
    for v in &mut cut.real {
        v.truncate(length);
    }
    Ok(cut)
}
pub fn readiness(group: Group, plot: &Plot, before: f64) -> Result<Value, String> {
    let cut = prefix(plot, before)?;
    match group {
        Group::Control => {
            measurements::released_envelopes_after(&cut, voice::PREVIOUS_NOTE_RELEASED)
        }
        Group::Oscillators => measurements::startup_after(&cut, voice::PREVIOUS_NOTE_RELEASED),
        _ => Ok(json!({"no_independent_start_guard":true})),
    }
}
fn read_plot(work: &Path) -> Result<Plot, String> {
    let mut plots = plugin_kit_spice::parse_raw(
        &std::fs::read(work.join("plot0.raw")).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    if plots.len() != 1 {
        return Err("wrong plot count".into());
    }
    Ok(plots.remove(0))
}
fn retain(out: &Path, label: &str, run: &Run) -> Result<(), String> {
    let dir = out.join(label);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    note::write_json(&dir.join("run.json"), &run.record)?;
    std::fs::copy(run.work.join("ngspice.log"), dir.join("ngspice.log"))
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// L1 validates the cuts; the group ladder keeps every input trace fixed.
/// Missing comparisons and collapsed runs cannot select a setting.
pub fn execute_study(out: &Path) -> Result<(), String> {
    let ng = Ngspice::find().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let root = out.join("cache");
    let mut study = json!({"machine":power::machine(),"ngspice":ng.version,"targets":{"period_ppm":58.,"envelope_time_percent":0.1,"harmonic_db":0.1,"residual_db":-60.},"validation":{},"groups":{},"status":"running"});
    let plain = chain(
        &ng,
        &Case::Plain.setup(),
        convergence::DURATION,
        [RUNGS[0].options; 4],
        &root,
    )?;
    export(&plain, convergence::DURATION, out)?;
    let single = chain(
        &ng,
        &Case::SingleVco.setup(),
        convergence::DURATION,
        [RUNGS[0].options; 4],
        &root,
    )?;
    for (case, runs) in [(Case::Plain, &plain), (Case::SingleVco, &single)] {
        let whole_dir = out.join(format!("whole-L1-{}", case.id()));
        let whole = convergence::run(&ng, case, RUNGS[0].options, &whole_dir)?;
        let plot = read_plot(&whole_dir)?;
        let setup = case.setup();
        let hz = frequency(&plot, &setup, "vco1_ramp")?;
        let chain_hz = frequency(&runs[1].plot, &setup, "vco1_ramp")?;
        let mut comparisons = serde_json::Map::new();
        for (group, i) in Group::ALL.into_iter().zip(0..4) {
            // Mixed/filtered audio with two VCOs is not a convergence metric.
            if case == Case::Plain && i >= 1 {
                continue;
            }
            let a = measure(group, &plot, &setup, convergence::DURATION, 2e-6, Some(hz))?;
            let b = measure(
                group,
                &runs[i].plot,
                &setup,
                convergence::DURATION,
                2e-6,
                Some(chain_hz),
            )?;
            comparisons.insert(group.id().into(),json!({"whole":a.values,"chain":b.values,"comparison":compare(&a,&b,group,&setup)?,"chain_start_guard":readiness(group,&runs[i].plot,setup.key_on_seconds)}));
        }
        // Native periods are required for both default-note VCOs too.
        let periods=(0..2).map(|i|{
            let node=if i==0{"vco1_ramp"}else{"vco2_ramp"};
            Ok(json!({"node":node,"whole_period_seconds":1./frequency(&plot,&setup,node)?,"chain_period_seconds":1./frequency(&runs[1].plot,&setup,node)?,"error_ppm":relative(1./frequency(&plot,&setup,node)?,1./frequency(&runs[1].plot,&setup,node)?,1e6)?}))
        }).collect::<Result<Vec<Value>,String>>()?;
        study["validation"][case.id()] =
            json!({"comparisons":comparisons,"periods":periods,"whole_start_guard":whole.startup});
        for run in runs {
            retain(out, &format!("L1-{}-{}", case.id(), run.group.id()), run)?;
        }
        note::write_json(&out.join("study.json"), &study)?;
    }
    let setup = Case::SingleVco.setup();
    let driving_hz = frequency(&single[1].plot, &setup, "vco1_ramp")?;
    for (index, group) in Group::ALL.into_iter().enumerate() {
        let mut measured = Vec::new();
        let mut runs = Vec::new();
        let mut entries = serde_json::Map::new();
        for rung in RUNGS {
            let result = run(
                &ng,
                group,
                &setup,
                convergence::DURATION,
                rung.options,
                &single[..index],
                &root,
            );
            match result {
                Ok(run) => {
                    retain(out, &format!("{}-{}", rung.label, group.id()), &run)?;
                    let values = measure(
                        group,
                        &run.plot,
                        &setup,
                        convergence::DURATION,
                        rung.options.maximum_step_seconds,
                        Some(driving_hz),
                    );
                    entries.insert(rung.label.into(),json!({"run":run.record,"start_guard":readiness(group,&run.plot,setup.key_on_seconds),"measures":values.as_ref().map(|m|&m.values)}));
                    measured.push(values);
                    runs.push(Some(run));
                }
                Err(error) => {
                    entries.insert(rung.label.into(), json!({"error":error}));
                    measured.push(Err(error));
                    runs.push(None);
                }
            }
            study["groups"][group.id()] = json!({"inputs":"fixed L1 single-VCO chain; all upstream accepted points","rungs":entries});
            note::write_json(&out.join("study.json"), &study)?;
        }
        let baseline = &measured[4];
        let mut chosen = None;
        let mut preview = None;
        for (i, rung) in RUNGS.iter().enumerate() {
            let comparison = baseline.as_ref().map_err(Clone::clone).and_then(|a| {
                measured[i]
                    .as_ref()
                    .map_err(Clone::clone)
                    .and_then(|b| compare(a, b, group, &setup))
            });
            entries.get_mut(rung.label).ok_or("missing rung")?["comparison_to_L3e"] =
                json!(comparison);
            if i < 4
                && let Ok(c) = &comparison
                && let Some(run) = &runs[i]
                && readiness(group, &run.plot, setup.key_on_seconds).is_ok()
            {
                if preview.is_none() && c.preview_pass {
                    preview = Some(rung.options);
                }
                if chosen.is_none() && c.reference_pass {
                    let proof = run_half(
                        &ng,
                        group,
                        &setup,
                        rung.options,
                        &single[..index],
                        (&root, out, rung.label),
                        &measured[i],
                    );
                    entries.get_mut(rung.label).ok_or("missing rung")?["half_step_proof"] =
                        json!(proof);
                    if proof.as_ref().is_ok_and(|p| p.reference_pass) {
                        chosen = Some(rung.options);
                    }
                }
            }
        }
        study["groups"][group.id()] = json!({"inputs":"fixed L1 single-VCO chain; all upstream accepted points","rungs":entries,"reference_options":chosen,"preview_options":preview});
        note::write_json(&out.join("study.json"), &study)?;
    }
    study["status"] = json!("complete; see individual group choices and validation gaps");
    note::write_json(&out.join("study.json"), &study)
}
fn run_half(
    ng: &Ngspice,
    group: Group,
    setup: &voice::Setup,
    options: SolverOptions,
    upstream: &[Run],
    destination: (&Path, &Path, &str),
    candidate: &Result<Measured, String>,
) -> Result<Comparison, String> {
    let (root, out, label) = destination;
    let proof = run(
        ng,
        group,
        setup,
        convergence::DURATION,
        options.half_step(),
        upstream,
        root,
    )?;
    retain(out, &format!("{label}-half-{}", group.id()), &proof)?;
    readiness(group, &proof.plot, setup.key_on_seconds)?;
    let driving = if group == Group::Control {
        None
    } else {
        Some(frequency(
            upstream
                .iter()
                .find(|r| r.group == Group::Oscillators)
                .map_or(&proof.plot, |r| &r.plot),
            setup,
            "vco1_ramp",
        )?)
    };
    let measured = measure(
        group,
        &proof.plot,
        setup,
        convergence::DURATION,
        options.half_step().maximum_step_seconds,
        driving,
    )?;
    compare(
        &measured,
        candidate.as_ref().map_err(Clone::clone)?,
        group,
        setup,
    )
}
