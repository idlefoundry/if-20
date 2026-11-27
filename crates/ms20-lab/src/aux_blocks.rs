//! Short KLM-128 and KLM-129 benches. No power-on simulation or calibrated reference.
use crate::{models, netlist, pitch, power};
use ms20_circuit::{Panel, Trims, circuit, part::Section};
use plugin_kit_spice::{Ngspice, Plot};
use std::{fmt::Write, path::Path};

pub const SECTIONS: [Section; 5] = [
    Section::Noise,
    Section::SampleHold,
    Section::ModulationVca,
    Section::Wheel,
    Section::ExternalSignalProcessor,
];
pub const NOISE_SEED: u64 = 19_800_120;
pub const NOISE_RATE: f64 = 192_000.0;
/// An uncalibrated source amplitude, pending the noise adjustment and a real unit.
pub const NOISE_STD_VOLTS: f64 = 3.5e-3;

/// Seeded Gaussian knots, FIR low-pass at 20 kHz, inline voltage in series with breakdown.
/// 63 Hann-windowed sinc taps suppress out-of-band knots; linear PWL interpolation remains
/// an approximation with spectral images, not an ideal continuous band limit.
pub fn noise_voltage(duration: f64) -> Result<String, String> {
    if !duration.is_finite() || duration <= 0.0 || duration > 120.0 {
        return Err("invalid noise duration".into());
    }
    let count = (duration * NOISE_RATE).ceil() as usize + 2;
    let mut state = NOISE_SEED;
    let mut uniform = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        ((state >> 11) as f64 + 0.5) / 9_007_199_254_740_992.0
    };
    let mut samples = Vec::with_capacity(count + 63);
    while samples.len() < count + 63 {
        let radius = (-2.0 * uniform().ln()).sqrt();
        let angle = std::f64::consts::TAU * uniform();
        samples.extend([radius * angle.cos(), radius * angle.sin()]);
    }
    let fc = 20_000.0 / NOISE_RATE;
    let taps: Vec<_> = (0..63)
        .map(|i| {
            let x = f64::from(i) - 31.0;
            let sinc = if x == 0.0 {
                2.0 * fc
            } else {
                (std::f64::consts::TAU * fc * x).sin() / (std::f64::consts::PI * x)
            };
            sinc * 0.5 * (1.0 - (std::f64::consts::TAU * f64::from(i) / 62.0).cos())
        })
        .collect();
    let rms = taps.iter().map(|v| v * v).sum::<f64>().sqrt();
    let mut text = String::from("v_noise_series noise_junction 0 PWL(\n");
    for i in 0..=count {
        let v = taps
            .iter()
            .enumerate()
            .map(|(j, h)| h * samples[i + j])
            .sum::<f64>()
            * NOISE_STD_VOLTS
            / rms;
        writeln!(text, "+ {:.17e} {v:.17e}", i as f64 / NOISE_RATE).expect("write string");
    }
    text.push_str("+ )\n");
    Ok(text)
}
pub fn deck(section: Section, panel: &Panel, trims: &Trims) -> Result<String, String> {
    if !SECTIONS.contains(&section) {
        return Err("auxiliary section required".into());
    }
    let mut s = String::from(
        "MS-20 typed auxiliary section, ideal rails\n.temp 25\n.options method=gear maxord=2\n",
    );
    s.push_str(&models::library());
    for (name, v) in circuit::RAILS {
        writeln!(s, "v_rail_{name} {name} 0 {v}").expect("write string");
    }
    s.push_str(&netlist::elements(&circuit::section(
        section, panel, trims,
    )?)?);
    match section {
        Section::Noise => s.push_str(&noise_voltage(pitch::DURATION)?),
        Section::SampleHold => s.push_str("v_fixture_signal sh_input 0 SIN(0 1 500)\nv_fixture_clock sh_clock 0 PWL(0 0 1m 0 1.01m 5 3m 5 3.01m 0)\n"),
        Section::ModulationVca => s.push_str("v_fixture_signal mvca_input 0 SIN(0 1 500)\nv_fixture_control eg1_mvca 0 PWL(0 0 1m 0 1.01m 5)\n"),
        Section::Wheel => (),
        Section::ExternalSignalProcessor => {
            s.push_str("v_fixture_signal esp_input 0 SIN(0 .001 500)\n");
        }
        _ => unreachable!(),
    }
    Ok(s)
}
pub fn run(ng: &Ngspice, section: Section, root: &Path) -> Result<Plot, String> {
    let deck = deck(section, &Panel::default(), &Trims::default())?;
    let mut plots = if section == Section::ExternalSignalProcessor {
        run_esp_cached(ng, &deck, &["tran 2u 5m 0 2u"], root)?
    } else {
        power::run_cached(ng, &deck, &["tran 2u 5m 0 2u"], root)?
    };
    let p = plots.remove(0);
    pitch::validate_transient(&p)?;
    Ok(p)
}

