//! The typed voice as wired, with unpatched normals and ideal rails.
use crate::{audio, models, netlist, pitch, power};
use ms20_circuit::{Panel, Trims, circuit, part::Section};
use plugin_kit_spice::{Ngspice, Plot};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{fmt::Write, path::Path};

/// D29: the permanent signal connections of the plain, unpatched voice.
pub const SECTIONS: [Section; 13] = [
    Section::Keyboard,
    Section::Vco1,
    Section::Vco2,
    Section::Ring,
    Section::Mixer,
    Section::TotalModulation,
    Section::HighPass,
    Section::LowPass,
    Section::VcaOutput,
    Section::Eg1,
    Section::Eg2,
    Section::ModulationGenerator,
    Section::ModulationVca,
];

/// Endpoint sections for connectivity selection. Jack wiring and switched
/// normal removal belong to the later documented-patch netlist builder.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Cable {
    pub ends: [Section; 2],
}

/// Include the plain voice and every section reachable through patch cables.
/// A cable between two otherwise disconnected modules does not join the voice.
/// Ideal rails and ground never make a section reachable (D4 and D29).
pub fn sections(cables: &[Cable]) -> Result<Vec<Section>, String> {
    if cables.iter().any(|c| c.ends.contains(&Section::Power)) {
        return Err("the voice's ideal rails cannot be patched to the supply section".into());
    }
    let mut selected = SECTIONS.to_vec();
    loop {
        let previous = selected.len();
        for cable in cables {
            if cable.ends.iter().any(|s| selected.contains(s)) {
                for section in cable.ends {
                    if !selected.contains(&section) {
                        selected.push(section);
                    }
                }
            }
        }
        if selected.len() == previous {
            return Ok(selected);
        }
    }
}
pub const OPTIONS: &str = ".options method=gear maxord=2";
pub const PREVIOUS_NOTE_HOLD: f64 = 0.020;
pub const CONTACT_EDGE: f64 = 10e-6;
pub const PREVIOUS_NOTE_RELEASED: f64 = PREVIOUS_NOTE_HOLD + CONTACT_EDGE;
pub const GATE_DURATION: f64 = PREVIOUS_NOTE_RELEASED + pitch::DURATION;
pub const SAVED: &[&str] = &[
    "vp",
    "vn",
    "raw",
    "keyboard_cv",
    "keyboard_key_storage",
    "keyboard_key_hold_gate",
    "keyboard_trigger",
    "keyboard_normal_trigger",
    "vco1_cv",
    "vco2_cv",
    "vco1_ramp",
    "vco2_ramp",
    "wave1",
    "wave2",
    "mixed",
    "exp_control",
    "to_vcf",
    "hp_out",
    "lp_out",
    "filter_negative",
    "signal_output",
    "eg1_trigger",
    "eg1_reverse",
    "eg1_negative",
    "eg1_vco",
    "eg1_j12",
    "eg1_mvca",
    "eg2_trigger",
    "eg2_vca",
    "eg2_vcf",
    "eg2_reverse",
    "mg_triangle",
    "mg_pulse",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Setup {
    pub panel: Panel,
    pub trims: Trims,
    pub key: usize,
    pub key_on_seconds: f64,
    pub key_duration_seconds: f64,
    /// D23: no kick unless the released-key startup leaves this VCO at equilibrium.
    pub vco_kick_seconds: [Option<f64>; 2],
}
impl Default for Setup {
    fn default() -> Self {
        // Controls::default() and Trims::default() in the archive at 2c66ae6.
        // These are isolated, provisional trim solutions, not a calibration of
        // the reviewed transcription and its data-sheet device models.
        let mut panel = Panel::default();
        panel.high_pass.cutoff = 0.0;
        panel.low_pass.cutoff = 1.0;
        panel.volume = 0.1;
        panel.eg2.sustain = 1.0;
        Self {
            panel,
            trims: Trims {
                keyboard_ratio: 0.48486328125,
                keyboard_null: 0.241943359375,
                one_pitch: 0.389385714671,
                one_null: 0.0,
                two_pitch: 0.266937808247,
                two_null: 0.0,
                high_pass_cutoff: 0.515991210938,
                low_pass_cutoff: 0.516015625,
                sample_hold_null: 0.328125,
                modulation_vca: 0.359375,
                noise: 0.762_506_639_402_812_7,
                ..Trims::default()
            },
            key: 24,
            key_on_seconds: PREVIOUS_NOTE_RELEASED + 0.05,
            key_duration_seconds: 0.5,
            vco_kick_seconds: [None, None],
        }
    }
}

pub fn deck(setup: &Setup) -> Result<String, String> {
    deck_for_duration(setup, pitch::DURATION)
}

pub fn deck_for_duration(setup: &Setup, duration: f64) -> Result<String, String> {
    if setup.key > 36
        || !setup.key_on_seconds.is_finite()
        || setup.key_on_seconds <= PREVIOUS_NOTE_RELEASED + 1e-3
        || !setup.key_duration_seconds.is_finite()
        || setup.key_duration_seconds <= 0.05
        || setup.vco_kick_seconds.iter().flatten().any(|t| {
            !t.is_finite() || *t <= PREVIOUS_NOTE_RELEASED || *t + 30e-6 >= setup.key_on_seconds
        })
    {
        return Err(
            "voice bench requires key 0..=36, settling, and a hold longer than 50 ms".into(),
        );
    }
    let mut s = format!("MS-20 typed connected plain voice\n.temp 25\n{OPTIONS}\n");
    s.push_str(&models::library());
    for (rail, volts) in circuit::RAILS {
        writeln!(s, "v_rail_{rail} {rail} 0 {volts}").expect("write a string");
    }
    for section in sections(&[])? {
        let parts = if section == Section::Keyboard && setup.key != 24 {
            let mut parts = circuit::keyboard::parts_for_keys(
                &setup.panel,
                &setup.trims,
                circuit::keyboard::Ladder::DrawingRegular18,
                &[24, setup.key],
            );
            for part in &mut parts {
                if part.refdes == format!("KEY{}", setup.key) {
                    part.nodes[2] = "note_target".into();
                }
            }
            parts
        } else {
            circuit::section(section, &setup.panel, &setup.trims)?
        };
        s.push_str(&netlist::elements(&parts)?);
    }
    let on = setup.key_on_seconds;
    let off = on + setup.key_duration_seconds;
    // D28 holds the previous note through 20 ms of transient, so C6 can
    // settle through its own JFET regardless of the operating point's state.
    // Finite contact edges as in the typed pitch bench. No .ic or UIC.
    if setup.key == 24 {
        writeln!(s, "v_note_key key_pressed 0 PWL(0 5 20m 5 20.01m 0 {on:.12e} 0 {:.12e} 5 {off:.12e} 5 {:.12e} 0)", on + CONTACT_EDGE, off + CONTACT_EDGE).expect("write a string");
    } else {
        writeln!(s, "v_note_previous key_pressed 0 PWL(0 5 20m 5 20.01m 0)\nv_note_key note_target 0 PWL(0 0 {on:.12e} 0 {:.12e} 5 {off:.12e} 5 {:.12e} 0)", on + CONTACT_EDGE, off + CONTACT_EDGE).expect("write a string");
    }
    for ((name, node), kick) in [("vco1", "vco1_ramp"), ("vco2", "vco2_ramp")]
        .into_iter()
        .zip(setup.vco_kick_seconds)
    {
        if let Some(t) = kick {
            writeln!(
                s,
                "i_note_{name}_kick 0 {node} PWL(0 0 {t:.12e} 0 {:.12e} 1u {:.12e} 1u {:.12e} 0)",
                t + 10e-6,
                t + 20e-6,
                t + 30e-6
            )
            .expect("write a string");
        }
    }
    // J15 has no normal contact: the drawn EG1 distribution branch and
    // modulation VCA control input share eg1_mvca directly.
    // No noise fixture in the plain voice: SW1 selects saw, and the noise
    // section has no cable or signal connection to this patch (D29).
    if !duration.is_finite() || duration <= 0.0 {
        return Err("invalid voice duration".into());
    }
    writeln!(
        s,
        ".save {}",
        SAVED
            .iter()
            .map(|n| format!("v({n})"))
            .collect::<Vec<_>>()
            .join(" ")
    )
    .expect("write a string");
    Ok(s)
}

pub fn validate(plot: &Plot, duration: f64) -> Result<(), String> {
    validate_with_step(plot, duration, 2e-6)
}

pub fn validate_with_step(plot: &Plot, duration: f64, maximum_step: f64) -> Result<(), String> {
    power::validate_plots(std::slice::from_ref(plot), 1)?;
    audio::validate_with_step(plot, duration, maximum_step)?;
    for name in SAVED {
        plot.get(name)
            .ok_or_else(|| format!("missing voice vector {name}"))?;
    }
    for (name, expected) in circuit::RAILS {
        if plot
            .get(name)
            .ok_or("missing rail")?
            .iter()
            .any(|v| (*v - expected).abs() > 1e-9)
        {
            return Err(format!("{name} differs from its ideal rail"));
        }
    }
    Ok(())
}

/// D31 accepts only the ordered, completed operating-point homotopy.
/// The rawfile still has to pass the full duration, finite-vector and rail guards.
pub fn validate_log(log: &str) -> Result<&'static str, String> {
    const DYNAMIC_START: &str = "Note: Starting dynamic gmin stepping";
    const DYNAMIC_DONE: &str = "Note: Dynamic gmin stepping completed";
    const DYNAMIC_FAILED: &str = "Warning: Dynamic gmin stepping failed";
    const TRUE_START: &str = "Note: Starting true gmin stepping";
    const TRUE_DONE: &str = "Note: True gmin stepping completed";
    const TRUE_FAILED: &str = "Warning: True gmin stepping failed";
    const SOURCE_START: &str = "Note: Starting source stepping";
    const SOURCE_DONE: &str = "Note: Source stepping completed";
    const SOURCE_FAILED: &str = "Warning: source stepping failed";
    const TRANSIENT_START: &str = "Note: Transient op started";
    const TRANSIENT_DONE: &str = "Note: Transient op finished successfully";
    let known = [
        DYNAMIC_START,
        DYNAMIC_DONE,
        DYNAMIC_FAILED,
        TRUE_START,
        TRUE_DONE,
        TRUE_FAILED,
        SOURCE_START,
        SOURCE_DONE,
        SOURCE_FAILED,
        TRANSIENT_START,
        TRANSIENT_DONE,
    ];
    let mut stages = Vec::new();
    for line in log.lines().map(str::trim).filter(|line| !line.is_empty()) {
        if known.contains(&line) {
            stages.push(line);
            continue;
        }
        let lower = line.to_ascii_lowercase();
        if [
            "warning",
            "error",
            "singular matrix",
            "timestep too small",
            "aborted",
            "unknown model",
            "unknown subckt",
            "could not find",
            "no such vector",
            "iteration limit reached",
            "doanalyses:",
            "stepping",
            "transient op",
        ]
        .iter()
        .any(|bad| lower.contains(bad))
        {
            return Err(format!("unaccepted voice diagnostic: {line}"));
        }
        if line
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(|word| word.eq_ignore_ascii_case("nan"))
        {
            return Err("nonfinite voice diagnostic".into());
        }
    }
    let paths: &[(&str, &[&str])] = &[
        ("direct", &[]),
        ("dynamic gmin stepping", &[DYNAMIC_START, DYNAMIC_DONE]),
        (
            "true gmin stepping",
            &[DYNAMIC_START, DYNAMIC_FAILED, TRUE_START, TRUE_DONE],
        ),
        (
            "source stepping",
            &[
                DYNAMIC_START,
                DYNAMIC_FAILED,
                TRUE_START,
                TRUE_FAILED,
                SOURCE_START,
                SOURCE_DONE,
            ],
        ),
        (
            "transient operating-point fallback",
            &[
                DYNAMIC_START,
                DYNAMIC_FAILED,
                TRUE_START,
                TRUE_FAILED,
                SOURCE_START,
                SOURCE_FAILED,
                TRANSIENT_START,
                TRANSIENT_DONE,
            ],
        ),
    ];
    let path = paths
        .iter()
        .find(|(_, expected)| *expected == stages)
        .map(|(path, _)| *path)
        .ok_or("voice operating-point homotopy is out of order or incomplete")?;
    if !log
        .lines()
        .any(|line| line.trim() == "Initial Transient Solution")
        || !log.lines().any(|line| line.trim() == "ngspice-47 done")
    {
        return Err("voice transient did not start and finish normally".into());
    }
    Ok(path)
}

