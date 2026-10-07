//! CPU-bounded three-case solver study and common waveform comparisons.
use crate::{audio, measurements, note, voice};
use ms20_circuit::panel::{WaveformOne, WaveformTwo};
use plugin_kit_spice::{Ngspice, Plot};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{f64::consts::TAU, path::Path, time::Instant};

pub const DURATION: f64 = 0.3;
pub const CPU_LIMIT: u64 = 1200;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub enum Method {
    Gear,
    Trapezoidal,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct SolverOptions {
    pub method: Method,
    pub reltol: f64,
    pub trtol: f64,
    pub maximum_step_seconds: f64,
}
impl SolverOptions {
    pub fn statement(self) -> Result<String, String> {
        if [self.reltol, self.trtol, self.maximum_step_seconds]
            .iter()
            .any(|v| !v.is_finite() || *v <= 0.)
        {
            return Err("invalid solver setting".into());
        }
        let method = match self.method {
            Method::Gear => "gear",
            Method::Trapezoidal => "trap",
        };
        Ok(format!(
            ".options method={method} maxord=2 reltol={:.12e} trtol={:.12e}",
            self.reltol, self.trtol
        ))
    }
    pub fn half_step(self) -> Self {
        Self {
            maximum_step_seconds: self.maximum_step_seconds / 2.,
            ..self
        }
    }
}

pub const LADDER: [SolverOptions; 8] = [
    SolverOptions {
        method: Method::Gear,
        reltol: 1e-3,
        trtol: 7.,
        maximum_step_seconds: 4e-6,
    },
    SolverOptions {
        method: Method::Gear,
        reltol: 1e-3,
        trtol: 7.,
        maximum_step_seconds: 2e-6,
    },
    SolverOptions {
        method: Method::Gear,
        reltol: 1e-4,
        trtol: 7.,
        maximum_step_seconds: 2e-6,
    },
    SolverOptions {
        method: Method::Gear,
        reltol: 1e-4,
        trtol: 1.,
        maximum_step_seconds: 2e-6,
    },
    SolverOptions {
        method: Method::Gear,
        reltol: 1e-5,
        trtol: 1.,
        maximum_step_seconds: 2e-6,
    },
    SolverOptions {
        method: Method::Gear,
        reltol: 1e-5,
        trtol: 1.,
        maximum_step_seconds: 1e-6,
    },
    SolverOptions {
        method: Method::Gear,
        reltol: 1e-6,
        trtol: 1.,
        maximum_step_seconds: 1e-6,
    },
    SolverOptions {
        method: Method::Gear,
        reltol: 1e-6,
        trtol: 1.,
        maximum_step_seconds: 0.5e-6,
    },
];

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub enum Case {
    Plain,
    DrivenLowPass,
    Bright,
}
impl Case {
    pub const ALL: [Self; 3] = [Self::Plain, Self::Bright, Self::DrivenLowPass];
    pub fn id(self) -> &'static str {
        match self {
            Self::Plain => "plain",
            Self::DrivenLowPass => "lp-driven",
            Self::Bright => "bright",
        }
    }
    pub fn setup(self) -> voice::Setup {
        let mut setup = voice::Setup {
            key_on_seconds: voice::PREVIOUS_NOTE_RELEASED + 0.05 + 4e-6,
            key_duration_seconds: 0.12,
            ..Default::default()
        };
        match self {
            Self::Plain => (),
            Self::DrivenLowPass => {
                setup.panel.waveform_one = WaveformOne::Saw;
                setup.panel.high_pass.cutoff = 0.;
                setup.panel.low_pass.peak = 1.;
                setup.panel.low_pass.cutoff = 0.5;
                setup.panel.mixer_one = 1.;
                setup.panel.mixer_two = 0.;
            }
            Self::Bright => {
                setup.panel.range_one = 1;
                setup.panel.range_two = 1;
                setup.panel.waveform_one = WaveformOne::Saw;
                setup.panel.waveform_two = WaveformTwo::Saw;
                setup.panel.high_pass.cutoff = 0.;
                setup.panel.low_pass.cutoff = 1.;
            }
        }
        setup
    }
}

pub fn deck(case: Case, options: SolverOptions) -> Result<String, String> {
    let deck = voice::deck_for_duration(&case.setup(), DURATION)?;
    if deck.matches(voice::OPTIONS).count() != 1 {
        return Err("nonunique voice solver statement".into());
    }
    Ok(deck.replacen(voice::OPTIONS, &options.statement()?, 1))
}

