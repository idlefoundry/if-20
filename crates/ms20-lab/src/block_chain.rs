//! Feed-forward, unpatched voice with interval-averaged replay and explicit cut loads.
pub mod continuation;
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
// Reference entries need an independent candidate and its half step.
// Preview entries need the preview targets and start guards.
pub const REFERENCE_OPTIONS: [Option<SolverOptions>; 4] =
    [Some(convergence::LADDER[1]), None, None, None];
pub const PREVIEW_OPTIONS: [Option<SolverOptions>; 4] = [
    Some(convergence::LADDER[1]),
    Some(convergence::LADDER[3]),
    None,
    None,
];
/// Incomplete L1 chains and period/residual gaps prevent a reference.
pub const CUTS_VALIDATED: bool = false;
/// D47 is provisional pending the owner; all other D40 budgets stay fixed.
pub const VCO_RESIDUAL_TARGET_DB: f64 = -55.;
pub const OTHER_RESIDUAL_TARGET_DB: f64 = -60.;
pub fn residual_target_db(group: Group) -> f64 {
    if group == Group::Control {
        OTHER_RESIDUAL_TARGET_DB
    } else {
        VCO_RESIDUAL_TARGET_DB
    }
}
pub const CONTROL_REPLAY_HZ: f64 = 100_000.;
pub const AUDIO_REPLAY_HZ: f64 = 1_000_000.;
pub const REPLAY_HZ: f64 = AUDIO_REPLAY_HZ;
const LEGACY_REPLAY_HZ: f64 = 8_000_000.;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum InputStage {
    Pitch,
    FilterControl,
    Mixer,
    VcaControl,
    VcaSignal,
}
impl InputStage {
    pub fn group(self) -> Group {
        match self {
            Self::Pitch | Self::FilterControl | Self::VcaControl => Group::Control,
            Self::Mixer => Group::Oscillators,
            Self::VcaSignal => Group::Filters,
        }
    }
    fn extra_inputs(self) -> &'static [&'static str] {
        match self {
            Self::Mixer => &["to_vcf", "eg2_vcf"],
            Self::VcaControl => &["lp_out"],
            Self::VcaSignal => &["eg2_vca"],
            _ => &[],
        }
    }
}
#[derive(Debug, Clone, Copy)]
pub struct RunOptions {
    pub replay_hz: f64,
    pub control_replay_hz: Option<f64>,
    pub input_stage: Option<InputStage>,
    pub cpu_limit_seconds: u64,
}
impl Default for RunOptions {
    fn default() -> Self {
        Self {
            replay_hz: REPLAY_HZ,
            control_replay_hz: Some(CONTROL_REPLAY_HZ),
            input_stage: None,
            cpu_limit_seconds: 1200,
        }
    }
}

/// Default range current divided by the matched reference half's forward beta.
/// This is a linear controlled-current load, not a changed circuit part.
pub fn base_current_conductance(setup: &voice::Setup) -> Result<f64, String> {
    let one = setup.panel.range_one as f64;
    let two = setup.panel.range_two as f64;
    if ![1., 2., 4., 8.].contains(&one) || ![1., 2., 4., 8.].contains(&two) {
        return Err("invalid range for base-current load".into());
    }
    Ok((1. / (100_000. * one) + 1. / (100_000. * two)) / ms20_circuit::devices::Q2SC1583.bf)
}

fn selected(setup: &voice::Setup, section: Section, ids: &[&str]) -> Result<Vec<Part>, String> {
    let parts = circuit::section_with(section, &setup.panel, &setup.trims, setup.build)?;
    for id in ids {
        if !parts
            .iter()
            .any(|p| p.refdes == *id && p.instance.is_empty())
        {
            return Err(format!(
                "missing cut load {section:?} {id} for {:?}",
                setup.build
            ));
        }
    }
    Ok(parts
        .into_iter()
        .filter(|p| ids.contains(&p.refdes.as_str()) && p.instance.is_empty())
        .collect())
}
fn signal_loads(setup: &voice::Setup) -> &'static [&'static str] {
    match setup.build.vca {
        circuit::Vca::Early => &["R123", "R121"],
        circuit::Vca::Klm307 => &["R38", "R39"],
    }
}
fn control_loads(setup: &voice::Setup) -> &'static [&'static str] {
    match setup.build.vca {
        circuit::Vca::Early => &["R125", "R122"],
        circuit::Vca::Klm307 => &["R47.KLM307", "R48"],
    }
}