/// Admit only the lead's accepted, ordered gmin failures recovered by source stepping.
/// No singular-matrix warning, other warning, error or incomplete recovery is accepted.
pub fn validate_esp_log(log: &str) -> Result<(), String> {
    let mut recovery = 0;
    for line in log.lines().map(str::trim).filter(|l| !l.is_empty()) {
        match line {
            "Warning: Dynamic gmin stepping failed" if recovery == 0 => {
                recovery = 1;
                continue;
            }
            "Warning: True gmin stepping failed" if recovery == 1 => {
                recovery = 2;
                continue;
            }
            "Note: Starting source stepping" if recovery == 2 => {
                recovery = 3;
                continue;
            }
            "Note: Source stepping completed" if recovery == 3 => {
                recovery = 4;
                continue;
            }
            _ => (),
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
            "stepping failed",
        ]
        .iter()
        .any(|bad| lower.contains(bad))
        {
            return Err(format!("unaccepted ESP diagnostic: {line}"));
        }
        if recovery != 0
            && (lower.contains("starting source stepping")
                || lower.contains("source stepping completed"))
        {
            return Err(format!("out-of-order ESP recovery: {line}"));
        }
        if line
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(|s| s.eq_ignore_ascii_case("nan"))
        {
            return Err("nonfinite ESP diagnostic".into());
        }
    }
    if recovery != 0 && recovery != 4 {
        return Err("ESP source recovery did not complete".into());
    }
    for method in ["dynamic gmin", "true gmin", "source"] {
        let start = format!("note: starting {method} stepping");
        let complete = format!("note: {method} stepping completed");
        let mut stepping = false;
        for line in log.lines().map(|l| l.trim().to_ascii_lowercase()) {
            if line == start {
                if stepping {
                    return Err("ESP stepping started twice".into());
                }
                stepping = true;
            } else if line == complete {
                if !stepping {
                    return Err("ESP stepping completed without starting".into());
                }
                stepping = false;
            } else if recovery == 4 && line == format!("warning: {method} stepping failed") {
                stepping = false;
            }
        }
        if stepping {
            return Err("ESP stepping did not complete".into());
        }
    }
    if !log.lines().any(|l| l.trim() == "ngspice-47 done") {
        return Err("ESP simulator did not exit normally".into());
    }
    Ok(())
}

/// Uses the shared runner and slots unchanged, with no simulator-error recovery.
/// Check the full log, normal completion and every rawfile.
/// The policy is part of the cache key and logs are checked again on every cache read.
pub fn run_esp_cached(
    ng: &Ngspice,
    deck: &str,
    analyses: &[&str],
    root: &Path,
) -> Result<Vec<Plot>, String> {
    use sha2::{Digest, Sha256};
    if ng.version != plugin_kit_spice::REFERENCE || !ng.path.is_file() {
        return Err("ESP requires an existing ngspice 47 executable".into());
    }
    if analyses.is_empty() || !deck.contains("x_esp_ic2_b ") {
        return Err("ESP block and analysis required".into());
    }
    let key: String = Sha256::digest(format!(
        "ESP warning policy 3: exact recovered gmin sequence, no singular warnings\n{}\n{}\n{deck}\n{analyses:?}",
        ng.version,
        power::machine()
    ))
    .iter()
    .map(|b| format!("{b:02x}"))
    .collect();
    let root = if root.is_absolute() {
        root.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|e| e.to_string())?
            .join(root)
    };
    let work = root.join(key);
    if !work.join("complete").is_file() {
        ng.run(deck, analyses, &work)
            .map_err(|e| format!("{e}; {}", work.display()))?;
    }
    let log = std::fs::read_to_string(work.join("ngspice.log")).map_err(|e| e.to_string())?;
    validate_esp_log(&log)?;
    let mut plots = Vec::new();
    for i in 0..analyses.len() {
        let bytes = std::fs::read(work.join(format!("plot{i}.raw"))).map_err(|e| e.to_string())?;
        let mut p = plugin_kit_spice::parse_raw(&bytes).map_err(|e| e.to_string())?;
        if p.len() != 1 {
            return Err("ESP analysis has wrong plot count".into());
        }
        plots.push(p.remove(0));
    }
    power::validate_plots(&plots, analyses.len())?;
    std::fs::write(
        work.join("complete"),
        format!(
            "{} on {}; exact recovered gmin sequence only",
            ng.version,
            power::machine()
        ),
    )
    .map_err(|e| e.to_string())?;
    Ok(plots)
}