fn sample(samples: &[f32], at: f64) -> Result<f64, String> {
    if !at.is_finite() || at < 0. {
        return Err("invalid sample time".into());
    }
    let at = at * f64::from(audio::RATE);
    let a = at.floor() as usize;
    if a + 1 >= samples.len() {
        return Err("short comparison samples".into());
    }
    // Fractional-delay interpolation of the 44 kHz bandlimited audio. A
    // shared kernel table avoids recomputing trigonometry during alignment.
    static KERNELS: std::sync::OnceLock<Vec<[f64; 64]>> = std::sync::OnceLock::new();
    let kernels = KERNELS.get_or_init(|| {
        (0..=4096)
            .map(|phase| {
                let fraction = phase as f64 / 4096.;
                let mut weights = [0.; 64];
                for (k, w) in weights.iter_mut().enumerate() {
                    let x = k as f64 - 31. - fraction;
                    let sinc = if x == 0. {
                        1.
                    } else {
                        (std::f64::consts::PI * x).sin() / (std::f64::consts::PI * x)
                    };
                    let window = if x.abs() > 32. {
                        0.
                    } else {
                        0.42 + 0.5 * (std::f64::consts::PI * x / 32.).cos()
                            + 0.08 * (TAU * x / 32.).cos()
                    };
                    *w = sinc * window;
                }
                let sum = weights.iter().sum::<f64>();
                for w in &mut weights {
                    *w /= sum;
                }
                weights
            })
            .collect()
    });
    let phase = (at - a as f64) * 4096.;
    let base = phase.floor() as usize;
    let fraction = phase - base as f64;
    let mut value = 0.;
    for (k, base_weight) in kernels[base].iter().enumerate() {
        let index = (a as isize + k as isize - 31).clamp(0, samples.len() as isize - 1) as usize;
        let weight = base_weight + fraction * (kernels[base + 1][k] - base_weight);
        value += weight * f64::from(samples[index]);
    }
    if !value.is_finite() {
        return Err("nonfinite comparison sample".into());
    }
    Ok(value)
}
fn check_samples(samples: &[f32], start: f64, end: f64) -> Result<(), String> {
    if !start.is_finite()
        || !end.is_finite()
        || start < 0.
        || end <= start
        || samples.len() < 4
        || samples.iter().any(|v| !v.is_finite())
        || end * f64::from(audio::RATE) >= (samples.len() - 1) as f64
    {
        return Err("nonfinite, short or invalid comparison window".into());
    }
    Ok(())
}

/// Measure cycles at SIGNAL OUT, independently of the driving VCO's period.
/// The approximate VCO frequency sizes a zero-phase bandpass: two centred
/// one-period mean subtractions remove slow DC drift, followed by a Blackman
/// low-pass at 1.4 times that frequency to select the fundamental. It neither
/// changes the samples used for harmonics/residual nor substitutes a VCO period.
pub fn output_period(
    samples: &[f32],
    start: f64,
    end: f64,
    approximate_frequency: f64,
) -> Result<f64, String> {
    check_samples(samples, start, end)?;
    let rate = f64::from(audio::RATE);
    if !approximate_frequency.is_finite()
        || !(40. ..=5000.).contains(&approximate_frequency)
        || end - start < 8. / approximate_frequency
    {
        return Err("invalid or short output period window".into());
    }
    let radius = (rate / approximate_frequency / 2.).round() as usize;
    let mut values: Vec<f64> = samples.iter().map(|v| f64::from(*v)).collect();
    for _ in 0..2 {
        let mut sums = vec![0.; values.len() + 1];
        for (i, value) in values.iter().enumerate() {
            sums[i + 1] = sums[i] + value;
        }
        values = values
            .iter()
            .enumerate()
            .map(|(i, value)| {
                let left = i.saturating_sub(radius);
                let right = (i + radius + 1).min(values.len());
                value - (sums[right] - sums[left]) / (right - left) as f64
            })
            .collect();
    }
    let radius = (3. * rate / approximate_frequency).ceil() as usize;
    let cutoff = 1.4 * approximate_frequency / rate;
    let mut kernel: Vec<f64> = (0..=2 * radius)
        .map(|i| {
            let x = i as f64 - radius as f64;
            let sinc = if x == 0. {
                2. * cutoff
            } else {
                (TAU * cutoff * x).sin() / (std::f64::consts::PI * x)
            };
            let window = 0.42
                + 0.5 * (std::f64::consts::PI * x / radius as f64).cos()
                + 0.08 * (TAU * x / radius as f64).cos();
            sinc * window
        })
        .collect();
    let norm = kernel.iter().sum::<f64>();
    for weight in &mut kernel {
        *weight /= norm;
    }
    let first = (start * rate).ceil() as usize;
    let last = (end * rate).floor() as usize;
    if first <= radius || last + radius >= values.len() {
        return Err("short output period filter margins".into());
    }
    let filtered: Vec<f64> = (first..=last)
        .map(|i| {
            values[i - radius..=i + radius]
                .iter()
                .zip(&kernel)
                .map(|(v, w)| v * w)
                .sum()
        })
        .collect();
    if filtered.iter().any(|v| !v.is_finite())
        || filtered.iter().map(|v| v.abs()).fold(0., f64::max) <= 1e-12
    {
        return Err("nonfinite or silent output period".into());
    }
    let crossings: Vec<f64> = filtered
        .windows(2)
        .enumerate()
        .filter(|(_, pair)| pair[0] <= 0. && pair[1] > 0.)
        .map(|(i, pair)| (first as f64 + i as f64 - pair[0] / (pair[1] - pair[0])) / rate)
        .collect();
    if crossings.len() < 6 {
        return Err("fewer than five output periods".into());
    }
    let periods: Vec<_> = crossings.windows(2).map(|p| p[1] - p[0]).collect();
    let period = periods.iter().sum::<f64>() / periods.len() as f64;
    if !period.is_finite()
        || period <= 0.
        || (period * approximate_frequency - 1.).abs() > 0.05
        || periods.iter().any(|p| (p / period - 1.).abs() > 0.01)
    {
        return Err("unsteady or ambiguous output period".into());
    }
    Ok(period)
}