/// Drawn passive networks and the derived linear base-current load. Local
/// native input-stage comparisons are documented in docs/circuit/block-chain.md.
pub fn loads(group: Group, setup: &voice::Setup) -> Result<String, String> {
    loads_with_stage(group, setup, None)
}
pub fn loads_with_stage(
    group: Group,
    setup: &voice::Setup,
    stage: Option<InputStage>,
) -> Result<String, String> {
    if stage.is_some_and(|s| s.group() != group) {
        return Err("input stage belongs to another group".into());
    }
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
                let range = if section == Section::Vco1 {
                    setup.panel.range_one
                } else {
                    setup.panel.range_two
                };
                if range != 8 {
                    ids.push(if section == Section::Vco1 {
                        "SW-2.contact"
                    } else {
                        "SCALE2.contact"
                    });
                }
                if section == Section::Vco2 {
                    ids.push("J24.normal");
                }
                parts.extend(selected(setup, section, &ids)?);
                if stage == Some(InputStage::Pitch) {
                    parts.extend(continuation::pitch_stage(setup, section)?);
                    continue;
                }
                writeln!(
                    extra,
                    "v_load_{}_sum {}_sum 0 0",
                    section.id(),
                    section.id()
                )
                .expect("string");
            }
            if stage != Some(InputStage::Pitch) {
                writeln!(
                    extra,
                    "g_load_exponential exp_control 0 vco1_cv 0 {:.17e}",
                    base_current_conductance(setup)?
                )
                .expect("string");
            }
            if setup.build.filters == circuit::Filters::Klm307 {
                if stage == Some(InputStage::FilterControl) {
                    // The sum feeds Q1.B/Q2.B, not an op-amp. Retain both
                    // complete receivers, including their bias-current loads.
                    for section in [Section::HighPass, Section::LowPass] {
                        parts.extend(circuit::section_with(
                            section,
                            &setup.panel,
                            &setup.trims,
                            setup.build,
                        )?);
                    }
                    parts.extend(selected(setup, Section::VcaOutput, signal_loads(setup))?);
                } else {
                    for (section, shunt, pots, normal) in [
                        (
                            Section::HighPass,
                            "R15",
                            ["VR7", "VR18", "VR20", "VR17"],
                            "J14.normal",
                        ),
                        (
                            Section::LowPass,
                            "R34",
                            ["VR8", "VR23", "VR21", "VR24"],
                            "J21.normal",
                        ),
                    ] {
                        let mut ids =
                            vec!["RFCA_SUM", "RMG_SUM", "RCUT_SUM", "REG_SUM", shunt, normal];
                        ids.extend(pots);
                        parts.extend(selected(setup, section, &ids)?);
                    }
                }
            } else {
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
                if stage == Some(InputStage::FilterControl) {
                    parts.extend(selected(
                        setup,
                        Section::HighPass,
                        &["IC12.a", "R93", "R98"],
                    )?);
                    parts.extend(selected(
                        setup,
                        Section::LowPass,
                        &["IC12.b", "R94", "R97"],
                    )?);
                }
            }
            // Q19's base is omitted; this retains the passive path to ground.
            if stage == Some(InputStage::VcaControl) {
                parts.extend(circuit::section_with(
                    Section::VcaOutput,
                    &setup.panel,
                    &setup.trims,
                    setup.build,
                )?);
            } else {
                parts.extend(selected(setup, Section::VcaOutput, control_loads(setup))?);
            }
        }
        Group::Oscillators => {
            if stage == Some(InputStage::Mixer) {
                parts.extend(circuit::section_with(
                    Section::HighPass,
                    &setup.panel,
                    &setup.trims,
                    setup.build,
                )?);
            } else if setup.build.filters == circuit::Filters::Korg35 {
                parts.extend(selected(setup, Section::HighPass, &["R100", "R104"])?);
            } else {
                // C2 ends on an OTA output/buffer input; there is no passive
                // shunt replacing it. Keep the native HP receiver rather than
                // leave C2 floating or invent an impedance.
                parts.extend(circuit::section_with(
                    Section::HighPass,
                    &setup.panel,
                    &setup.trims,
                    setup.build,
                )?);
            }
            if setup.build.filters == circuit::Filters::Klm307 {
                parts.extend(selected(
                    setup,
                    Section::LowPass,
                    &["R19", "R21", "R22", "R23"],
                )?);
            }
        }
        Group::Filters => {
            if stage == Some(InputStage::VcaSignal) {
                parts.extend(circuit::section_with(
                    Section::VcaOutput,
                    &setup.panel,
                    &setup.trims,
                    setup.build,
                )?);
            } else {
                parts.extend(selected(setup, Section::VcaOutput, signal_loads(setup))?);
            }
        }
        Group::Output => (),
    }
    Ok(netlist::elements(&parts)? + &extra)
}

