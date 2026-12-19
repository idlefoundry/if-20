//! Measurements of KLM-129 from its recovered operating point and qualified device cards.
use crate::{aux, models, netlist, power};
use ms20_circuit::{
    Panel, Trims,
    circuit::{self, esp::C5},
    part::Section,
};
use plugin_kit_spice::{Ngspice, Plot};
use serde::{Deserialize, Serialize};
use std::{fmt::Write, path::Path};

fn deck(panel: &Panel, c5: C5, source: &str) -> Result<String, String> {
    let mut s = String::from(
        "MS-20 isolated typed ESP measurements\n.temp 25\n.options method=gear maxord=2\n",
    );
    s.push_str(&models::library());
    for (rail, v) in circuit::RAILS {
        writeln!(s, "v_rail_{rail} {rail} 0 {v}").expect("write string");
    }
    s.push_str(&netlist::elements(&circuit::esp::parts(
        panel,
        &Trims::default(),
        c5,
    ))?);
    s.push_str(source);
    s.push('\n');
    s.push_str(".save v(vp) v(vn) v(raw) v(esp_input) v(esp_first) v(esp_amplifier) v(esp_amplifier_out) v(esp_hp_feed) v(esp_hp_out) v(esp_lp_one) v(esp_lp_two) v(esp_filter_out) v(esp_peak) v(esp_envelope_raw) v(esp_envelope_out) v(esp_trigger_out) v(esp_cv_out) v(esp_zero_out) v(esp_inverted_out) v(esp_fv_pulse) v(esp_fv_reference) v(esp_fv_storage) v(esp_logic_12)\n");
    Ok(s)
}
/// The isolated processor's bench with `source` (one or more SPICE source lines driving
/// `esp_input`), for transients driven by arbitrary waveforms (the SPICE-to-neural dataset,
/// `ms20`'s `spice_neural_dataset` example). Saves the same vectors as the lab's own runs.
pub fn transient_deck(panel: &Panel, c5: C5, source: &str) -> Result<String, String> {
    deck(panel, c5, source)
}
pub fn ac(ng: &Ngspice, panel: &Panel, c5: C5, root: &Path) -> Result<Plot, String> {
    let s = deck(panel, c5, "v_fixture_signal esp_input 0 DC 0 AC 1")?;
    let mut p = aux::run_esp_cached(ng, &s, &["ac dec 200 1 100000"], root)?;
    let p = p.remove(0);
    validate_ac(&p)?;
    Ok(p)
}
pub fn validate_ac(p: &Plot) -> Result<(), String> {
    power::validate_plots(std::slice::from_ref(p), 1)?;
    let f = p.get("frequency").ok_or("missing frequency")?;
    if p.complex.is_empty()
        || f.len() != 1001
        || (f[0] - 1.0).abs() > 1e-9
        || (f[f.len() - 1] - 100000.0).abs() > 1e-5
        || f.windows(2).any(|w| w[1] <= w[0])
        || f.iter().enumerate().any(|(i, hz)| {
            let expected = 10.0_f64.powf(i as f64 / 200.0);
            (hz - expected).abs() > expected * 1e-9
        })
    {
        return Err("short or invalid ESP AC sweep".into());
    }
    Ok(())
}
fn magnitude(p: &Plot, name: &str) -> Result<Vec<f64>, String> {
    let v = p
        .complex_vec(name)
        .ok_or_else(|| format!("missing AC vector {name}"))?;
    let v: Vec<_> = v.iter().map(|(a, b)| a.hypot(*b)).collect();
    if v.iter().any(|v| !v.is_finite()) {
        return Err("nonfinite AC magnitude".into());
    }
    Ok(v)
}
fn nearest(p: &Plot, name: &str, hz: f64) -> Result<f64, String> {
    let f = p.get("frequency").ok_or("frequency")?;
    let v = magnitude(p, name)?;
    let i = f
        .iter()
        .enumerate()
        .min_by(|(_, a), (_, b)| (**a / hz).ln().abs().total_cmp(&(**b / hz).ln().abs()))
        .ok_or("empty sweep")?
        .0;
    Ok(v[i])
}
fn edge(f: &[f64], gain: &[f64], target: f64, rising: bool) -> Result<f64, String> {
    if f.len() != gain.len()
        || f.len() < 2
        || !target.is_finite()
        || target <= 0.0
        || f.iter().chain(gain).any(|v| !v.is_finite() || *v <= 0.0)
    {
        return Err("short edge input".into());
    }
    for (fs, gs) in f.windows(2).zip(gain.windows(2)) {
        if (rising && gs[0] < target && gs[1] >= target)
            || (!rising && gs[0] >= target && gs[1] < target)
        {
            let mix = (target.ln() - gs[0].ln()) / (gs[1].ln() - gs[0].ln());
            return Ok((fs[0].ln() + mix * (fs[1].ln() - fs[0].ln())).exp());
        }
    }
    Err("missing cutoff crossing".into())
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioRow {
    pub low_cut_fraction: f64,
    pub high_cut_fraction: f64,
    pub c5_nf: f64,
    pub first_gain_1khz: f64,
    pub amplifier_gain_1khz: f64,
    pub jack_gain_1khz: f64,
    pub low_cut_pole_hz: f64,
    pub low_cut_minus3db_hz: f64,
    pub high_cut_pole_one_hz: f64,
    pub high_cut_pole_two_hz: f64,
    pub high_cut_minus3db_hz: f64,
}
fn audio_row(p: &Plot, panel: &Panel, c5: C5) -> Result<AudioRow, String> {
    let f = p.get("frequency").ok_or("frequency")?;
    let hp = magnitude(p, "esp_hp_out")?;
    let feed = magnitude(p, "esp_hp_feed")?;
    let hp_ratio: Vec<_> = hp.iter().zip(feed).map(|(a, b)| a / b).collect();
    let lp = magnitude(p, "esp_lp_two")?;
    let lp_ratio: Vec<_> = lp.iter().zip(&hp).map(|(a, b)| a / b).collect();
    let low_r = 2000.0 + (100000.0 * (1.0 - panel.esp_low_cut)).max(0.1);
    let high_r = 2000.0 + (100000.0 * (1.0 - panel.esp_high_cut)).max(0.1);
    let c5_nf = if c5 == C5::Drawing { 150.0 } else { 15.0 };
    Ok(AudioRow {
        low_cut_fraction: panel.esp_low_cut,
        high_cut_fraction: panel.esp_high_cut,
        c5_nf,
        first_gain_1khz: nearest(p, "esp_first", 1000.0)?,
        amplifier_gain_1khz: nearest(p, "esp_amplifier", 1000.0)?,
        jack_gain_1khz: nearest(p, "esp_amplifier_out", 1000.0)?,
        low_cut_pole_hz: 1.0 / (std::f64::consts::TAU * low_r * 33e-9),
        low_cut_minus3db_hz: edge(f, &hp_ratio, 1.0 / 2.0_f64.sqrt(), true)?,
        high_cut_pole_one_hz: 1.0 / (std::f64::consts::TAU * high_r * 15e-9),
        high_cut_pole_two_hz: 1.0
            / (std::f64::consts::TAU * high_r * (c5_nf * 1e-9 * 15e-9).sqrt()),
        high_cut_minus3db_hz: edge(f, &lp_ratio, 1.0 / 2.0_f64.sqrt(), false)?,
    })
}
pub fn validate_transient(p: &Plot, duration: f64, step: f64) -> Result<(), String> {
    power::validate_plots(std::slice::from_ref(p), 1)?;
    if !duration.is_finite()
        || duration <= 0.0
        || !step.is_finite()
        || step <= 0.0
        || !p.complex.is_empty()
    {
        return Err("invalid transient specification".into());
    }
    let t = p.get("time").ok_or("missing time")?;
    if t.len() < (duration / step).floor() as usize + 1
        || t[0] != 0.0
        || (t[t.len() - 1] - duration).abs() > 1e-12
        || t.windows(2)
            .any(|w| w[1] <= w[0] || w[1] - w[0] > step * (1.0 + 1e-8))
    {
        return Err("short or coarse ESP transient".into());
    }
    for (rail, expected) in [("vp", 15.0), ("vn", -15.0), ("raw", 18.0)] {
        let v = p.get(rail).ok_or("missing rail")?;
        if v.iter().any(|v| (*v - expected).abs() > 1e-9) {
            return Err("incorrect drawing rail".into());
        }
    }
    Ok(())
}
fn window(p: &Plot, name: &str, start: f64, end: f64) -> Result<(f64, f64, f64), String> {
    let t = p.get("time").ok_or("time")?;
    let y = p.get(name).ok_or_else(|| format!("missing {name}"))?;
    if t.len() != y.len()
        || t.len() < 2
        || !start.is_finite()
        || !end.is_finite()
        || start >= end
        || t[0] > start
        || t[t.len() - 1] < end
    {
        return Err("short window".into());
    }
    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    let mut integral = 0.0;
    let mut elapsed = 0.0;
    for (ts, ys) in t.windows(2).zip(y.windows(2)) {
        if ys.iter().any(|v| !v.is_finite()) {
            return Err("nonfinite window".into());
        }
        let a = ts[0].max(start);
        let b = ts[1].min(end);
        if b > a {
            let interp = |x: f64| ys[0] + (ys[1] - ys[0]) * (x - ts[0]) / (ts[1] - ts[0]);
            let ya = interp(a);
            let yb = interp(b);
            lo = lo.min(ya).min(yb);
            hi = hi.max(ya).max(yb);
            integral += (ya + yb) * 0.5 * (b - a);
            elapsed += b - a;
        }
    }
    if (elapsed - (end - start)).abs() > 1e-9 || !lo.is_finite() || !hi.is_finite() {
        return Err("incomplete window".into());
    }
    Ok((integral / elapsed, lo, hi))
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BurstRow {
    pub input_peak_v: f64,
    pub amplifier_peak_v: f64,
    pub envelope_peak_v: f64,
    pub trigger_rest_v: f64,
    pub trigger_active_v: f64,
    pub trigger_released_v: f64,
    pub acquisition_seconds: f64,
    pub discharge_tau_seconds: f64,
}
pub fn burst(ng: &Ngspice, root: &Path) -> Result<BurstRow, String> {
    let panel = Panel::default();
    // The default control setting keeps the same DC circuit as the 5 ms bench.
    // The finite PWL tone begins and ends at zero crossings.
    let mut stimulus = String::from("v_fixture_signal esp_input 0 PWL(0 0\n");
    for i in 0..=20000 {
        let time = 0.02 + f64::from(i) * 5e-6;
        let value = if i == 0 || i == 20000 {
            0.0
        } else {
            0.4 * (std::f64::consts::TAU * 500.0 * (time - 0.02)).sin()
        };
        writeln!(stimulus, "+ {time:.17e} {value:.17e}").expect("write string");
    }
    stimulus.push_str("+ )\n");
    let s = deck(&panel, C5::Drawing, &stimulus)?;
    let mut p = aux::run_esp_cached(ng, &s, &["tran 5u 300m 0 5u"], root)?;
    let p = p.remove(0);
    validate_transient(&p, 0.3, 5e-6)?;
    let env = window(&p, "esp_envelope_out", 0.10, 0.12)?.2;
    let time = p.get("time").ok_or("time")?;
    let e = p.get("esp_envelope_out").ok_or("envelope")?;
    let acquisition = time
        .iter()
        .zip(e)
        .find(|(t, v)| **t >= 0.02 && **v >= env * 0.9)
        .ok_or("no envelope attack")?
        .0
        - 0.02;
    let at = |t: f64| -> Result<f64, String> {
        let i = time.partition_point(|v| *v < t);
        if i == 0 || i >= time.len() {
            return Err("missing interpolation".into());
        }
        Ok(e[i - 1] + (e[i] - e[i - 1]) * (t - time[i - 1]) / (time[i] - time[i - 1]))
    };
    let a = at(0.14)?;
    let b = at(0.162)?;
    if a <= 0.0 || b <= 0.0 || a <= b {
        return Err("no positive envelope discharge".into());
    }
    Ok(BurstRow {
        input_peak_v: 0.4,
        amplifier_peak_v: window(&p, "esp_amplifier", 0.1, 0.12)?.2,
        envelope_peak_v: env,
        trigger_rest_v: window(&p, "esp_trigger_out", 0.005, 0.015)?.0,
        trigger_active_v: window(&p, "esp_trigger_out", 0.1, 0.12)?.0,
        trigger_released_v: window(&p, "esp_trigger_out", 0.28, 0.3)?.0,
        acquisition_seconds: acquisition,
        discharge_tau_seconds: 0.022 / (a / b).ln(),
    })
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FrequencyRow {
    pub frequency_hz: f64,
    pub cv_mean_v: f64,
    pub cv_minimum_v: f64,
    pub cv_maximum_v: f64,
    pub logic_mean_v: f64,
    pub cv_quiescent_v: f64,
    pub filter_minimum_v: f64,
    pub filter_maximum_v: f64,
    pub zero_minimum_v: f64,
    pub zero_maximum_v: f64,
    pub cv_slope_v_per_hz: f64,
}
pub fn frequency(ng: &Ngspice, hz: f64, root: &Path) -> Result<FrequencyRow, String> {
    if !hz.is_finite() || !(50.0..=2500.0).contains(&hz) {
        return Err("tone outside specification filter range".into());
    }
    // Keep the default DC circuit accepted by convergence and burst benches.
    // The resulting table includes loss of tracking outside this passband;
    // it is not a calibrated converter-only measurement.
    let panel = Panel::default();
    let s = deck(
        &panel,
        C5::Drawing,
        &format!("v_fixture_signal esp_input 0 SIN(0 .4 {hz})"),
    )?;
    let mut p = aux::run_esp_cached(ng, &s, &["tran 5u 400m 0 5u"], root)?;
    let p = p.remove(0);
    validate_transient(&p, 0.4, 5e-6)?;
    let mean = window(&p, "esp_cv_out", 0.3, 0.4)?.0;
    let early = window(&p, "esp_cv_out", 0.2, 0.3)?.0;
    // Declared measurement settling bound, not a circuit acceptance tolerance.
    if (mean - early).abs() > 1e-3 {
        return Err("CV did not settle within 1 mV between final 100 ms windows".into());
    }
    frequency_row(&p, hz, 0.3, 0.4)
}
fn frequency_row(p: &Plot, hz: f64, start: f64, end: f64) -> Result<FrequencyRow, String> {
    let (mean, lo, hi) = window(p, "esp_cv_out", start, end)?;
    Ok(FrequencyRow {
        frequency_hz: hz,
        cv_mean_v: mean,
        cv_minimum_v: lo,
        cv_maximum_v: hi,
        logic_mean_v: window(p, "esp_logic_12", start, end)?.0,
        cv_quiescent_v: *p
            .get("esp_cv_out")
            .ok_or("missing CV")?
            .first()
            .ok_or("empty CV")?,
        filter_minimum_v: window(p, "esp_lp_two", start, end)?.1,
        filter_maximum_v: window(p, "esp_lp_two", start, end)?.2,
        zero_minimum_v: window(p, "esp_zero_out", start, end)?.1,
        zero_maximum_v: window(p, "esp_zero_out", start, end)?.2,
        cv_slope_v_per_hz: mean / hz,
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConverterRow {
    pub machine: String,
    pub ngspice: String,
    #[serde(flatten)]
    pub response: FrequencyRow,
    pub detected_frequency_hz: Option<f64>,
    pub logic_rising_edges: usize,
    pub measured_cycles: usize,
    pub cv_drive_mean_v: f64,
    pub settling_difference_v: f64,
    pub duration_seconds: f64,
}

fn rising_edges(
    p: &Plot,
    name: &str,
    level: f64,
    start: f64,
    end: f64,
) -> Result<Vec<f64>, String> {
    let t = p.get("time").ok_or("missing time")?;
    let y = p.get(name).ok_or_else(|| format!("missing {name}"))?;
    if t.len() != y.len() || t.len() < 2 {
        return Err("short crossing input".into());
    }
    let mut edges = Vec::new();
    for (ts, ys) in t.windows(2).zip(y.windows(2)) {
        if ys[0] <= level && ys[1] > level {
            let at = ts[0] + (ts[1] - ts[0]) * (level - ys[0]) / (ys[1] - ys[0]);
            if at >= start && at < end {
                edges.push(at);
            }
        }
    }
    Ok(edges)
}

/// Whole processor, printed C5, midpoint trims and 0.4 V peak tones. Low cut is
/// minimum, high cut and CV ADJUST maximum; signal level stays at its midpoint.
/// Integer-cycle windows distinguish low-frequency ripple from unsettled DC.
/// The 1..20000 Hz fixture bounds are resource limits, not a manual specification.
pub fn converter_frequency(ng: &Ngspice, hz: f64, root: &Path) -> Result<ConverterRow, String> {
    if !hz.is_finite() || !(1.0..=20000.0).contains(&hz) {
        return Err("invalid converter tone".into());
    }
    let panel = Panel {
        esp_low_cut: 0.0,
        esp_high_cut: 1.0,
        esp_cv_adjust: 1.0,
        ..Default::default()
    };
    let cycles = (hz * 0.1).ceil().max(3.0) as usize;
    let width = cycles as f64 / hz;
    // The 1 kHz trace's pulse-width average still changed after 100 ms.
    // Retain the 1 mV settling gate and allow 200 ms before its first window.
    let settled_start = 0.2;
    let start = settled_start + width;
    let duration = start + width;
    let step = 5e-6_f64.min(1.0 / (100.0 * hz));
    // The 1 kHz fixture needs finer steps at the timing pulse edges to keep
    // their mean charge stable between the two settling windows.
    let max_step = if hz == 1000.0 { 0.3125e-6 } else { step };
    let mut s = deck(
        &panel,
        C5::Drawing,
        &format!("v_fixture_signal esp_input 0 SIN(0 .4 {hz:.17e})"),
    )?;
    s.push_str(".save v(esp_cv_drive)\n");
    let analysis = format!("tran {step:.17e} {duration:.17e} 0 {max_step:.17e}");
    let mut p = aux::run_esp_cached(ng, &s, &[&analysis], root)?;
    let p = p.remove(0);
    validate_transient(&p, duration, max_step)?;
    let response = frequency_row(&p, hz, start, duration)?;
    let early = window(&p, "esp_cv_out", settled_start, start)?.0;
    let difference = response.cv_mean_v - early;
    if difference.abs() > 1e-3 {
        return Err(format!(
            "converter CV did not settle within 1 mV between integer-cycle windows: previous {early:.9} V, final {:.9} V, difference {difference:.9} V",
            response.cv_mean_v
        ));
    }
    let crossings = rising_edges(&p, "esp_zero_out", 0.0, start, duration)?;
    let detected_frequency_hz = if crossings.len() >= 2 {
        Some((crossings.len() - 1) as f64 / (crossings[crossings.len() - 1] - crossings[0]))
    } else {
        None
    };
    Ok(ConverterRow {
        machine: power::machine(),
        ngspice: ng.version.clone(),
        response,
        detected_frequency_hz,
        logic_rising_edges: rising_edges(&p, "esp_logic_12", 7.5, start, duration)?.len(),
        measured_cycles: cycles,
        cv_drive_mean_v: window(&p, "esp_cv_drive", start, duration)?.0,
        settling_difference_v: difference,
        duration_seconds: duration,
    })
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Results {
    pub machine: String,
    pub ngspice: String,
    pub audio: Vec<AudioRow>,
    pub burst: BurstRow,
    pub frequency: Vec<FrequencyRow>,
}
pub fn audio_measurements(ng: &Ngspice, root: &Path) -> Result<Vec<AudioRow>, String> {
    let mut audio = Vec::new();
    for c5 in [C5::Drawing, C5::EqualCapacitorAlternative] {
        for cut in [0.0, 1.0] {
            let panel = Panel {
                esp_gain: 1.0,
                esp_low_cut: cut,
                esp_high_cut: cut,
                ..Default::default()
            };
            audio.push(audio_row(&ac(ng, &panel, c5, root)?, &panel, c5)?);
        }
    }
    Ok(audio)
}
pub fn measure(ng: &Ngspice, root: &Path) -> Result<Results, String> {
    let audio = audio_measurements(ng, root)?;
    let b = burst(ng, root)?;
    let mut f = Vec::new();
    for hz in [50.0, 100.0, 500.0, 1000.0, 2500.0] {
        f.push(frequency(ng, hz, root)?);
    }
    Ok(Results {
        machine: power::machine(),
        ngspice: ng.version.clone(),
        audio,
        burst: b,
        frequency: f,
    })
}
/// Exposed for drawing-based gain checks at selected electrical positions.
pub fn preamp_gain(ng: &Ngspice, gain: f64, root: &Path) -> Result<(f64, f64), String> {
    let panel = Panel {
        esp_gain: gain,
        esp_low_cut: 0.0,
        esp_high_cut: 1.0,
        ..Default::default()
    };
    let p = ac(ng, &panel, C5::Drawing, root)?;
    Ok((
        nearest(&p, "esp_first", 1000.0)?,
        nearest(&p, "esp_amplifier", 1000.0)?,
    ))
}
/// The section identity used by the parts and convergence benches.
pub const SECTION: Section = Section::ExternalSignalProcessor;