/// Ten absolute harmonic amplitudes in dB re 1 V. Integrate exactly twenty
/// periods on a common 8192-point phase grid, without amplitude normalisation.
pub fn harmonics(samples: &[f32], start: f64, frequency: f64) -> Result<[f64; 10], String> {
    if !frequency.is_finite() || frequency <= 0. {
        return Err("invalid harmonic frequency".into());
    }
    let end = start + 20. / frequency;
    check_samples(samples, start, end)?;
    let values: Vec<f64> = (0..8192)
        .map(|i| sample(samples, start + i as f64 / 8192. * (end - start)))
        .collect::<Result<_, _>>()?;
    let mean = values.iter().sum::<f64>() / values.len() as f64;
    let mut levels = [0.; 10];
    for (h, level) in levels.iter_mut().enumerate() {
        let mut real = 0.;
        let mut imag = 0.;
        for (i, y) in values.iter().enumerate() {
            let phase = TAU * (h + 1) as f64 * 20. * i as f64 / values.len() as f64;
            real += (y - mean) * phase.cos();
            imag += (y - mean) * phase.sin();
        }
        let amplitude = 2. * real.hypot(imag) / values.len() as f64;
        if !amplitude.is_finite() || amplitude <= 0. {
            return Err("unmeasurable harmonic".into());
        }
        *level = 20. * amplitude.log10();
    }
    Ok(levels)
}