/// Archived first-study replay, retained only to inspect the original evidence.
pub fn replay_native(plot: &Plot, node: &str, duration: f64) -> Result<String, String> {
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

/// Exact trapezoidal integration of the native piecewise-linear trace over
/// centered uniform bins. End bins are clipped to the simulated interval.
pub fn uniform_points(
    plot: &Plot,
    node: &str,
    duration: f64,
    hz: f64,
) -> Result<Vec<(f64, f64)>, String> {
    uniform_points_offset(plot, node, duration, hz, 0.)
}

/// The same native interval means on an offset uniform grid. The first and
/// last cells extend to the trace boundaries; PWL holds its endpoint values.
/// A positive offset omits knots at zero and at the analysis endpoint.
pub fn uniform_points_offset(
    plot: &Plot,
    node: &str,
    duration: f64,
    hz: f64,
    offset: f64,
) -> Result<Vec<(f64, f64)>, String> {
    audio::validate_with_step(plot, duration, duration)?;
    if !hz.is_finite() || hz <= 0. || !offset.is_finite() || offset < 0. || offset >= 1. / hz {
        return Err("invalid replay rate or offset".into());
    }
    let cells = duration * hz;
    if !cells.is_finite() || !(3. ..=100_000_000.).contains(&cells) {
        return Err("invalid replay grid length".into());
    }
    let cells = if (cells - cells.round()).abs() < 1e-8 {
        cells.round()
    } else {
        cells.ceil()
    } as usize;
    let centers: Vec<_> = (0..=cells)
        .map(|k| {
            if offset == 0. {
                (k as f64 / hz).min(duration)
            } else {
                k as f64 / hz + offset
            }
        })
        .take_while(|center| offset == 0. || *center < duration)
        .collect();
    if centers.len() < 4 {
        return Err("short offset replay grid".into());
    }
    let t = plot.get("time").ok_or("missing replay time")?;
    let y = plot.get(node).ok_or("missing replay node")?;
    let mut result = Vec::with_capacity(centers.len());
    let mut index = 0;
    let mut left = 0.;
    for (k, &center) in centers.iter().enumerate() {
        let right = centers
            .get(k + 1)
            .map_or(duration, |next| 0.5 * (center + next));
        let mut at = left;
        let mut area = 0.;
        while at < right {
            while index + 1 < t.len() && t[index + 1] <= at {
                index += 1;
            }
            if index + 1 == t.len() {
                area += y[index] * (right - at);
                break;
            }
            let end = right.min(t[index + 1]);
            let value = |time: f64| {
                y[index] + (y[index + 1] - y[index]) * (time - t[index]) / (t[index + 1] - t[index])
            };
            area += 0.5 * (value(at) + value(end)) * (end - at);
            at = end;
        }
        let mean = area / (right - left);
        if !mean.is_finite() {
            return Err("replay integration overflow".into());
        }
        result.push((center, mean));
        left = right;
    }
    Ok(result)
}
pub fn replay_at(plot: &Plot, node: &str, duration: f64, hz: f64) -> Result<String, String> {
    replay_at_offset(plot, node, duration, hz, 0.)
}

pub fn replay_at_offset(
    plot: &Plot,
    node: &str,
    duration: f64,
    hz: f64,
    offset: f64,
) -> Result<String, String> {
    let points = uniform_points_offset(plot, node, duration, hz, offset)?;
    let mut s = format!("v_replay_{node} {node} 0 PWL(\n");
    for (time, voltage) in points {
        writeln!(s, "+ {time:.17e} {voltage:.17e}").expect("string");
    }
    s.push_str("+ )\n");
    Ok(s)
}
pub fn replay(plot: &Plot, node: &str, duration: f64) -> Result<String, String> {
    replay_at(plot, node, duration, REPLAY_HZ)
}

#[derive(Debug, Clone)]
pub struct Run {
    pub group: Group,
    pub plot: Plot,
    pub record: Value,
    pub work: PathBuf,
}

/// Read a completed recorded source without rebuilding it with a new replay
/// method. This validates archived evidence; it never starts a simulation.
pub fn load_recorded(ng: &Ngspice, record_path: &Path, root: &Path) -> Result<Run, String> {
    check_tool(ng)?;
    let record: Value =
        serde_json::from_str(&std::fs::read_to_string(record_path).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
    let group: Group =
        serde_json::from_value(record["group"].clone()).map_err(|e| e.to_string())?;
    let identity = &record["identity"];
    if record["status"] != "complete"
        || identity["machine"] != power::machine()
        || identity["ngspice"] != ng.version
    {
        return Err("recorded source status, machine or ngspice mismatch".into());
    }
    let work = root.join(hash(identity.to_string().as_bytes()));
    let cached: Value = serde_json::from_str(
        &std::fs::read_to_string(work.join("complete.json")).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    if cached != record
        || hash(&std::fs::read(work.join("circuit.cir")).map_err(|e| e.to_string())?)
            != record["executable_deck_sha256"]
                .as_str()
                .ok_or("missing recorded deck hash")?
    {
        return Err("recorded source identity or deck mismatch".into());
    }
    let log = std::fs::read_to_string(work.join("ngspice.log")).map_err(|e| e.to_string())?;
    voice::validate_log(&log)?;
    convergence::rejected_step_fraction(&note::statistics(&log))?;
    let plot = read_plot(&work)?;
    voice::validate_nodes_with_step(
        &plot,
        identity["duration_seconds"]
            .as_f64()
            .ok_or("recorded source duration")?,
        identity["solver"]["maximum_step_seconds"]
            .as_f64()
            .ok_or("recorded source step")?,
        &saved(group),
    )?;
    Ok(Run {
        group,
        plot,
        record,
        work,
    })
}

/// Replay nodes required by the chosen receiver, preserving historical source order.
fn inputs_for(group: Group, setup: &voice::Setup, stage: Option<InputStage>) -> Vec<&'static str> {
    let mut inputs: Vec<_> = group
        .inputs()
        .iter()
        .copied()
        .chain(
            stage
                .into_iter()
                .flat_map(|s| s.extra_inputs().iter().copied()),
        )
        .collect();
    if setup.build.filters == circuit::Filters::Klm307 {
        if group == Group::Oscillators {
            for node in ["to_vcf", "eg2_vcf"] {
                if !inputs.contains(&node) {
                    inputs.push(node);
                }
            }
        }
        if stage == Some(InputStage::FilterControl) {
            inputs.push("mixed");
        }
    }
    inputs
}

pub fn deck(
    group: Group,
    setup: &voice::Setup,
    duration: f64,
    options: SolverOptions,
    upstream: &[Run],
) -> Result<String, String> {
    deck_with(
        group,
        setup,
        duration,
        options,
        upstream,
        RunOptions::default(),
    )
}
pub fn deck_with(
    group: Group,
    setup: &voice::Setup,
    duration: f64,
    options: SolverOptions,
    upstream: &[Run],
    config: RunOptions,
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
    s.push_str(&models::library_for(setup.build));
    for (rail, volts) in circuit::RAILS {
        writeln!(s, "v_rail_{rail} {rail} 0 {volts}").expect("string");
    }
    for &section in group.sections() {
        let mut parts = circuit::section_with(section, &setup.panel, &setup.trims, setup.build)?;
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
    s.push_str(&loads_with_stage(group, setup, config.input_stage)?);
    for line in whole.lines().filter(|l| {
        (group == Group::Control && l.starts_with("v_note_"))
            || (group == Group::Oscillators && l.starts_with("i_note_"))
    }) {
        writeln!(s, "{line}").expect("string");
    }
    let inputs = inputs_for(group, setup, config.input_stage);
    for node in inputs {
        let parents: Vec<_> = upstream
            .iter()
            .filter(|r| r.group.outputs().contains(&node))
            .collect();
        if parents.len() != 1 {
            return Err(format!("{node} needs exactly one upstream run"));
        }
        s.push_str(&replay_at(
            &parents[0].plot,
            node,
            duration,
            if Group::Control.outputs().contains(&node) {
                config.control_replay_hz.unwrap_or(config.replay_hz)
            } else {
                config.replay_hz
            },
        )?);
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
    // D48 explicitly authorises shared-slot work on the busy reference machine.
    // This changes admission only; all simulator slots and timing locks remain.
    let share_slots = std::env::var_os("MS20_CHAIN_SHARE_SLOTS").is_some_and(|value| value == "1");
    if !load.is_finite() || (load >= 24. && !share_slots) {
        return Err("host load must be below 24".into());
    }
    Ok(())
}

fn prepare(
    ng: &Ngspice,
    group: Group,
    setup: &voice::Setup,
    duration: f64,
    options: SolverOptions,
    upstream: &[Run],
    root: &Path,
) -> Result<(String, Value, PathBuf), String> {
    prepare_with(
        ng,
        group,
        setup,
        duration,
        options,
        upstream,
        root,
        RunOptions::default(),
    )
}
#[allow(clippy::too_many_arguments)]
fn prepare_with(
    ng: &Ngspice,
    group: Group,
    setup: &voice::Setup,
    duration: f64,
    options: SolverOptions,
    upstream: &[Run],
    root: &Path,
    config: RunOptions,
) -> Result<(String, Value, PathBuf), String> {
    check_tool(ng)?;
    if !config.replay_hz.is_finite()
        || config.replay_hz <= 0.
        || config
            .control_replay_hz
            .is_some_and(|hz| !hz.is_finite() || hz <= 0.)
    {
        return Err("invalid chain run options".into());
    }
    let deck = deck_with(group, setup, duration, options, upstream, config)?;
    let netlist_hash = hash(deck.as_bytes());
    let input = deck.find("v_replay_").map_or("", |start| {
        &deck[start..deck.rfind(".save ").expect("save")]
    });
    let input_hash = hash(input.as_bytes());
    let mut identity = json!({"netlist_sha256":netlist_hash,"input_sha256":input_hash,"machine":power::machine(),"ngspice":ng.version,"duration_seconds":duration,"solver":options,"replay":{"method":"centered native interval integration v1","rate_hz":config.replay_hz},"input_stage":config.input_stage});
    if let Some(hz) = config.control_replay_hz {
        identity["replay"]["control_rate_hz"] = json!(hz);
    }
    if config.cpu_limit_seconds == 0 {
        identity["execution_cpu_limit_seconds"] = json!(0);
    }
    let work = root.join(hash(identity.to_string().as_bytes()));
    Ok((deck, identity, work))
}

pub fn run(
    ng: &Ngspice,
    group: Group,
    setup: &voice::Setup,
    duration: f64,
    options: SolverOptions,
    upstream: &[Run],
    root: &Path,
) -> Result<Run, String> {
    run_with(
        ng,
        group,
        setup,
        duration,
        options,
        upstream,
        root,
        RunOptions::default(),
    )
}
/// D48 explicitly runs on a busy Linux workstation through the kit's slots, without waiting
/// for another worker. All numerical, cache and start guards remain in force.
#[allow(clippy::too_many_arguments)]
pub(crate) fn run_calibration(
    ng: &Ngspice,
    group: Group,
    setup: &voice::Setup,
    duration: f64,
    options: SolverOptions,
    upstream: &[Run],
    root: &Path,
) -> Result<Run, String> {
    let config = RunOptions {
        replay_hz: CONTROL_REPLAY_HZ,
        control_replay_hz: Some(CONTROL_REPLAY_HZ),
        cpu_limit_seconds: 0,
        ..RunOptions::default()
    };
    let (_, _, original_work) =
        prepare_with(ng, group, setup, duration, options, upstream, root, config)?;
    let duration = calibration_duration(duration, &original_work)?;
    run_with(ng, group, setup, duration, options, upstream, root, config)
}

/// The shared runner writes `tran` times with twelve decimal places. A replay
/// ending just before that rounded stop can force a femtosecond final interval.
/// Use the same representable stop for new calibration replays. Complete old
/// evidence is reused; only an identified endpoint failure gets a new identity.
fn calibration_duration(duration: f64, original_work: &Path) -> Result<f64, String> {
    if !duration.is_finite() || duration <= 0.0 {
        return Err("invalid calibration duration".into());
    }
    if original_work.join("complete.json").is_file() {
        return Ok(duration);
    }
    let serialized = format!("{duration:.12e}")
        .parse::<f64>()
        .map_err(|e| e.to_string())?;
    let failure_path = original_work.join("failed.json");
    if failure_path.is_file() {
        let failure: Value = serde_json::from_str(
            &std::fs::read_to_string(failure_path).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        let reached = failure["partial_time_steps"]["Ok"]["reached_seconds"].as_f64();
        let identified_endpoint = reached == Some(duration)
            && serialized > duration
            && serialized - duration <= 1e-12
            && failure["error"]
                .as_str()
                .is_some_and(|error| error.contains("Timestep too small"));
        if !identified_endpoint {
            // run_with revalidates and refuses the original failed identity.
            return Ok(duration);
        }
    }
    Ok(serialized)
}

#[cfg(test)]
mod calibration_endpoint_tests {
    use super::*;

    #[test]
    fn calibration_stop_matches_replay_and_only_identified_endpoint_failures_are_retried() {
        let root = tempfile::tempdir().expect("endpoint evidence");
        let duration = 0.389_923_437_442_057_26;
        let stop = 0.389_923_437_442_1;
        let selected = calibration_duration(duration, root.path()).expect("serialized stop");
        assert_eq!(selected, stop);
        let time = vec![0.0, 0.1, 0.2, selected];
        let plot = Plot {
            name: "endpoint regression".into(),
            names: vec!["time".into(), "v(vco1_cv)".into()],
            real: vec![time, vec![4.0; 4]],
            complex: vec![],
        };
        let replay = replay_at(&plot, "vco1_cv", selected, CONTROL_REPLAY_HZ).expect("replay");
        let last = replay.lines().rev().nth(1).expect("final replay knot");
        let replay_stop: f64 = last
            .split_whitespace()
            .nth(1)
            .expect("knot time")
            .parse()
            .expect("time");
        let tran_stop: f64 = format!("{selected:.12e}").parse().expect("runner stop");
        assert_eq!(replay_stop, tran_stop);
        assert_ne!(duration, tran_stop, "the old replay left a 42.7 fs gap");
        let mut failure = json!({"error":"Timestep too small", "partial_time_steps":{"Ok":{"reached_seconds":duration}}});
        let failed = root.path().join("failed.json");
        let write = |value: &Value| std::fs::write(&failed, value.to_string()).expect("failure");
        write(&failure);
        assert_eq!(
            calibration_duration(duration, root.path()).expect("identified endpoint"),
            stop
        );
        failure["partial_time_steps"]["Ok"]["reached_seconds"] = json!(0.3);
        write(&failure);
        assert_eq!(
            calibration_duration(duration, root.path()).expect("earlier collapse stays blocked"),
            duration
        );
        failure["partial_time_steps"]["Ok"]["reached_seconds"] = json!(duration);
        failure["error"] = json!("unknown diagnostic");
        write(&failure);
        assert_eq!(
            calibration_duration(duration, root.path()).expect("other errors stay blocked"),
            duration
        );
        std::fs::write(root.path().join("complete.json"), "{}").expect("complete marker");
        assert_eq!(
            calibration_duration(duration, root.path()).expect("complete evidence is reused"),
            duration
        );
        assert!(calibration_duration(f64::NAN, root.path()).is_err());
    }
}

#[allow(clippy::too_many_arguments)]
pub fn run_with(
    ng: &Ngspice,
    group: Group,
    setup: &voice::Setup,
    duration: f64,
    options: SolverOptions,
    upstream: &[Run],
    root: &Path,
    config: RunOptions,
) -> Result<Run, String> {
    let (deck, mut identity, mut work) =
        prepare_with(ng, group, setup, duration, options, upstream, root, config)?;
    if config.cpu_limit_seconds == 0 {
        let mut legacy = identity.clone();
        legacy
            .as_object_mut()
            .ok_or("invalid run identity")?
            .remove("execution_cpu_limit_seconds");
        let legacy_work = root.join(hash(legacy.to_string().as_bytes()));
        let failed = legacy_work.join("failed.json");
        let failed_without_identified_limit = if failed.is_file() {
            let record: Value =
                serde_json::from_str(&std::fs::read_to_string(&failed).map_err(|e| e.to_string())?)
                    .map_err(|e| e.to_string())?;
            record["identified_execution_limit"] != true
        } else {
            false
        };
        // Reuse complete old evidence and keep numerical failures blocked.
        // Only an explicitly identified execution-limit failure can receive
        // the one new unlimited execution identity, with the same physics.
        if legacy_work.join("complete.json").is_file() || failed_without_identified_limit {
            identity = legacy;
            work = legacy_work;
        }
    }
    std::fs::create_dir_all(&work).map_err(|e| e.to_string())?;
    let lock = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(work.join("cache.lock"))
        .map_err(|e| e.to_string())?;
    lock.lock().map_err(|e| e.to_string())?;
    if work.join("terminated.json").is_file() && !work.join("complete.json").is_file() {
        return Err(format!(
            "lead-terminated replay is not rerun unchanged; {}",
            work.display()
        ));
    }
    if work.join("failed.json").exists() && !work.join("complete.json").exists() {
        let failure: Value = serde_json::from_str(
            &std::fs::read_to_string(work.join("failed.json")).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        let executable =
            std::fs::read_to_string(work.join("circuit.cir")).map_err(|e| e.to_string())?;
        if failure["identity"] != identity || !executable.starts_with(&deck) {
            return Err("cached failed chain identity mismatch".into());
        }
        return Err(format!(
            "{}; {}",
            failure["error"].as_str().ok_or("missing cached failure")?,
            work.display()
        ));
    }
    let mut record = json!({"identity":identity,"group":group,"setup":setup,"status":"running","cpu_limit_seconds":config.cpu_limit_seconds});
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
        // Unlimited uniform studies share the kit's slots even on a busy machine
        // (D48). Retain the historical load gate for the older bounded studies.
        if config.cpu_limit_seconds != 0 {
            load_guard()?;
        }
        note::write_json(&work.join("running.json"), &record)?;
        eprintln!("Block {} {:?} in {}", group.id(), options, work.display());
        let start = Instant::now();
        let result = voice::run_deck_saved(
            ng,
            &deck,
            duration,
            options.maximum_step_seconds,
            &work,
            config.cpu_limit_seconds,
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
                if let Ok(partial) = read_plot(&work) {
                    record["partial_time_steps"] = json!(note::time_steps(&partial));
                }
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
    pub residual_limit_db: f64,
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
    let mut valid_times = true;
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
                        valid_times = false;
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
            if !errors[i].is_finite() {
                return Err("harmonic comparison overflow".into());
            }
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
        && residual.is_none_or(|r| r <= residual_target_db(group));
    let preview_pass = valid_times
        && a.values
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
        residual_limit_db: residual_target_db(group),
        reference_pass,
        preview_pass,
    })
}

// The public measurement entry points exclude the first 20 us. Translate
// the released-key prefix so that their cutoff is exactly D28's release;
// no data values, accepted points, thresholds or measurement code change.
pub fn readiness(group: Group, plot: &Plot, before: f64) -> Result<Value, String> {
    audio::validate_with_step(plot, before, before)?;
    let time = plot.get("time").ok_or("missing time")?;
    let origin = voice::PREVIOUS_NOTE_RELEASED - 20e-6;
    let a = time.partition_point(|t| *t < origin);
    let b = time.partition_point(|t| *t <= before);
    let mut cut = plot.clone();
    for values in &mut cut.real {
        *values = values[a..b].to_vec();
    }
    let time_index = cut
        .names
        .iter()
        .position(|n| n == "time")
        .ok_or("missing time")?;
    for t in &mut cut.real[time_index] {
        *t -= origin;
    }
    let mut result = match group {
        Group::Control => measurements::released_envelopes(&cut)?,
        Group::Oscillators => measurements::startup(&cut)?,
        _ => json!({"no_independent_start_guard":true}),
    };
    fn absolute_times(value: &mut Value, origin: f64) {
        if let Some(map) = value.as_object_mut() {
            for (key, value) in map {
                if key.ends_with("_at_seconds")
                    && let Some(number) = value.as_f64()
                {
                    *value = json!(number + origin);
                } else if key.ends_with("window_seconds")
                    && let Some(numbers) = value.as_array_mut()
                {
                    for number in numbers {
                        if let Some(t) = number.as_f64() {
                            *number = json!(t + origin);
                        }
                    }
                } else {
                    absolute_times(value, origin);
                }
            }
        }
    }
    absolute_times(&mut result, origin);
    Ok(result)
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
    let mut study = json!({"machine":power::machine(),"ngspice":ng.version,"targets":{"period_ppm":58.,"envelope_time_percent":0.1,"harmonic_db":0.1,"vco_residual_db":VCO_RESIDUAL_TARGET_DB,"other_residual_db":OTHER_RESIDUAL_TARGET_DB,"provisional_d47":true},"validation":{},"groups":{},"status":"running"});
    let mut chains = Vec::new();
    for case in [Case::Plain, Case::SingleVco] {
        let setup = case.setup();
        let mut runs = Vec::new();
        for group in Group::ALL {
            match run(
                &ng,
                group,
                &setup,
                convergence::DURATION,
                RUNGS[0].options,
                &runs,
                &root,
            ) {
                Ok(run) => {
                    retain(out, &format!("L1-{}-{}", case.id(), group.id()), &run)?;
                    runs.push(run);
                }
                Err(error) => {
                    let failure = retain_failure(
                        out,
                        &root,
                        &format!("L1-{}-{}", case.id(), group.id()),
                        &error,
                    )?;
                    study["chains"][case.id()] =
                        json!({"status":"failed","group":group,"failure":failure});
                    break;
                }
            }
        }
        if runs.len() == 4 {
            study["chains"][case.id()] = json!({"status":"complete"});
            let audio_out = out.join(case.id());
            std::fs::create_dir_all(&audio_out).map_err(|e| e.to_string())?;
            export(&runs, convergence::DURATION, &audio_out)?;
        }
        chains.push(runs);
        note::write_json(&out.join("study.json"), &study)?;
    }
    for (case, runs) in [(Case::Plain, &chains[0]), (Case::SingleVco, &chains[1])] {
        study["validation"][case.id()] = validate_case(&ng, case, runs, out)?;
        note::write_json(&out.join("study.json"), &study)?;
    }
    let single = &chains[1];
    let setup = Case::SingleVco.setup();
    let driving_hz = single
        .get(1)
        .map(|run| frequency(&run.plot, &setup, "vco1_ramp"))
        .transpose()?;
    for (index, group) in Group::ALL.into_iter().enumerate() {
        if single.len() < index {
            study["groups"][group.id()] =
                json!({"error":"no complete L1 chain input; group study unavailable"});
            continue;
        }
        study["groups"][group.id()] = group_study(
            &ng,
            group,
            &setup,
            &single[..index],
            &root,
            out,
            driving_hz.unwrap_or(1.),
        )?;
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

fn group_study(
    ng: &Ngspice,
    group: Group,
    setup: &voice::Setup,
    upstream: &[Run],
    root: &Path,
    out: &Path,
    driving_hz: f64,
) -> Result<Value, String> {
    let mut measured = Vec::new();
    let mut runs = Vec::new();
    let mut entries = serde_json::Map::new();
    for chunk in RUNGS.chunks(2) {
        let results = std::thread::scope(|scope| {
            let jobs = chunk
                .iter()
                .map(|rung| {
                    scope.spawn(move || {
                        run(
                            ng,
                            group,
                            setup,
                            convergence::DURATION,
                            rung.options,
                            upstream,
                            root,
                        )
                    })
                })
                .collect::<Vec<_>>();
            jobs.into_iter()
                .map(|job| job.join().map_err(|_| "group worker panicked".to_string()))
                .collect::<Result<Vec<_>, _>>()
        })?;
        for (rung, result) in chunk.iter().zip(results) {
            match result {
                Ok(run) => {
                    retain(out, &format!("{}-{}", rung.label, group.id()), &run)?;
                    let values = measure(
                        group,
                        &run.plot,
                        setup,
                        convergence::DURATION,
                        rung.options.maximum_step_seconds,
                        Some(driving_hz),
                    );
                    entries.insert(rung.label.into(),json!({"run":run.record,"start_guard":readiness(group,&run.plot,setup.key_on_seconds),"measures":values.as_ref().map(|m|&m.values)}));
                    measured.push(values);
                    runs.push(Some(run));
                }
                Err(error) => {
                    let failure = retain_failure(
                        out,
                        root,
                        &format!("{}-{}", rung.label, group.id()),
                        &error,
                    )?;
                    entries.insert(rung.label.into(), json!({"error":error,"failure":failure}));
                    measured.push(Err(error));
                    runs.push(None);
                }
            }
            note::write_json(
                &out.join(format!("{}-study.json", group.id())),
                &json!({"inputs":"fixed L1 single-VCO chain; all upstream accepted points","rungs":entries}),
            )?;
        }
    }
    let baseline = &measured[4];
    let mut chosen = None;
    let mut preview = None;
    for (i, rung) in RUNGS.iter().enumerate() {
        let comparison = baseline.as_ref().map_err(Clone::clone).and_then(|a| {
            measured[i]
                .as_ref()
                .map_err(Clone::clone)
                .and_then(|b| compare(a, b, group, setup))
        });
        entries.get_mut(rung.label).ok_or("missing rung")?["comparison_to_L3e"] = json!(comparison);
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
                    ng,
                    group,
                    setup,
                    rung.options,
                    upstream,
                    (root, out, rung.label),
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
    let result = json!({"inputs":"fixed L1 single-VCO chain; all upstream accepted points","rungs":entries,"reference_options":chosen,"preview_options":preview});
    note::write_json(&out.join(format!("{}-study.json", group.id())), &result)?;
    Ok(result)
}

pub fn execute_group_study(group: Group, out: &Path) -> Result<(), String> {
    let ng = Ngspice::find().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let setup = Case::SingleVco.setup();
    let root = out.join("cache");
    let mut upstream = Vec::new();
    for parent in Group::ALL.into_iter().take_while(|g| *g != group) {
        upstream.push(run(
            &ng,
            parent,
            &setup,
            convergence::DURATION,
            RUNGS[0].options,
            &upstream,
            &root,
        )?);
    }
    let driving = if matches!(group, Group::Control | Group::Oscillators) {
        1.
    } else {
        frequency(&upstream[1].plot, &setup, "vco1_ramp")?
    };
    group_study(&ng, group, &setup, &upstream, &root, out, driving)?;
    Ok(())
}

fn retain_failure(out: &Path, root: &Path, label: &str, error: &str) -> Result<Value, String> {
    let path = Path::new(error.rsplit("; ").next().unwrap_or(""));
    let mut record = json!({"error":error});
    if path.starts_with(root) && path.join("failed.json").is_file() {
        record = serde_json::from_str(
            &std::fs::read_to_string(path.join("failed.json")).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        let dir = out.join(label);
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        std::fs::copy(path.join("ngspice.log"), dir.join("ngspice.log"))
            .map_err(|e| e.to_string())?;
        note::write_json(&dir.join("run.json"), &record)?;
    }
    Ok(record)
}

fn validate_case(ng: &Ngspice, case: Case, runs: &[Run], out: &Path) -> Result<Value, String> {
    let whole_dir = out.join(format!("whole-L1-{}", case.id()));
    let whole = convergence::run(ng, case, RUNGS[0].options, &whole_dir)?;
    let plot = read_plot(&whole_dir)?;
    let setup = case.setup();
    let hz = frequency(&plot, &setup, "vco1_ramp")?;
    let chain_hz = runs
        .get(1)
        .map(|r| frequency(&r.plot, &setup, "vco1_ramp"))
        .transpose()?;
    let mut comparisons = serde_json::Map::new();
    for run in runs {
        let group = run.group;
        if case == Case::Plain && group != Group::Control {
            continue;
        }
        let a = measure(group, &plot, &setup, convergence::DURATION, 2e-6, Some(hz))?;
        let b = measure(
            group,
            &run.plot,
            &setup,
            convergence::DURATION,
            2e-6,
            chain_hz,
        )?;
        comparisons.insert(group.id().into(),json!({"whole":a.values,"chain":b.values,"comparison":compare(&a,&b,group,&setup)?,"chain_start_guard":readiness(group,&run.plot,setup.key_on_seconds)}));
    }
    let mut periods = Vec::new();
    if let Some(oscillators) = runs.get(1) {
        for node in ["vco1_ramp", "vco2_ramp"] {
            let a = 1. / frequency(&plot, &setup, node)?;
            let b = 1. / frequency(&oscillators.plot, &setup, node)?;
            periods.push(json!({"node":node,"whole_period_seconds":a,"chain_period_seconds":b,"error_ppm":relative(a,b,1e6)?}));
        }
    }
    let mut cut_voltages = serde_json::Map::new();
    if let Some(control) = runs.first() {
        let at = setup.key_on_seconds + 0.06;
        for node in Group::Control.outputs() {
            let a = measurements::voltage_at(&plot, node, at)?;
            let b = measurements::voltage_at(&control.plot, node, at)?;
            cut_voltages.insert(
                (*node).into(),
                json!({"at_seconds":at,"whole_volts":a,"chain_volts":b,"difference_volts":b-a}),
            );
        }
    }
    Ok(
        json!({"comparisons":comparisons,"periods":periods,"whole_start_guard":whole.startup,"cut_voltages":cut_voltages,"missing_groups":Group::ALL.iter().filter(|g|!runs.iter().any(|r|r.group==**g)).collect::<Vec<_>>()}),
    )
}

/// Read-only reanalysis of completed prefixes. It never starts a new rung
/// and cannot turn an incomplete chain into a validation pass.
pub fn analyse_available(out: &Path) -> Result<(), String> {
    let ng = Ngspice::find().map_err(|e| e.to_string())?;
    let root = out.join("cache");
    let mut study = if out.join("study.json").exists() {
        serde_json::from_str(
            &std::fs::read_to_string(out.join("study.json")).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?
    } else {
        json!({"machine":power::machine(),"ngspice":ng.version,"validation":{},"groups":{},"chains":{},"status":"incomplete"})
    };
    for case in [Case::Plain, Case::SingleVco] {
        let setup = case.setup();
        let mut runs = Vec::new();
        for group in Group::ALL {
            let (_, _, work) = prepare(
                &ng,
                group,
                &setup,
                convergence::DURATION,
                RUNGS[0].options,
                &runs,
                &root,
            )?;
            if !work.join("complete.json").is_file() && !work.join("failed.json").is_file() {
                break;
            }
            match run(
                &ng,
                group,
                &setup,
                convergence::DURATION,
                RUNGS[0].options,
                &runs,
                &root,
            ) {
                Ok(run) => {
                    retain(out, &format!("L1-{}-{}", case.id(), group.id()), &run)?;
                    runs.push(run);
                }
                Err(error) => {
                    study["chains"][case.id()] = json!({"status":"failed","group":group,"failure":retain_failure(out,&root,&format!("L1-{}-{}",case.id(),group.id()),&error)?});
                    break;
                }
            }
        }
        let settings = out.join(format!("whole-L1-{}/settings.json", case.id()));
        if settings.is_file() {
            let settings: Value = serde_json::from_str(
                &std::fs::read_to_string(settings).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;
            if settings["status"] == "complete" {
                study["validation"][case.id()] = validate_case(&ng, case, &runs, out)?;
            }
        }
    }
    for group in Group::ALL {
        let path = out.join(format!("{}-study.json", group.id()));
        if path.is_file() {
            study["groups"][group.id()] = serde_json::from_str::<Value>(
                &std::fs::read_to_string(path).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;
        }
    }
    note::write_json(&out.join("study.json"), &study)
}

#[cfg(test)]
mod cut_selection_tests {
    use super::*;
    #[test]
    fn requested_cut_parts_must_exist_in_the_selected_build() {
        let setup = voice::Setup {
            build: circuit::Build::KLM307,
            ..Default::default()
        };
        assert!(
            selected(&setup, Section::HighPass, &["VR20", "R100"])
                .expect_err("missing R100")
                .contains("R100")
        );
        assert!(selected(&setup, Section::HighPass, &["VR20"]).is_ok());
    }
}