/// The lab's CPU bound wraps the executable; the kit still owns process
/// scheduling, its four machine-wide slots, timing lock, and rawfile reader.
/// A limit is applied to each ngspice process, not to a wall-clock interval.
#[cfg(unix)]
pub fn bounded(ng: &Ngspice, work: &Path, cpu_seconds: u64) -> Result<Ngspice, String> {
    use std::os::unix::fs::PermissionsExt;
    if cpu_seconds == 0 {
        return Err("zero CPU limit".into());
    }
    std::fs::create_dir_all(work).map_err(|e| e.to_string())?;
    let wrapper = work
        .canonicalize()
        .map_err(|e| e.to_string())?
        .join("ngspice-bounded.sh");
    let executable = ng
        .path
        .to_str()
        .ok_or("ngspice path is not UTF-8")?
        .replace('\'', "'\\''");
    std::fs::write(
        &wrapper,
        format!("#!/bin/bash\nulimit -t {cpu_seconds} || exit 1\nexec '{executable}' \"$@\"\n"),
    )
    .map_err(|e| e.to_string())?;
    std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o700))
        .map_err(|e| e.to_string())?;
    Ok(Ngspice {
        path: wrapper,
        version: ng.version.clone(),
    })
}
#[cfg(not(unix))]
pub fn bounded(_: &Ngspice, _: &Path, _: u64) -> Result<Ngspice, String> {
    Err("this bounded first-note command requires Unix ulimit -t".into())
}