/// Align the primary period and choose the constant phase offset minimising
/// the steady output residual. Remove each window's DC, retain amplitude.
/// A second VCO's period is measured independently; it is not separately warped.
pub fn aligned_residual(
    reference: &[f32],
    candidate: &[f32],
    start: f64,
    end: f64,
    reference_period: f64,
    candidate_period: f64,
) -> Result<(f64, f64, f64), String> {
    check_samples(reference, start, end)?;
    check_samples(candidate, start, end)?;
    if [reference_period, candidate_period]
        .iter()
        .any(|p| !p.is_finite() || *p <= 0.)
        || end - start < 10. * reference_period
    {
        return Err("invalid or short period alignment".into());
    }
    let scale = candidate_period / reference_period;
    let center = (start + end) / 2.;
    let first = (start * f64::from(audio::RATE)).ceil() as usize;
    let last = (end * f64::from(audio::RATE)).floor() as usize;
    let reference: Vec<f64> = reference[first..last]
        .iter()
        .map(|v| f64::from(*v))
        .collect();
    let mean = reference.iter().sum::<f64>() / reference.len() as f64;
    let energy = reference.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / reference.len() as f64;
    if !energy.is_finite() || energy <= 1e-18 {
        return Err("silent comparison reference".into());
    }
    let error = |offset: f64| -> Result<f64, String> {
        let values: Vec<f64> = (first..last)
            .map(|i| {
                sample(
                    candidate,
                    center + (i as f64 / f64::from(audio::RATE) - center) * scale + offset,
                )
            })
            .collect::<Result<_, _>>()?;
        let dc = values.iter().sum::<f64>() / values.len() as f64;
        let mse = reference
            .iter()
            .zip(&values)
            .map(|(a, b)| ((a - mean) - (b - dc)).powi(2))
            .sum::<f64>()
            / values.len() as f64;
        if !mse.is_finite() {
            return Err("nonfinite aligned residual".into());
        }
        Ok(mse)
    };
    let spacing = candidate_period / 64.;
    let mut best = (f64::INFINITY, 0.);
    for i in -64..=64 {
        let offset = i as f64 * spacing;
        let mse = error(offset)?;
        if mse < best.0 {
            best = (mse, offset);
        }
    }
    let mut left = best.1 - spacing;
    let mut right = best.1 + spacing;
    let ratio = (5_f64.sqrt() - 1.) / 2.;
    for _ in 0..44 {
        let a = right - ratio * (right - left);
        let b = left + ratio * (right - left);
        if error(a)? < error(b)? {
            right = b;
        } else {
            left = a;
        }
    }
    let offset = (left + right) / 2.;
    let mse = error(offset)?;
    // A zero self-residual is represented by the finite float's floor, rather
    // than -infinity in JSON. No nonfinite input reaches this calculation.
    Ok((
        10. * (mse / energy).max(f64::MIN_POSITIVE).log10(),
        scale,
        offset,
    ))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Measures {
    pub vco_periods_seconds: [f64; 2],
    pub output_period_seconds: Option<f64>,
    pub output_primary_period_seconds: f64,
    pub envelope: Value,
    pub harmonics_db_volts: [f64; 10],
}
pub fn measure(
    plot: &Plot,
    case: Case,
    options: SolverOptions,
) -> Result<(Measures, Vec<f32>), String> {
    voice::validate_with_step(plot, DURATION, options.maximum_step_seconds)?;
    let setup = case.setup();
    measurements::voltage_at(plot, "keyboard_key_storage", voice::PREVIOUS_NOTE_HOLD)?;
    let start = setup.key_on_seconds + 0.06;
    let end = setup.key_on_seconds + setup.key_duration_seconds - 0.005;
    let period = |node| -> Result<f64, String> {
        let p = measurements::ramp_pitch(plot, node, start, end)?;
        let hz = p["frequency_hz"]
            .as_f64()
            .ok_or("missing measured frequency")?;
        if !hz.is_finite() || hz <= 0. {
            return Err("invalid measured frequency".into());
        }
        Ok(1. / hz)
    };
    let vco_periods_seconds = [period("vco1_ramp")?, period("vco2_ramp")?];
    let samples = audio::from_plot_with_step(
        plot,
        "signal_output",
        DURATION,
        options.maximum_step_seconds,
    )?;
    let output_period_seconds = if case == Case::DrivenLowPass {
        Some(output_period(
            &samples,
            start,
            end,
            1. / vco_periods_seconds[0],
        )?)
    } else {
        None
    };
    let primary = output_period_seconds.unwrap_or(vco_periods_seconds[0]);
    let envelope = measurements::envelope(
        &samples,
        1. / primary,
        setup.key_on_seconds,
        setup.key_on_seconds + setup.key_duration_seconds,
    )?;
    for key in ["attack_10_to_90_seconds", "release_90_to_10_seconds"] {
        let value = envelope[key]
            .as_f64()
            .ok_or_else(|| format!("unresolved output {key}"))?;
        if !value.is_finite() || value <= 0. {
            return Err(format!("invalid output {key}"));
        }
    }
    let harmonics_db_volts = harmonics(&samples, start, 1. / primary)?;
    Ok((
        Measures {
            vco_periods_seconds,
            output_period_seconds,
            output_primary_period_seconds: primary,
            envelope,
            harmonics_db_volts,
        },
        samples,
    ))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Comparison {
    pub vco_period_errors_ppm: [f64; 2],
    pub output_period_error_ppm: Option<f64>,
    pub envelope_time_errors_percent: [Option<f64>; 3],
    pub matching_resolved_envelope_times: bool,
    pub harmonic_errors_db: [f64; 10],
    pub residual_db: f64,
    pub alignment_time_scale: f64,
    pub alignment_offset_seconds: f64,
    pub meets_reference_targets: bool,
    pub meets_preview_residual: bool,
}
pub fn compare(
    reference: &(Measures, Vec<f32>),
    candidate: &(Measures, Vec<f32>),
    case: Case,
) -> Result<Comparison, String> {
    let (a, x) = reference;
    let (b, y) = candidate;
    if case == Case::DrivenLowPass
        && (a.output_period_seconds.is_none() || b.output_period_seconds.is_none())
    {
        return Err("missing driven output period".into());
    }
    let relative = |a: f64, b: f64, unit: f64| -> Result<f64, String> {
        if !a.is_finite() || !b.is_finite() || a <= 0. || b <= 0. {
            return Err("invalid comparison measure".into());
        }
        let error = unit * (b / a - 1.).abs();
        if !error.is_finite() {
            return Err("nonfinite relative measure".into());
        }
        Ok(error)
    };
    let vco_period_errors_ppm = [
        relative(a.vco_periods_seconds[0], b.vco_periods_seconds[0], 1e6)?,
        relative(a.vco_periods_seconds[1], b.vco_periods_seconds[1], 1e6)?,
    ];
    let output_period_error_ppm = match (a.output_period_seconds, b.output_period_seconds) {
        (Some(a), Some(b)) => Some(relative(a, b, 1e6)?),
        (None, None) => None,
        _ => return Err("missing output period".into()),
    };
    let mut matching_resolved_envelope_times = true;
    let mut envelope_time_errors_percent = [None; 3];
    for (i, key) in [
        "attack_10_to_90_seconds",
        "decay_to_within_10_percent_of_sustain_seconds",
        "release_90_to_10_seconds",
    ]
    .into_iter()
    .enumerate()
    {
        if a.envelope.get(key).is_none() || b.envelope.get(key).is_none() {
            return Err("missing output envelope measure".into());
        }
        envelope_time_errors_percent[i] = match (a.envelope[key].as_f64(), b.envelope[key].as_f64())
        {
            (Some(a), Some(b)) => Some(relative(a, b, 100.)?),
            (None, None)
                if i == 1
                    && a.envelope.get(key) == Some(&Value::Null)
                    && b.envelope.get(key) == Some(&Value::Null) =>
            {
                None
            }
            (None, None) => return Err("missing output envelope measure".into()),
            _ => {
                matching_resolved_envelope_times = false;
                None
            }
        };
    }
    let mut harmonic_errors_db = [0.; 10];
    for (i, error) in harmonic_errors_db.iter_mut().enumerate() {
        if !a.harmonics_db_volts[i].is_finite() || !b.harmonics_db_volts[i].is_finite() {
            return Err("nonfinite harmonic level".into());
        }
        *error = (b.harmonics_db_volts[i] - a.harmonics_db_volts[i]).abs();
        if !error.is_finite() {
            return Err("nonfinite harmonic error".into());
        }
    }
    let setup = case.setup();
    let (residual_db, alignment_time_scale, alignment_offset_seconds) = aligned_residual(
        x,
        y,
        setup.key_on_seconds + 0.06,
        setup.key_on_seconds + setup.key_duration_seconds - 0.005,
        a.output_primary_period_seconds,
        b.output_primary_period_seconds,
    )?;
    let meets_reference_targets = vco_period_errors_ppm.iter().all(|v| *v <= 10.)
        && output_period_error_ppm.is_none_or(|v| v <= 10.)
        && matching_resolved_envelope_times
        && envelope_time_errors_percent
            .iter()
            .flatten()
            .all(|v| *v <= 0.1)
        && harmonic_errors_db.iter().all(|v| *v <= 0.1)
        && residual_db <= -70.;
    Ok(Comparison {
        vco_period_errors_ppm,
        output_period_error_ppm,
        envelope_time_errors_percent,
        matching_resolved_envelope_times,
        harmonic_errors_db,
        residual_db,
        alignment_time_scale,
        alignment_offset_seconds,
        meets_reference_targets,
        meets_preview_residual: residual_db <= -40.,
    })
}

/// A completed simulation can miss a start guard or a measure. Such a rung
/// remains in the study; it cannot qualify as the reference or preview.
#[derive(Debug, Clone)]
pub struct StudyRun {
    pub startup: Result<Value, String>,
    pub measured: Result<(Measures, Vec<f32>), String>,
    pub cpu_seconds: f64,
    pub timed_out: bool,
}
impl StudyRun {
    pub fn qualifies(&self, comparison: &Comparison, preview: bool) -> bool {
        !self.timed_out
            && self.startup.is_ok()
            && self.measured.is_ok()
            && if preview {
                comparison.meets_preview_residual
            } else {
                comparison.meets_reference_targets
            }
    }
}

pub fn cpu_limit_reached(status: i32, cpu: f64, limit: u64, log: &str) -> bool {
    matches!(status, 137 | 152)
        && cpu.is_finite()
        && cpu >= limit as f64 - 1.
        && !log.lines().any(|line| {
            let line = line.to_ascii_lowercase();
            line.contains("singular matrix")
                || line.contains("timestep too small")
                || line.contains("error")
                || line.split_whitespace().any(|w| w == "nan")
                || (line.contains("warning:")
                    && ![
                        "warning: dynamic gmin stepping failed",
                        "warning: true gmin stepping failed",
                        "warning: source stepping failed",
                    ]
                    .iter()
                    .any(|allowed| line.trim() == *allowed))
        })
}

/// Rejected attempts divided by all attempted transient steps, not by
/// accepted steps alone. Counts must come from ngspice's final accounting.
pub fn rejected_step_fraction(statistics: &Value) -> Result<f64, String> {
    let accepted = statistics["Accepted timepoints"]
        .as_f64()
        .ok_or("missing accepted step count")?;
    let rejected = statistics["Rejected timepoints"]
        .as_f64()
        .ok_or("missing rejected step count")?;
    if !accepted.is_finite()
        || accepted < 2.
        || accepted.fract() != 0.
        || !rejected.is_finite()
        || rejected < 0.
        || rejected.fract() != 0.
        || !(accepted + rejected).is_finite()
    {
        return Err("invalid transient step counts".into());
    }
    Ok(rejected / (accepted + rejected))
}

fn evaluate(
    plot: &Plot,
    case: Case,
    options: SolverOptions,
    out: &Path,
    cpu: f64,
) -> Result<StudyRun, String> {
    voice::validate_with_step(plot, DURATION, options.maximum_step_seconds)?;
    let startup = measurements::readiness(plot, case.setup().key_on_seconds);
    let measured = measure(plot, case, options);
    let evaluation = json!({"start_guard_passes":startup.is_ok(),"startup":startup,
        "measures":measured.as_ref().map(|m| &m.0),
        "hold_capacitor_at_20_ms_volts":measurements::voltage_at(plot,"keyboard_key_storage",voice::PREVIOUS_NOTE_HOLD)?,
        "analysis_commit":std::process::Command::new("git").args(["rev-parse","HEAD"]).output().map_err(|e|e.to_string()).and_then(|o|String::from_utf8(o.stdout).map_err(|e|e.to_string()))?.trim()});
    note::write_json(&out.join("evaluation.json"), &evaluation)?;
    Ok(StudyRun {
        startup,
        measured,
        cpu_seconds: cpu,
        timed_out: false,
    })
}

/// Resume only an identical deck, analysis, machine and simulator. Keep the
/// original run metadata; reanalysis goes in a separate evaluation record.
pub fn retained(
    ng: &Ngspice,
    case: Case,
    options: SolverOptions,
    out: &Path,
) -> Result<StudyRun, String> {
    let info: Value = serde_json::from_str(
        &std::fs::read_to_string(out.join("settings.json")).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    if info["machine"] != json!(crate::power::machine())
        || info["ngspice"] != json!(ng.version)
        || info["case"] != json!(case)
        || info["setup"] != json!(case.setup())
        || info["solver"] != json!(options)
        || info["duration_seconds"] != json!(DURATION)
    {
        return Err("retained study provenance or options differ".into());
    }
    let expected = format!(
        "{}\n.control\nset filetype=binary\nset noaskquit\ntran {:.12e} {:.12e} 0 {:.12e}\nrusage all\nwrite plot0.raw all\nquit\n.endc\n.end\n",
        deck(case, options)?.trim_end(),
        options.maximum_step_seconds,
        DURATION,
        options.maximum_step_seconds
    );
    if std::fs::read_to_string(out.join("circuit.cir")).map_err(|e| e.to_string())? != expected {
        return Err("retained study deck differs".into());
    }
    let log = std::fs::read_to_string(out.join("ngspice.log")).map_err(|e| e.to_string())?;
    if info["status"] == "cpu-limit" {
        let status = info["child_exit_status"]
            .as_i64()
            .ok_or("missing exit status")? as i32;
        let cpu = info["child_cpu_seconds"]
            .as_f64()
            .ok_or("missing child CPU")?;
        let limit = info["cpu_limit_seconds"]
            .as_u64()
            .ok_or("missing CPU limit")?;
        if !cpu_limit_reached(status, cpu, limit, &log) {
            return Err("retained CPU-limit evidence is invalid".into());
        }
        return Ok(StudyRun {
            startup: Err("CPU limit exceeded".into()),
            measured: Err("CPU limit exceeded".into()),
            cpu_seconds: cpu,
            timed_out: true,
        });
    }
    voice::validate_log(&log)?;
    let stats = note::statistics(&log);
    let cpu = stats["Total analysis time (seconds)"]
        .as_f64()
        .ok_or("missing CPU cost")?;
    if !cpu.is_finite() || cpu <= 0. {
        return Err("invalid CPU cost".into());
    }
    let mut plots = plugin_kit_spice::parse_raw(
        &std::fs::read(out.join("plot0.raw")).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    if plots.len() != 1 {
        return Err("missing or extra retained transient".into());
    }
    eprintln!("Reusing {}", out.display());
    evaluate(&plots.remove(0), case, options, out, cpu)
}

pub fn run(
    ng: &Ngspice,
    case: Case,
    options: SolverOptions,
    out: &Path,
) -> Result<StudyRun, String> {
    if out.join("settings.json").exists() {
        return retained(ng, case, options, out);
    }
    let load: f64 = std::fs::read_to_string("/proc/loadavg")
        .map_err(|e| e.to_string())?
        .split_whitespace()
        .next()
        .ok_or("missing load")?
        .parse::<f64>()
        .map_err(|e| e.to_string())?;
    if !load.is_finite() || load > 24. {
        return Err("omarchy load exceeds 24".into());
    }
    std::fs::create_dir(out).map_err(|e| format!("fresh study directory: {e}"))?;
    let mut info = json!({"case":case, "setup":case.setup(), "solver":options, "duration_seconds":DURATION,
        "cpu_limit_seconds":CPU_LIMIT, "machine":crate::power::machine(), "ngspice":ng.version,
        "commit":std::process::Command::new("git").args(["rev-parse","HEAD"]).output().map_err(|e|e.to_string()).and_then(|o|String::from_utf8(o.stdout).map_err(|e|e.to_string()))?.trim(), "status":"running"});
    note::write_json(&out.join("settings.json"), &info)?;
    // The kit still owns the process, slot and timing lock. The extra shell
    // only accounts child CPU and exit status under voice's ulimit wrapper.
    use std::os::unix::fs::PermissionsExt;
    let absolute = out.canonicalize().map_err(|e| e.to_string())?;
    let quote = |p: &Path| format!("'{}'", p.display().to_string().replace('\'', "'\\''"));
    let wrapper = absolute.join("ngspice-accounting.sh");
    std::fs::write(&wrapper,format!("#!/bin/bash\nTIMEFORMAT='%U %S'\n{{ time {} \"$@\" 2>{}; }} 2>{}\nstatus=$?\ncat {} >&2\nprintf '%s\\n' \"$status\" >{}\nexit \"$status\"\n",
        quote(&ng.path),quote(&absolute.join("ngspice-stderr.txt")),quote(&absolute.join("child-cpu.txt")),
        quote(&absolute.join("ngspice-stderr.txt")),quote(&absolute.join("child-status.txt")))).map_err(|e|e.to_string())?;
    std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o700))
        .map_err(|e| e.to_string())?;
    let accounted = Ngspice {
        path: wrapper,
        version: ng.version.clone(),
    };
    eprintln!("Study {}: {:?}, {}", case.id(), options, out.display());
    let start = Instant::now();
    let result = voice::run_deck(
        &accounted,
        &deck(case, options)?,
        DURATION,
        options.maximum_step_seconds,
        out,
        CPU_LIMIT,
    );
    info["wall_seconds"] = json!(start.elapsed().as_secs_f64());
    let log = std::fs::read_to_string(out.join("ngspice.log")).map_err(|e| e.to_string())?;
    info["statistics"] = note::statistics(&log);
    match rejected_step_fraction(&info["statistics"]) {
        Ok(fraction) => info["rejected_step_fraction"] = json!(fraction),
        Err(error) => info["rejected_step_fraction_error"] = json!(error),
    }
    info["operating_point"] = json!(voice::validate_log(&log));
    let status: i32 = std::fs::read_to_string(out.join("child-status.txt"))
        .map_err(|e| e.to_string())?
        .trim()
        .parse()
        .map_err(|e: std::num::ParseIntError| e.to_string())?;
    let accounting =
        std::fs::read_to_string(out.join("child-cpu.txt")).map_err(|e| e.to_string())?;
    let cpu: f64 = accounting
        .lines()
        .last()
        .ok_or("missing child CPU")?
        .split_whitespace()
        .map(|s| s.parse::<f64>().map_err(|e| e.to_string()))
        .collect::<Result<Vec<_>, _>>()?
        .iter()
        .sum();
    if !cpu.is_finite() || cpu <= 0. {
        return Err("invalid child CPU".into());
    }
    info["child_cpu_seconds"] = json!(cpu);
    info["child_exit_status"] = json!(status);
    if cpu_limit_reached(status, cpu, CPU_LIMIT, &log) {
        info["status"] = json!("cpu-limit");
        note::write_json(&out.join("settings.json"), &info)?;
        return Ok(StudyRun {
            startup: Err("CPU limit exceeded".into()),
            measured: Err("CPU limit exceeded".into()),
            cpu_seconds: cpu,
            timed_out: true,
        });
    }
    let result = result.and_then(|plot| {
        rejected_step_fraction(&info["statistics"])?;
        let cpu = info["statistics"]["Total analysis time (seconds)"]
            .as_f64()
            .ok_or("missing analysis CPU")?;
        let points = info["statistics"]["Accepted timepoints"]
            .as_f64()
            .ok_or("missing accepted steps")?;
        if !cpu.is_finite() || cpu <= 0. || !points.is_finite() || points < 2. {
            return Err("invalid run statistics".into());
        }
        info["time_steps"] = note::time_steps(&plot)?;
        info["hold_capacitor_at_20_ms_volts"] = json!(measurements::voltage_at(
            &plot,
            "keyboard_key_storage",
            voice::PREVIOUS_NOTE_HOLD
        )?);
        evaluate(&plot, case, options, out, cpu)
    });
    match &result {
        Ok(run) => {
            info["status"] = json!("complete");
            info["start_guard_passes"] = json!(run.startup.is_ok());
            info["measures_resolved"] = json!(run.measured.is_ok());
        }
        Err(error) => {
            info["status"] = json!("simulator-failure");
            info["error"] = json!(error);
            if let Ok(bytes) = std::fs::read(out.join("plot0.raw"))
                && let Ok(plots) = plugin_kit_spice::parse_raw(&bytes)
                && let Some(plot) = plots.first()
            {
                info["partial_time_steps"] =
                    note::time_steps(plot).unwrap_or_else(|e| json!({"error":e}));
            }
        }
    }
    note::write_json(&out.join("settings.json"), &info)?;
    result
}

fn comparison(
    reference: &StudyRun,
    candidate: &StudyRun,
    case: Case,
) -> Result<Comparison, String> {
    match (&reference.measured, &candidate.measured) {
        (Ok(a), Ok(b)) => compare(a, b, case),
        (Err(e), _) => Err(format!("reference measure unavailable: {e}")),
        (_, Err(e)) => Err(format!("candidate measure unavailable: {e}")),
    }
}

/// Complete the eight rungs even when a numerical measure or start guard
/// misses. Stop on simulator failures; keep every CPU-limited rung as a result.
pub fn execute(root: &Path) -> Result<(), String> {
    execute_from(root, 0)
}

/// Prioritize the resumed rung, then complete the remaining ladder with
/// the same cards. Earlier rungs are rerun to make the loosest choice valid.
pub fn execute_from(root: &Path, first_level: usize) -> Result<(), String> {
    if first_level >= LADDER.len() {
        return Err("first study rung outside the ladder".into());
    }
    let ng = Ngspice::find().map_err(|e| e.to_string())?;
    if ng.version != plugin_kit_spice::REFERENCE {
        return Err("study requires ngspice 47".into());
    }
    std::fs::create_dir_all(root).map_err(|e| e.to_string())?;
    std::fs::write(
        root.join(".gitignore"),
        "*.raw\nngspice-bounded.sh\nngspice-accounting.sh\n",
    )
    .map_err(|e| e.to_string())?;
    let order: Vec<_> = (first_level..LADDER.len()).chain(0..first_level).collect();
    let mut summary = json!({"status":"running", "ladder":LADDER, "execution_order":order, "cases":Case::ALL, "runs":[],
        "rejected_step_fraction_definition":"rejected / (accepted + rejected)",
        "targets":{"period_ppm":10.,"envelope_time_percent":0.1,"harmonics_db":0.1,"residual_db":-70.,"preview_residual_db":-40.},
        "proofs":{},"trapezoidal_cross_check":{},"policy":"Measure and start-guard misses disqualify a rung and continue the stated ladder; simulator failures stop."});
    note::write_json(&root.join("study.json"), &summary)?;
    let result = (|| -> Result<(), String> {
        let mut runs = vec![None; LADDER.len()];
        for i in order {
            let options = LADDER[i];
            let mut level = Vec::new();
            for case in Case::ALL {
                let out = root.join(format!("L{i}-{}", case.id()));
                summary["runs"]
                    .as_array_mut()
                    .ok_or("run array")?
                    .push(json!({"level":i,"case":case,"directory":out}));
                note::write_json(&root.join("study.json"), &summary)?;
                level.push(run(&ng, case, options, &out)?);
                note::write_json(&root.join("study.json"), &summary)?;
            }
            runs[i] = Some(level);
        }
        let runs = runs
            .into_iter()
            .collect::<Option<Vec<_>>>()
            .ok_or("incomplete ladder")?;
        if (0..3).any(|j| runs.iter().all(|l| l[j].timed_out)) {
            return Err("a case exceeded its CPU limit at every rung".into());
        }
        let tightest = runs
            .iter()
            .rposition(|l| l.iter().all(|r| r.measured.is_ok()))
            .ok_or("no all-case rung has all measures")?;
        summary["tightest_measured_level"] = json!(tightest);
        let comparisons: Vec<Vec<_>> = runs
            .iter()
            .map(|level| {
                Case::ALL
                    .into_iter()
                    .enumerate()
                    .map(|(j, case)| comparison(&runs[tightest][j], &level[j], case))
                    .collect()
            })
            .collect();
        summary["comparisons_against_tightest"] = json!(comparisons);
        note::write_json(&root.join("study.json"), &summary)?;
        let eligible: Vec<_> = (0..runs.len())
            .filter(|i| {
                comparisons[*i]
                    .iter()
                    .zip(&runs[*i])
                    .all(|(c, r)| c.as_ref().is_ok_and(|c| r.qualifies(c, false)))
            })
            .collect();
        let mut chosen = None;
        for i in eligible {
            let mut proof = Vec::new();
            let mut proof_guards = Vec::new();
            for (j, case) in Case::ALL.into_iter().enumerate() {
                let options = LADDER[i].half_step();
                let half = if let Some(k) = LADDER.iter().position(|o| *o == options) {
                    runs[k][j].clone()
                } else {
                    run(
                        &ng,
                        case,
                        options,
                        &root.join(format!("half-L{i}-{}", case.id())),
                    )?
                };
                proof.push(comparison(&half, &runs[i][j], case));
                proof_guards.push(half.startup.is_ok());
                summary["proofs"][format!("L{i}")] =
                    json!({"comparisons":proof,"half_step_guards_pass":proof_guards});
                note::write_json(&root.join("study.json"), &summary)?;
            }
            if proof
                .iter()
                .zip(&proof_guards)
                .all(|(c, g)| *g && c.as_ref().is_ok_and(|c| c.meets_reference_targets))
            {
                chosen = Some(i);
                break;
            }
        }
        let chosen = chosen.ok_or("no ladder setting is proved at half the step")?;
        summary["reference_level"] = json!(chosen);
        summary["reference_options"] = json!(LADDER[chosen]);
        note::write_json(&root.join("study.json"), &summary)?;
        let preview = (0..runs.len())
            .find(|i| {
                comparisons[*i]
                    .iter()
                    .zip(&runs[*i])
                    .all(|(c, r)| c.as_ref().is_ok_and(|c| r.qualifies(c, true)))
            })
            .ok_or("no preview meets residual and startup targets")?;
        summary["preview_level"] = json!(preview);
        summary["preview_options"] = json!(LADDER[preview]);
        summary["preview_speedup_by_case"] = json!(
            (0..3)
                .map(|j| runs[chosen][j].cpu_seconds / runs[preview][j].cpu_seconds)
                .collect::<Vec<_>>()
        );
        summary["preview_speedup_total"] = json!(
            runs[chosen].iter().map(|r| r.cpu_seconds).sum::<f64>()
                / runs[preview].iter().map(|r| r.cpu_seconds).sum::<f64>()
        );
        for (j, case) in Case::ALL.into_iter().enumerate() {
            let trap = run(
                &ng,
                case,
                SolverOptions {
                    method: Method::Trapezoidal,
                    ..LADDER[chosen]
                },
                &root.join(format!("trap-{}", case.id())),
            )?;
            summary["trapezoidal_cross_check"][case.id()] = json!({"comparison":comparison(&runs[chosen][j],&trap,case),"startup":trap.startup});
            note::write_json(&root.join("study.json"), &summary)?;
        }
        Ok(())
    })();
    summary["status"] = json!(if result.is_ok() { "complete" } else { "failed" });
    if let Err(error) = &result {
        summary["error"] = json!(error);
    }
    note::write_json(&root.join("study.json"), &summary)?;
    result
}
