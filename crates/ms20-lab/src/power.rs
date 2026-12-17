//! Standalone supply bench and measurements. One continuous transient, with
//! reservoirs checked for periodic settling before the final 200 ms window.

use crate::{models, netlist};
use ms20_circuit::{
    circuit::power::{self as circuit, C23},
    devices as dv,
};
use plugin_kit_spice::{Ngspice, Plot};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{fmt::Write, path::Path};

pub const WINDOW: f64 = 0.2;
pub const MAX_STEP: f64 = 20e-6;
pub const SETTLE_VOLTS: f64 = 1e-3;
pub const SIGNALS: [&str; 4] = ["vp", "vn", "raw", "power_raw_negative"];

/// The first voice operating point reported to this worker in docs/work/power.md.
/// These are model currents, with amplifier supply-current omissions, not real-unit draw.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Loads {
    pub positive: f64,
    pub negative: f64,
    pub raw: f64,
}
impl Default for Loads {
    fn default() -> Self {
        Self {
            positive: 84e-3,
            negative: 12e-3,
            raw: 3e-3,
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Setup {
    pub frequency_hz: f64,
    /// Inferred secondary RMS, not a voltage printed at the transformer.
    pub secondary_rms: f64,
    pub c23: C23,
    pub loads: Loads,
}
impl Default for Setup {
    fn default() -> Self {
        Self {
            frequency_hz: 50.0,
            secondary_rms: 13.5,
            c23: C23::Drawing,
            loads: Loads::default(),
        }
    }
}
impl Setup {
    pub fn validate(self) -> Result<(), String> {
        if ![50.0, 60.0].contains(&self.frequency_hz)
            || !self.secondary_rms.is_finite()
            || self.secondary_rms <= 0.0
            || [self.loads.positive, self.loads.negative, self.loads.raw]
                .iter()
                .any(|x| !x.is_finite() || *x <= 0.0)
        {
            return Err("invalid supply frequency, secondary voltage or load".into());
        }
        Ok(())
    }
}

pub fn netlist(setup: Setup) -> Result<String, String> {
    setup.validate()?;
    let mut s =
        String::from("MS-20 isolated KLM-127 OLD supply; inferred ideal secondary\n.temp 25\n");
    // ngspice defaults, with only integration method chosen for this rectifier bench.
    // These are not the voice's convergence-study settings.
    s.push_str(".options method=gear maxord=2\n");
    s.push_str(&models::diode(&dv::DRECTIFIER));
    s.push_str(&models::diode(&dv::D1S1555));
    for r in dv::REGULATORS {
        s.push_str(&models::regulator(r));
    }
    s.push_str(&netlist::elements(&circuit::parts(setup.c23))?);
    let peak = setup.secondary_rms * 2.0_f64.sqrt();
    writeln!(s, "Vsecondary_a power_ac_a 0 SIN(0 {peak:e} {})\nVsecondary_b 0 power_ac_b SIN(0 {peak:e} {})", setup.frequency_hz, setup.frequency_hz).expect("write a string");
    writeln!(
        s,
        "Rload_positive vp 0 {:e}\nRload_negative vn 0 {:e}\nRload_raw raw 0 {:e}",
        15.0 / setup.loads.positive,
        15.0 / setup.loads.negative,
        18.0 / setup.loads.raw
    )
    .expect("write a string");
    s.push_str(".save v(vp) v(vn) v(raw) v(power_raw_negative)\n");
    Ok(s)
}

/// The machine label written into evidence and cache identities. It names the
/// platform only, never the host, so published records carry no host names.
pub fn machine() -> String {
    match std::env::consts::OS {
        "linux" => "lab-linux".into(),
        "windows" => "lab-windows".into(),
        "macos" => "lab-mac".into(),
        os => format!("lab-{os}"),
    }
}

fn digest(text: &str) -> String {
    Sha256::digest(text)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

// An entry has one set of rawfiles and a completion marker. Hold the same lock
// through lookup, simulation and validation so another caller cannot remove
// or read the rawfiles while they are being produced.
pub(crate) fn lock_cache_entry(work: &Path) -> Result<std::fs::File, String> {
    std::fs::create_dir_all(work).map_err(|e| e.to_string())?;
    let lock = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(work.join("cache.lock"))
        .map_err(|e| e.to_string())?;
    lock.lock().map_err(|e| e.to_string())?;
    Ok(lock)
}

/// Cached by the complete deck, commands, simulator and machine. Invalid cache
/// contents fail; every new simulation still goes through the shared runner.
pub fn run_cached(
    ng: &Ngspice,
    deck: &str,
    analyses: &[&str],
    root: &Path,
) -> Result<Vec<Plot>, String> {
    if ng.version != plugin_kit_spice::REFERENCE {
        return Err(format!("need ngspice 47, found {}", ng.version));
    }
    let key = digest(&format!(
        "{}\n{}\n{deck}\n{analyses:?}",
        ng.version,
        machine()
    ));
    let work = root.join(key);
    let _cache_lock = lock_cache_entry(&work)?;
    let plots = if work.join("complete").is_file() {
        let mut result = Vec::new();
        for i in 0..analyses.len() {
            let bytes =
                std::fs::read(work.join(format!("plot{i}.raw"))).map_err(|e| e.to_string())?;
            let mut ps = plugin_kit_spice::parse_raw(&bytes).map_err(|e| e.to_string())?;
            if ps.len() != 1 {
                return Err("cached analysis has wrong plot count".into());
            }
            result.push(ps.remove(0));
        }
        result
    } else {
        ng.run(deck, analyses, &work)
            .map_err(|e| format!("{e}; {}", work.display()))?
    };
    validate_plots(&plots, analyses.len())?;
    std::fs::write(
        work.join("complete"),
        format!("{} on {}", ng.version, machine()),
    )
    .map_err(|e| e.to_string())?;
    Ok(plots)
}

pub fn validate_plots(plots: &[Plot], count: usize) -> Result<(), String> {
    if plots.len() != count {
        return Err("missing analysis".into());
    }
    for p in plots {
        if p.names.is_empty() {
            return Err("empty plot".into());
        }
        let unique: std::collections::HashSet<_> = p.names.iter().collect();
        if unique.len() != p.names.len() {
            return Err("ambiguous plot vectors".into());
        }
        if !p.real.is_empty() {
            let n = p.real[0].len();
            if n == 0
                || p.real.len() != p.names.len()
                || p.real
                    .iter()
                    .any(|v| v.len() != n || v.iter().any(|x| !x.is_finite()))
            {
                return Err("nonfinite or short real plot".into());
            }
        }
        if let Some(v) = p.complex.first() {
            let n = v.len();
            if n == 0
                || p.complex.len() != p.names.len()
                || p.complex.iter().any(|v| {
                    v.len() != n || v.iter().any(|(a, b)| !a.is_finite() || !b.is_finite())
                })
            {
                return Err("nonfinite or short complex plot".into());
            }
            // The shared parser also supplies each complex vector's real part.
            // Both representations must be finite, complete and consistent.
            if !p.real.is_empty()
                && p.real.iter().zip(&p.complex).any(|(re, c)| {
                    re.len() != c.len() || re.iter().zip(c).any(|(a, (b, _))| a != b)
                })
            {
                return Err("inconsistent complex and real plot".into());
            }
        } else if p.real.is_empty() {
            return Err("empty plot".into());
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Rail {
    pub dc: f64,
    pub peak_to_peak: f64,
    pub fundamental_peak: f64,
    pub minimum: f64,
    pub maximum: f64,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResultRow {
    pub setup: Setup,
    pub machine: String,
    pub ngspice: String,
    pub netlist_sha256: String,
    pub analysis: String,
    pub settled_at: f64,
    pub measured_until: f64,
    pub step_seconds: f64,
    pub positive: Rail,
    pub negative: Rail,
    pub raw: Rail,
    pub raw_negative: Rail,
    pub positive_headroom: f64,
    pub negative_headroom: f64,
    pub settling_change: f64,
}

fn series<'a>(plot: &'a Plot, name: &str, end: f64) -> Result<(&'a [f64], &'a [f64]), String> {
    validate_plots(std::slice::from_ref(plot), 1)?;
    let t = plot.get("time").ok_or("missing time")?;
    let y = plot
        .get(name)
        .ok_or_else(|| format!("missing signal {name}"))?;
    if t.len() != y.len()
        || t.len() < 2
        || !end.is_finite()
        || t[0] > 0.0
        || t[t.len() - 1] < end - 8.0 * f64::EPSILON * end.abs()
        || t.windows(2)
            .any(|w| w[1] <= w[0] || w[1] - w[0] > MAX_STEP * (1.0 + 1e-8))
    {
        return Err(format!(
            "short or inadequately sampled transient for {name}"
        ));
    }
    Ok((t, y))
}

fn points(plot: &Plot, name: &str, start: f64, end: f64) -> Result<Vec<(f64, f64)>, String> {
    if !start.is_finite() || start < 0.0 || end <= start {
        return Err("invalid measurement window".into());
    }
    let (t, y) = series(plot, name, end)?;
    let at = |x: f64| {
        let i = t.partition_point(|v| *v < x).clamp(1, t.len() - 1);
        y[i - 1] + (y[i] - y[i - 1]) * (x - t[i - 1]) / (t[i] - t[i - 1])
    };
    let mut p = vec![(start, at(start))];
    p.extend(
        t.iter()
            .copied()
            .zip(y.iter().copied())
            .filter(|(t, _)| *t > start && *t < end),
    );
    p.push((end, at(end)));
    Ok(p)
}

pub fn rail(plot: &Plot, name: &str, start: f64, end: f64, frequency: f64) -> Result<Rail, String> {
    if !frequency.is_finite() || frequency <= 0.0 {
        return Err("invalid ripple frequency".into());
    }
    let p = points(plot, name, start, end)?;
    let integral = |f: &dyn Fn(f64, f64) -> f64| {
        p.windows(2)
            .map(|w| (w[1].0 - w[0].0) * (f(w[0].0, w[0].1) + f(w[1].0, w[1].1)) / 2.0)
            .sum::<f64>()
    };
    let dc = integral(&|_, y| y) / (end - start);
    let omega = 2.0 * std::f64::consts::PI * frequency;
    let cos = 2.0 * integral(&|t, y| (y - dc) * (omega * t).cos()) / (end - start);
    let sin = 2.0 * integral(&|t, y| (y - dc) * (omega * t).sin()) / (end - start);
    let minimum = p.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
    let maximum = p.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max);
    let r = Rail {
        dc,
        peak_to_peak: maximum - minimum,
        fundamental_peak: cos.hypot(sin),
        minimum,
        maximum,
    };
    if [
        r.dc,
        r.peak_to_peak,
        r.fundamental_peak,
        r.minimum,
        r.maximum,
    ]
    .iter()
    .any(|v| !v.is_finite())
    {
        return Err("nonfinite measurement".into());
    }
    Ok(r)
}

pub fn measure(plot: &Plot, setup: Setup, end: f64) -> Result<ResultRow, String> {
    setup.validate()?;
    if !end.is_finite() || end < 0.6 {
        return Err("missing settling windows".into());
    }
    let start = end - WINDOW;
    let frequency = 2.0 * setup.frequency_hz;
    let mut rails = Vec::new();
    let mut change = 0.0_f64;
    for name in SIGNALS {
        let now = rail(plot, name, start, end, frequency)?;
        let before = rail(plot, name, start - WINDOW, start, frequency)?;
        change = change
            .max((now.dc - before.dc).abs())
            .max((now.minimum - before.minimum).abs())
            .max((now.maximum - before.maximum).abs());
        rails.push(now);
    }
    // At every raw trough, subtract that same sample's regulated voltage.
    let pos = points(plot, "raw", start, end)?;
    let neg = points(plot, "power_raw_negative", start, end)?;
    let vp = points(plot, "vp", start, end)?;
    let vn = points(plot, "vn", start, end)?;
    if pos.len() != vp.len() || neg.len() != vn.len() {
        return Err("short headroom input".into());
    }
    let pi = pos
        .iter()
        .enumerate()
        .min_by(|a, b| a.1.1.total_cmp(&b.1.1))
        .ok_or("empty raw signal")?
        .0;
    let ni = neg
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.1.total_cmp(&b.1.1))
        .ok_or("empty negative raw signal")?
        .0;
    Ok(ResultRow {
        setup,
        machine: machine(),
        ngspice: plugin_kit_spice::REFERENCE.into(),
        netlist_sha256: digest(&netlist(setup)?),
        analysis: format!("tran {MAX_STEP:e} {end:e} 0 {MAX_STEP:e}"),
        settled_at: start,
        measured_until: end,
        step_seconds: MAX_STEP,
        positive: rails[0],
        negative: rails[1],
        raw: rails[2],
        raw_negative: rails[3],
        positive_headroom: pos[pi].1 - vp[pi].1,
        negative_headroom: vn[ni].1 - neg[ni].1,
        settling_change: change,
    })
}

pub fn run(ng: &Ngspice, setup: Setup, root: &Path) -> Result<ResultRow, String> {
    let deck = netlist(setup)?;
    let mut end = 3.0 * WINDOW;
    loop {
        let command = format!("tran {MAX_STEP:e} {end:e} 0 {MAX_STEP:e}");
        let plot = run_cached(ng, &deck, &[&command], root)?.remove(0);
        let row = measure(&plot, setup, end)?;
        if row.settling_change <= SETTLE_VOLTS {
            return Ok(row);
        }
        // Re-run the whole transient with more settling, never concatenate chunks.
        end = 2.0 * (end - WINDOW) + WINDOW;
        if end > 10.0 {
            return Err(format!(
                "reservoirs have not settled: change {} V",
                row.settling_change
            ));
        }
    }
}