pub fn run(
    ng: &Ngspice,
    setup: &Setup,
    duration: f64,
    work: &Path,
    cpu_seconds: u64,
) -> Result<Plot, String> {
    run_deck(
        ng,
        &deck_for_duration(setup, duration)?,
        duration,
        2e-6,
        work,
        cpu_seconds,
    )
}

/// A convergence deck changes only the stated panel, key timing and solver settings.
pub fn run_deck(
    ng: &Ngspice,
    deck: &str,
    duration: f64,
    maximum_step: f64,
    work: &Path,
    cpu_seconds: u64,
) -> Result<Plot, String> {
    if ng.version != plugin_kit_spice::REFERENCE {
        return Err("voice requires ngspice 47".into());
    }
    if !duration.is_finite() || duration <= 0.0 {
        return Err("invalid voice duration".into());
    }
    let ng = bounded(ng, work, cpu_seconds)?;
    // The kit changes into this directory before passing deck and log paths.
    let absolute_work = work.canonicalize().map_err(|e| e.to_string())?;
    let work = absolute_work.as_path();
    if !maximum_step.is_finite() || maximum_step <= 0.0 {
        return Err("invalid maximum step".into());
    }
    let analysis =
        format!("tran {maximum_step:.12e} {duration:.12e} 0 {maximum_step:.12e}\nrusage all");
    let result = ng.run(deck, &[&analysis], work);
    let log = std::fs::read_to_string(work.join("ngspice.log")).map_err(|e| e.to_string())?;
    let path = validate_log(&log)?;
    let mut plots = match result {
        Ok(plots) => plots,
        // The pinned kit predates D31 and rejects these three warnings even
        // when ngspice's transient operating-point fallback completes. Keep
        // its process, slots and lock unchanged; accept only this exact error
        // after checking the complete log, then read the existing rawfile.
        Err(plugin_kit_spice::Error::Simulator(error))
            if path == "transient operating-point fallback"
                && error
                    == "Warning: Dynamic gmin stepping failed\nWarning: True gmin stepping failed\nWarning: source stepping failed" =>
        {
            plugin_kit_spice::parse_raw(
                &std::fs::read(work.join("plot0.raw")).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?
        }
        Err(error) => return Err(error.to_string()),
    };
    if plots.len() != 1 {
        return Err("missing or extra voice transient".into());
    }
    let plot = plots.remove(0);
    validate_with_step(&plot, duration, maximum_step)?;
    Ok(plot)
}

/// Hash-addressed notes use the same D28 builder and D31 runner as uncached notes.
/// Cache reads recheck the exact log gate and all transient guards.
pub fn run_cached(ng: &Ngspice, setup: &Setup, duration: f64, root: &Path) -> Result<Plot, String> {
    if !ng.path.is_file() || ng.version != plugin_kit_spice::REFERENCE {
        return Err("cached voice requires an existing ngspice 47 executable".into());
    }
    let deck = deck_for_duration(setup, duration)?;
    let key = Sha256::digest(format!(
        "{}\n{}\n{deck}\n{duration:.12e}\n2e-6",
        ng.version,
        power::machine()
    ))
    .iter()
    .map(|b| format!("{b:02x}"))
    .collect::<String>();
    let work = root.join(key);
    std::fs::create_dir_all(&work).map_err(|e| e.to_string())?;
    let cache_lock = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(work.join("cache.lock"))
        .map_err(|e| e.to_string())?;
    cache_lock.lock().map_err(|e| e.to_string())?;
    let plot = if work.join("complete").is_file() {
        validate_log(
            &std::fs::read_to_string(work.join("ngspice.log")).map_err(|e| e.to_string())?,
        )?;
        let mut plots = plugin_kit_spice::parse_raw(
            &std::fs::read(work.join("plot0.raw")).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        if plots.len() != 1 {
            return Err("cached note has wrong plot count".into());
        }
        plots.remove(0)
    } else {
        run_deck(ng, &deck, duration, 2e-6, &work, 1200)
            .map_err(|e| format!("{e}; {}", work.display()))?
    };
    validate(&plot, duration)?;
    std::fs::write(
        work.join("complete"),
        format!("{} on {}", ng.version, power::machine()),
    )
    .map_err(|e| e.to_string())?;
    Ok(plot)
}

pub fn five_ms(ng: &Ngspice, root: &Path) -> Result<Plot, String> {
    run(ng, &Setup::default(), GATE_DURATION, root, 120)
}
