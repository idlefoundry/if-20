//! CPU-bounded calibrated-voice solver study and node-specific comparisons.
use crate::{audio, measurements, note, voice};
use ms20_circuit::panel::{WaveformOne, WaveformTwo};
use plugin_kit_spice::{Ngspice, Plot};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
#[cfg(unix)]
use std::time::Instant;
use std::{f64::consts::TAU, path::Path};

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

pub const L3H: SolverOptions = SolverOptions {
    maximum_step_seconds: 1e-6,
    ..LADDER[3]
};
pub const L3Q: SolverOptions = SolverOptions {
    maximum_step_seconds: 0.5e-6,
    ..LADDER[3]
};
pub const BASELINE: SolverOptions = SolverOptions {
    maximum_step_seconds: 0.25e-6,
    ..LADDER[3]
};
pub const BASELINE_INDEX: usize = 5;
/// No selectable rung completes every calibrated case with its start guards.
pub const REFERENCE_OPTIONS: Option<SolverOptions> = None;
/// No selectable rung completes every case with the preview's start guards.
pub const PREVIEW_OPTIONS: Option<SolverOptions> = None;
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Rung {
    pub label: &'static str,
    pub options: SolverOptions,
}
pub const RUNGS: [Rung; 7] = [
    Rung {
        label: "L0",
        options: LADDER[0],
    },
    Rung {
        label: "L1",
        options: LADDER[1],
    },
    Rung {
        label: "L3",
        options: LADDER[3],
    },
    Rung {
        label: "L3h",
        options: L3H,
    },
    Rung {
        label: "L3q",
        options: L3Q,
    },
    Rung {
        label: "L3e",
        options: BASELINE,
    },
    Rung {
        label: "L5",
        options: SolverOptions {
            maximum_step_seconds: 0.5e-6,
            ..LADDER[4]
        },
    },
];

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub enum Case {
    Plain,
    SingleVco,
    SelfOscillating,
    /// Retained for the first study's standalone reproduction tools.
    DrivenLowPass,
    Bright,
}
impl Case {
    pub const ALL: [Self; 4] = [
        Self::Plain,
        Self::SingleVco,
        Self::Bright,
        Self::SelfOscillating,
    ];
    pub fn id(self) -> &'static str {
        match self {
            Self::Plain => "plain",
            Self::SingleVco => "single-vco",
            Self::SelfOscillating => "self-oscillating",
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
            Self::SingleVco => setup.panel.mixer_two = 0.,
            Self::SelfOscillating => {
                setup.panel = crate::calibrate::panel(crate::calibrate::Procedure::LowPass);
            }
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
    pub fn measures_audio(self) -> bool {
        matches!(
            self,
            Self::SingleVco | Self::SelfOscillating | Self::DrivenLowPass
        )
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutputPeriod {
    pub period_seconds: f64,
    pub frequency_hz: f64,
    pub frequency_over_vco1: f64,
    pub method: String,
}

/// The output's strongest spectral line, independently of the driving VCO.
/// Report their frequency ratio: a driven resonant response need not have
/// its strongest line at the driving fundamental. DC detrending affects
/// only this detector, never the harmonics or aligned residual samples.
pub fn output_period_measure(
    samples: &[f32],
    start: f64,
    end: f64,
    driving_frequency: f64,
) -> Result<OutputPeriod, String> {
    check_samples(samples, start, end)?;
    let rate = f64::from(audio::RATE);
    if !driving_frequency.is_finite()
        || !(40. ..=5000.).contains(&driving_frequency)
        || end - start < 8. / driving_frequency
    {
        return Err("invalid or short output period window".into());
    }
    let radius = (rate / driving_frequency / 2.).round() as usize;
    let mut values: Vec<f64> = samples.iter().map(|v| f64::from(*v)).collect();
    for _ in 0..2 {
        let mut sum = vec![0.; values.len() + 1];
        for (i, v) in values.iter().enumerate() {
            sum[i + 1] = sum[i] + v;
        }
        values = values
            .iter()
            .enumerate()
            .map(|(i, v)| {
                let a = i.saturating_sub(radius);
                let b = (i + radius + 1).min(values.len());
                v - (sum[b] - sum[a]) / (b - a) as f64
            })
            .collect();
    }
    let first = (start * rate).ceil() as usize;
    let last = (end * rate).floor() as usize;
    let input = &values[first..last];
    let mean = input.iter().sum::<f64>() / input.len() as f64;
    let weights: Vec<_> = input
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let phase = TAU * i as f64 / (input.len() - 1) as f64;
            (v - mean) * (0.42 - 0.5 * phase.cos() + 0.08 * (2. * phase).cos())
        })
        .collect();
    if weights.iter().map(|v| v * v).sum::<f64>() / weights.len() as f64 <= 1e-24 {
        return Err("silent output period".into());
    }
    let power = |frequency: f64| {
        let angle = TAU * frequency / rate;
        let (sin, cos) = angle.sin_cos();
        let (mut re, mut im, mut c, mut s) = (0., 0., 1., 0.);
        for v in &weights {
            re += v * c;
            im += v * s;
            let next = c * cos - s * sin;
            s = s * cos + c * sin;
            c = next;
        }
        re * re + im * im
    };
    let spacing = 1. / (end - start) / 4.;
    let grid: Vec<_> = (0..=((5000. - 40.) / spacing).ceil() as usize)
        .map(|i| 40. + i as f64 * spacing)
        .collect();
    let powers: Vec<_> = grid.iter().map(|f| power(*f)).collect();
    if powers.iter().any(|p| !p.is_finite()) {
        return Err("nonfinite output spectrum".into());
    }
    let index = (1..grid.len() - 1)
        .max_by(|a, b| powers[*a].total_cmp(&powers[*b]))
        .ok_or("missing output spectral peak")?;
    if powers[index] < powers[index - 1] || powers[index] < powers[index + 1] {
        return Err("output line outside measured band".into());
    }
    let (mut left, mut right) = (grid[index - 1], grid[index + 1]);
    let ratio = (5_f64.sqrt() - 1.) / 2.;
    for _ in 0..48 {
        let a = right - ratio * (right - left);
        let b = left + ratio * (right - left);
        if power(a) > power(b) {
            right = b;
        } else {
            left = a;
        }
    }
    let frequency = (left + right) / 2.;
    let peak = power(frequency);
    let background = powers.iter().sum::<f64>() / powers.len() as f64;
    if !frequency.is_finite()
        || !(40. ..=5000.).contains(&frequency)
        || !peak.is_finite()
        || peak <= 4. * background
    {
        return Err("output has no resolved strongest spectral line".into());
    }
    Ok(OutputPeriod {period_seconds:1./frequency,frequency_hz:frequency,frequency_over_vco1:frequency/driving_frequency,
        method:"strongest Blackman-windowed spectral line over the steady window; continuous peak interpolation".into()})
}

pub fn output_period(
    samples: &[f32],
    start: f64,
    end: f64,
    driving_frequency: f64,
) -> Result<f64, String> {
    Ok(output_period_measure(samples, start, end, driving_frequency)?.period_seconds)
}

/// Ten absolute harmonic amplitudes in dB re 1 V. Integrate exactly twenty
/// periods on a common 8192-point phase grid, without amplitude normalisation.
/// Factory self-oscillation requires the calibration's twenty steady native
/// cycles. Spectral leakage from a drifting DC level is not a period.
pub fn filter_period_measure(
    plot: &Plot,
    start: f64,
    end: f64,
    driving_frequency: f64,
) -> Result<OutputPeriod, String> {
    crate::power::validate_plots(std::slice::from_ref(plot), 1)?;
    if !plot.complex.is_empty() {
        return Err("filter period requires native real transient data".into());
    }
    if !driving_frequency.is_finite() || driving_frequency <= 0. {
        return Err("invalid filter comparison frequency".into());
    }
    let native = Plot {
        name: "native low-pass period".into(),
        names: vec!["time".into(), "v(signal_output)".into()],
        real: vec![
            plot.get("time").ok_or("missing filter time")?.to_vec(),
            plot.get("lp_out")
                .ok_or("missing low-pass output")?
                .to_vec(),
        ],
        complex: vec![],
    };
    let reading =
        crate::calibrate::frequency(&native, start, end).map_err(|e| format!("lp_out: {e}"))?;
    Ok(OutputPeriod {
        period_seconds: 1. / reading.hz,
        frequency_hz: reading.hz,
        frequency_over_vco1: reading.hz / driving_frequency,
        method: format!(
            "native lp_out {}; {} complete cycles; maximum relative period spread {:.12e}",
            reading.crossing_method, reading.cycles, reading.period_spread
        ),
    })
}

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

/// Native envelope crossings retain the generator's DC level and polarity.
/// Decay includes a generator's overshoot above sustain, resolved to 1 uV.
/// EG1 has no decay control.
pub fn generator_envelope(plot: &Plot, node: &str, on: f64, off: f64) -> Result<Value, String> {
    let time = plot.get("time").ok_or("missing envelope time")?;
    let values = plot.get(node).ok_or("missing envelope node")?;
    if time.len() < 3
        || values.len() != time.len()
        || time.iter().chain(values).any(|v| !v.is_finite())
        || time.windows(2).any(|w| w[1] <= w[0])
        || !on.is_finite()
        || !off.is_finite()
        || on < 0.005
        || off - on < 0.02
        || time[0] > on - 0.005
        || *time.last().ok_or("short envelope")? < off + 0.02
    {
        return Err("invalid or short generator envelope".into());
    }
    let mean = |a: f64, b: f64| -> Result<f64, String> {
        let mut last = (a, measurements::voltage_at(plot, node, a)?);
        let mut integral = 0.;
        for i in time.partition_point(|t| *t <= a)..time.partition_point(|t| *t < b) {
            integral += (time[i] - last.0) * (values[i] + last.1) / 2.;
            last = (time[i], values[i]);
        }
        integral += (b - last.0) * (measurements::voltage_at(plot, node, b)? + last.1) / 2.;
        Ok(integral / (b - a))
    };
    let baseline = mean(on - 0.005, on)?;
    let sustain = mean(off - 0.01, off)?;
    let polarity = (sustain - baseline).signum();
    let first = time.partition_point(|t| *t < on);
    let last = time.partition_point(|t| *t < off);
    let peak_index = (first..last)
        .max_by(|a, b| {
            ((values[*a] - baseline) * polarity).total_cmp(&((values[*b] - baseline) * polarity))
        })
        .ok_or("missing envelope peak")?;
    let peak = (values[peak_index] - baseline) * polarity;
    let held = (sustain - baseline) * polarity;
    if peak <= 1e-6 || held <= 1e-6 {
        return Err("silent generator envelope".into());
    }
    let crossing = |a: f64, b: f64, level: f64, rising: bool| -> Option<f64> {
        let left = time.partition_point(|t| *t < a).saturating_sub(1);
        let right = time.partition_point(|t| *t <= b).min(time.len() - 1);
        (left..right).find_map(|i| {
            let y0 = (values[i] - baseline) * polarity;
            let y1 = (values[i + 1] - baseline) * polarity;
            let crossed = if rising {
                y0 < level && y1 >= level
            } else {
                y0 > level && y1 <= level
            };
            if !crossed {
                return None;
            }
            let at = time[i] + (time[i + 1] - time[i]) * (level - y0) / (y1 - y0);
            (at >= a && at <= b).then_some(at)
        })
    };
    let a10 =
        crossing(on, off, 0.1 * peak, true).ok_or("unresolved generator attack 10 percent")?;
    let a90 =
        crossing(on, off, 0.9 * peak, true).ok_or("unresolved generator attack 90 percent")?;
    let end = *time.last().ok_or("short generator release")?;
    let r90 =
        crossing(off, end, 0.9 * held, false).ok_or("unresolved generator release 90 percent")?;
    let r10 =
        crossing(off, end, 0.1 * held, false).ok_or("unresolved generator release 10 percent")?;
    let decay = if node.starts_with("eg1_") || peak - held <= 1e-6 {
        None
    } else {
        Some(
            crossing(time[peak_index], off, held + 0.1 * (peak - held), false)
                .ok_or("unresolved generator decay")?
                - time[peak_index],
        )
    };
    if a90 <= a10 || r10 <= r90 || decay.is_some_and(|v| v <= 0.) {
        return Err("invalid generator crossing order".into());
    }
    Ok(
        json!({"node":node,"method":"linearly interpolated native signed voltage crossings; time-weighted baseline and sustain",
        "baseline_volts":baseline,"sustain_volts":sustain,"peak_excursion_volts":peak,
        "attack_10_to_90_seconds":a90-a10,"decay_to_within_10_percent_of_sustain_seconds":decay,
        "release_90_to_10_seconds":r10-r90,"attack_10_percent_at_seconds":a10,
        "attack_90_percent_at_seconds":a90,"release_90_percent_at_seconds":r90,"release_10_percent_at_seconds":r10}),
    )
}

pub const ENVELOPE_NODES: [&str; 3] = ["eg2_vca", "eg2_vcf", "eg1_vco"];
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Measures {
    pub vco_periods_seconds: [f64; 2],
    pub output_period_seconds: Option<f64>,
    #[serde(default)]
    pub output_period_check: Option<OutputPeriod>,
    pub output_primary_period_seconds: f64,
    pub envelope: Value,
    pub harmonics_db_volts: Option<[f64; 10]>,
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
        let p =
            measurements::ramp_pitch(plot, node, start, end).map_err(|e| format!("{node}: {e}"))?;
        let hz = p["frequency_hz"]
            .as_f64()
            .ok_or("missing measured frequency")?;
        if !hz.is_finite() || hz <= 0. {
            return Err("invalid measured frequency".into());
        }
        Ok(1. / hz)
    };
    let vco_periods_seconds = [period("vco1_ramp")?, period("vco2_ramp")?];
    let samples = if case.measures_audio() {
        audio::from_plot_with_step(
            plot,
            "signal_output",
            DURATION,
            options.maximum_step_seconds,
        )?
    } else {
        vec![]
    };
    let output_period_check = if case == Case::SelfOscillating {
        Some(filter_period_measure(
            plot,
            start,
            end,
            1. / vco_periods_seconds[0],
        )?)
    } else if case == Case::DrivenLowPass {
        Some(output_period_measure(
            &samples,
            start,
            end,
            1. / vco_periods_seconds[0],
        )?)
    } else {
        None
    };
    let output_period_seconds = output_period_check.as_ref().map(|p| p.period_seconds);
    let primary = output_period_seconds.unwrap_or(vco_periods_seconds[0]);
    let mut envelope = serde_json::Map::new();
    if case == Case::Plain {
        for node in ENVELOPE_NODES {
            envelope.insert(
                node.into(),
                generator_envelope(
                    plot,
                    node,
                    setup.key_on_seconds,
                    setup.key_on_seconds + setup.key_duration_seconds,
                )?,
            );
        }
    }
    let harmonics_db_volts = if case.measures_audio() {
        if start + 20. * primary > end {
            return Err("fewer than twenty steady harmonic periods".into());
        }
        Some(harmonics(&samples, start, 1. / primary)?)
    } else {
        None
    };
    Ok((
        Measures {
            vco_periods_seconds,
            output_period_seconds,
            output_period_check,
            output_primary_period_seconds: primary,
            envelope: envelope.into(),
            harmonics_db_volts,
        },
        samples,
    ))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Comparison {
    pub vco_period_errors_ppm: [f64; 2],
    pub output_period_error_ppm: Option<f64>,
    pub envelope_time_errors_percent: Value,
    pub matching_resolved_envelope_times: bool,
    pub harmonic_errors_db: Option<[f64; 10]>,
    pub residual_db: Option<f64>,
    pub alignment_time_scale: Option<f64>,
    pub alignment_offset_seconds: Option<f64>,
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
    if matches!(case, Case::SelfOscillating | Case::DrivenLowPass)
        && (a.output_period_seconds.is_none() || b.output_period_seconds.is_none())
    {
        return Err("missing filter output period".into());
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
    let mut envelopes_pass = true;
    let mut errors = serde_json::Map::new();
    if case == Case::Plain {
        for node in ENVELOPE_NODES {
            let mut times = [None; 3];
            for (i, key) in [
                "attack_10_to_90_seconds",
                "decay_to_within_10_percent_of_sustain_seconds",
                "release_90_to_10_seconds",
            ]
            .into_iter()
            .enumerate()
            {
                let av = a.envelope[node]
                    .get(key)
                    .ok_or("missing generator envelope measure")?;
                let bv = b.envelope[node]
                    .get(key)
                    .ok_or("missing generator envelope measure")?;
                times[i] = match (av.as_f64(), bv.as_f64()) {
                    (Some(a), Some(b)) => Some(relative(a, b, 100.)?),
                    (None, None) if i == 1 && av.is_null() && bv.is_null() => None,
                    _ => {
                        matching_resolved_envelope_times = false;
                        None
                    }
                };
            }
            envelopes_pass &= times.iter().flatten().all(|v| *v <= 0.1);
            errors.insert(node.into(), json!(times));
        }
    }
    let harmonic_errors_db = if case.measures_audio() {
        let ah = a.harmonics_db_volts.ok_or("missing audio harmonics")?;
        let bh = b.harmonics_db_volts.ok_or("missing audio harmonics")?;
        let mut errors = [0.; 10];
        for i in 0..10 {
            if !ah[i].is_finite() || !bh[i].is_finite() {
                return Err("nonfinite harmonic level".into());
            }
            errors[i] = (bh[i] - ah[i]).abs();
            if !errors[i].is_finite() {
                return Err("nonfinite harmonic error".into());
            }
        }
        Some(errors)
    } else {
        None
    };
    let setup = case.setup();
    let aligned = if case.measures_audio() {
        Some(aligned_residual(
            x,
            y,
            setup.key_on_seconds + 0.06,
            setup.key_on_seconds + setup.key_duration_seconds - 0.005,
            a.output_primary_period_seconds,
            b.output_primary_period_seconds,
        )?)
    } else {
        None
    };
    let residual_db = aligned.map(|a| a.0);
    let meets_reference_targets = vco_period_errors_ppm.iter().all(|v| *v <= 58.)
        && output_period_error_ppm.is_none_or(|v| v <= 58.)
        && matching_resolved_envelope_times
        && envelopes_pass
        && harmonic_errors_db.is_none_or(|v| v.iter().all(|v| *v <= 0.1))
        && residual_db.is_none_or(|v| v <= -60.);
    let within_cent = |a: f64, b: f64| (1200. * (b / a).log2()).abs() <= 1.;
    let meets_preview_residual = a
        .vco_periods_seconds
        .iter()
        .zip(b.vco_periods_seconds)
        .all(|(a, b)| within_cent(*a, b))
        && a.output_period_seconds
            .zip(b.output_period_seconds)
            .is_none_or(|(a, b)| within_cent(a, b))
        && residual_db.is_none_or(|v| v <= -40.);
    Ok(Comparison {
        vco_period_errors_ppm,
        output_period_error_ppm,
        envelope_time_errors_percent: errors.into(),
        matching_resolved_envelope_times,
        harmonic_errors_db,
        residual_db,
        alignment_time_scale: aligned.map(|a| a.1),
        alignment_offset_seconds: aligned.map(|a| a.2),
        meets_reference_targets,
        meets_preview_residual,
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
    pub collapsed: bool,
}
impl StudyRun {
    pub fn qualifies(&self, comparison: &Comparison, preview: bool) -> bool {
        !self.timed_out
            && !self.collapsed
            && self.startup.is_ok()
            && self.measured.is_ok()
            && if preview {
                comparison.meets_preview_residual
            } else {
                comparison.meets_reference_targets
            }
    }
}

/// D33 classifies one exact timestep collapse as a rung result. All other
/// diagnostics still pass through D31's strict gate and remain errors.
pub fn collapse_diagnostic(log: &str) -> Result<Option<Value>, String> {
    let lines: Vec<_> = log.lines().collect();
    let initial: Vec<_> = lines
        .iter()
        .filter(|l| {
            l.trim().starts_with(
                "doAnalyses: TRAN:  Timestep too small; initial timepoint: trouble with ",
            )
        })
        .collect();
    if !initial.is_empty() {
        if initial.len() != 1 {
            return Err("duplicate initial-timepoint collapse".into());
        }
        let diagnostic = initial[0].trim();
        let element = diagnostic
            .strip_prefix("doAnalyses: TRAN:  Timestep too small; initial timepoint: trouble with ")
            .ok_or("missing initial collapse element")?;
        if element.is_empty() {
            return Err("missing initial collapse element".into());
        }
        // This is a failed rung, never an accepted operating point. Its
        // secondary write error follows from having no transient vectors.
        let expected = [
            "Note: Starting dynamic gmin stepping",
            "Warning: Dynamic gmin stepping failed",
            "Note: Starting true gmin stepping",
            "Warning: True gmin stepping failed",
            "Note: Starting source stepping",
            "Warning: source stepping failed",
            "Note: Transient op started",
            "Error: Transient op failed, timestep too small",
            "Error: The operating point could not be simulated successfully.",
            "Error: Finding the operating point for transient simulation failed",
            "No. of Data Rows : 0",
            diagnostic,
            "tran simulation(s) aborted",
            "Warning from checkvalid: vector eg1_j12 is not available or has zero length.",
            "Error during 'write': no writable vector found.",
            "ngspice-47 done",
        ];
        let mut observed = Vec::new();
        for line in lines.iter().map(|l| l.trim()) {
            if line
                .split(|c: char| !c.is_ascii_alphanumeric())
                .any(|w| w.eq_ignore_ascii_case("nan"))
            {
                return Err("nonfinite initial collapse diagnostic".into());
            }
            let lower = line.to_ascii_lowercase();
            if expected.contains(&line)
                || [
                    "warning",
                    "error",
                    "singular matrix",
                    "timestep too small",
                    "aborted",
                    "doanalyses:",
                    "stepping",
                    "transient op",
                    "initial transient solution",
                    "no. of data rows",
                    "ngspice-47 done",
                    "unknown model",
                    "unknown subckt",
                    "could not find",
                    "no such vector",
                    "iteration limit reached",
                ]
                .iter()
                .any(|s| lower.contains(s))
            {
                observed.push(line);
            }
        }
        if observed != expected {
            return Err("unrecognized or incomplete initial-timepoint collapse".into());
        }
        return Ok(Some(
            json!({"diagnostic":diagnostic,"initial_timepoint":true,
            "time_seconds":0.,"attempted_step_seconds":null,"element":element,
            "operating_point_stage":"failed transient operating-point fallback"}),
        ));
    }
    let matches: Vec<_> = lines
        .iter()
        .enumerate()
        .filter(|(_, l)| l.to_ascii_lowercase().contains("timestep too small"))
        .collect();
    if matches.is_empty() {
        return Ok(None);
    }
    if matches.len() != 1 {
        return Err("multiple or malformed collapse diagnostics".into());
    }
    let (index, line) = matches[0];
    let fields = line
        .trim()
        .strip_prefix("doAnalyses: TRAN:  Timestep too small; time = ")
        .ok_or("unrecognized collapse diagnostic")?;
    let (time, rest) = fields
        .split_once(", timestep = ")
        .ok_or("missing collapse time")?;
    let (step, element) = rest
        .split_once(": trouble with ")
        .ok_or("missing collapse element")?;
    let time = time.parse::<f64>().map_err(|e| e.to_string())?;
    let step = step.parse::<f64>().map_err(|e| e.to_string())?;
    if !time.is_finite()
        || !(0. ..=DURATION).contains(&time)
        || !step.is_finite()
        || step <= 0.
        || element.is_empty()
    {
        return Err("invalid collapse evidence".into());
    }
    let aborted: Vec<_> = lines
        .iter()
        .enumerate()
        .filter(|(_, l)| l.trim() == "tran simulation(s) aborted")
        .collect();
    if aborted.len() != 1 || aborted[0].0 <= index {
        return Err("missing or misplaced collapse abort".into());
    }
    let clean = lines
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != index && *i != aborted[0].0)
        .map(|(_, l)| *l)
        .collect::<Vec<_>>()
        .join("\n");
    let stage = voice::validate_log(&clean)?;
    Ok(Some(
        json!({"diagnostic":line.trim(),"time_seconds":time,"attempted_step_seconds":step,
        "element":element,"operating_point_stage":stage}),
    ))
}

fn collapsed_run(
    log: &str,
    case: Case,
    options: SolverOptions,
    out: &Path,
    cpu: f64,
) -> Result<Option<StudyRun>, String> {
    let Some(mut evidence) = collapse_diagnostic(log)? else {
        return Ok(None);
    };
    if !cpu.is_finite() || cpu <= 0. {
        return Err("invalid collapsed run cost".into());
    }
    if evidence["initial_timepoint"] == true {
        if out.join("plot0.raw").exists() {
            return Err("initial collapse unexpectedly has a transient rawfile".into());
        }
        let stats = note::statistics(log);
        evidence["rejected_step_fraction"] = json!(collapse_rejected_step_fraction(log, &stats)?);
        evidence["statistics"] = stats;
        evidence["time_steps"] = json!({"saved_points":0,"saved_steps":0,"reached_seconds":null,"smallest_steps":[],"error":"no transient timepoints"});
        let startup =
            Err::<Value, _>("operating point failed before the first transient point".to_string());
        evidence["startup"] = json!(startup);
        evidence["hold_voltage_at_20_ms"] = json!({"Err":"no transient timepoints"});
        note::write_json(&out.join("collapse.json"), &evidence)?;
        return Ok(Some(StudyRun {
            startup,
            measured: Err(evidence["diagnostic"]
                .as_str()
                .ok_or("missing diagnostic")?
                .into()),
            cpu_seconds: cpu,
            timed_out: false,
            collapsed: true,
        }));
    }
    let mut plots = plugin_kit_spice::parse_raw(
        &std::fs::read(out.join("plot0.raw")).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    if plots.len() != 1 {
        return Err("missing or extra collapsed transient".into());
    }
    let plot = plots.remove(0);
    let reached = *plot
        .get("time")
        .and_then(|t| t.last())
        .ok_or("missing collapse coverage")?;
    if !reached.is_finite() || reached >= DURATION || !cpu.is_finite() || cpu <= 0. {
        return Err("invalid collapsed run cost or coverage".into());
    }
    voice::validate_with_step(&plot, reached, options.maximum_step_seconds)?;
    let stats = note::statistics(log);
    evidence["statistics"] = stats.clone();
    evidence["rejected_step_fraction"] = json!(rejected_step_fraction(&stats)?);
    evidence["time_steps"] = note::time_steps(&plot)?;
    let startup = measurements::readiness(&plot, case.setup().key_on_seconds);
    evidence["startup"] = json!(startup);
    evidence["hold_voltage_at_20_ms"] = json!(measurements::voltage_at(
        &plot,
        "keyboard_key_storage",
        voice::PREVIOUS_NOTE_HOLD
    ));
    note::write_json(&out.join("collapse.json"), &evidence)?;
    Ok(Some(StudyRun {
        startup,
        measured: Err(evidence["diagnostic"]
            .as_str()
            .ok_or("missing diagnostic")?
            .into()),
        cpu_seconds: cpu,
        timed_out: false,
        collapsed: true,
    }))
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

/// Zero accepted points are valid accounting only for the exact recorded
/// initial-timepoint collapse, with zero transient iterations and timepoints.
pub fn collapse_rejected_step_fraction(log: &str, statistics: &Value) -> Result<f64, String> {
    if collapse_diagnostic(log)?.is_some_and(|v| v["initial_timepoint"] == true) {
        let rejected = statistics["Rejected timepoints"]
            .as_f64()
            .ok_or("missing rejected steps")?;
        if statistics["Accepted timepoints"] != 0.
            || statistics["Transient timepoints"] != 0.
            || statistics["Transient iterations"] != 0.
            || !rejected.is_finite()
            || rejected <= 0.
            || rejected.fract() != 0.
        {
            return Err("invalid initial collapse accounting".into());
        }
        Ok(1.)
    } else {
        rejected_step_fraction(statistics)
    }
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
        collapsed: false,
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
    let mut info: Value = serde_json::from_str(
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
            collapsed: false,
        });
    }
    let stats = note::statistics(&log);
    let cpu = stats["Total analysis time (seconds)"]
        .as_f64()
        .ok_or("missing CPU cost")?;
    if !cpu.is_finite() || cpu <= 0. {
        return Err("invalid CPU cost".into());
    }
    if let Some(run) = collapsed_run(&log, case, options, out, cpu)? {
        if info["status"] == "running" {
            let (status, child_cpu) = child_accounting(out)?;
            info["status"] = json!("collapse");
            info["statistics"] = stats;
            info["child_exit_status"] = json!(status);
            info["child_cpu_seconds"] = json!(child_cpu);
            info["operating_point"] = json!(voice::validate_log(&log));
            info["collapse"] = collapse_diagnostic(&log)?.ok_or("missing collapse")?;
            info["rejected_step_fraction"] =
                json!(collapse_rejected_step_fraction(&log, &info["statistics"])?);
            info["recovered_after_recorder_interruption"] = json!(true);
            note::write_json(&out.join("settings.json"), &info)?;
        }
        return Ok(run);
    }
    voice::validate_log(&log)?;
    rejected_step_fraction(&stats)?;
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

fn child_accounting(out: &Path) -> Result<(i32, f64), String> {
    let status = std::fs::read_to_string(out.join("child-status.txt"))
        .map_err(|e| e.to_string())?
        .trim()
        .parse::<i32>()
        .map_err(|e| e.to_string())?;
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
    Ok((status, cpu))
}

/// Read a retained run or start the original Linux study with a child CPU limit.
pub fn run(
    ng: &Ngspice,
    case: Case,
    options: SolverOptions,
    out: &Path,
) -> Result<StudyRun, String> {
    if out.join("settings.json").exists() {
        return retained(ng, case, options, out);
    }
    run_fresh(ng, case, options, out)
}

#[cfg(not(unix))]
fn run_fresh(_: &Ngspice, _: Case, _: SolverOptions, _: &Path) -> Result<StudyRun, String> {
    Err("fresh convergence runs require Linux /proc/loadavg and Bash CPU accounting".into())
}

#[cfg(unix)]
fn run_fresh(
    ng: &Ngspice,
    case: Case,
    options: SolverOptions,
    out: &Path,
) -> Result<StudyRun, String> {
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
    let (status, cpu) = child_accounting(out)?;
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
            collapsed: false,
        });
    }
    let collapsed = if result.is_err() {
        match collapsed_run(&log, case, options, out, cpu) {
            Ok(run) => run,
            Err(error) => {
                info["status"] = json!("simulator-failure");
                info["error"] = json!(error);
                note::write_json(&out.join("settings.json"), &info)?;
                return Err(error);
            }
        }
    } else {
        None
    };
    if let Some(run) = collapsed {
        info["status"] = json!("collapse");
        info["collapse"] = collapse_diagnostic(&log)?.ok_or("missing collapse")?;
        info["rejected_step_fraction"] =
            json!(collapse_rejected_step_fraction(&log, &info["statistics"])?);
        info.as_object_mut()
            .ok_or("run metadata object")?
            .remove("rejected_step_fraction_error");
        info["partial_time_steps"] = serde_json::from_str::<Value>(
            &std::fs::read_to_string(out.join("collapse.json")).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?["time_steps"]
            .clone();
        note::write_json(&out.join("settings.json"), &info)?;
        return Ok(run);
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

pub fn eligible_candidates(
    runs: &[Vec<StudyRun>],
    comparisons: &[Vec<Result<Comparison, String>>],
) -> Result<Vec<usize>, String> {
    if runs.len() != RUNGS.len()
        || comparisons.len() != RUNGS.len()
        || runs.iter().any(|r| r.len() != Case::ALL.len())
        || comparisons.iter().any(|r| r.len() != Case::ALL.len())
    {
        return Err("incomplete candidate comparison grid".into());
    }
    if !runs[BASELINE_INDEX]
        .iter()
        .all(|r| r.startup.is_ok() && r.measured.is_ok() && !r.collapsed && !r.timed_out)
    {
        return Ok(vec![]);
    }
    Ok((0..BASELINE_INDEX)
        .filter(|i| {
            comparisons[*i]
                .iter()
                .zip(&runs[*i])
                .all(|(c, r)| c.as_ref().is_ok_and(|c| r.qualifies(c, false)))
        })
        .collect())
}

/// D40 completes the seven planned rungs, recording collapses and CPU limits.
/// L3e is the comparison baseline; L5 is informational.
pub fn execute(root: &Path) -> Result<(), String> {
    execute_from(root, 0)
}

fn run_cases(
    ng: &Ngspice,
    options: SolverOptions,
    root: &Path,
    label: &str,
) -> Result<Vec<StudyRun>, String> {
    std::thread::scope(|scope| {
        let handles: Vec<_> = Case::ALL
            .into_iter()
            .map(|case| {
                let out = root.join(format!("{label}-{}", case.id()));
                scope.spawn(move || run(ng, case, options, &out))
            })
            .collect();
        // Join every case before starting another rung. The kit's global
        // slots cap these four processes together with other workers.
        let results: Vec<_> = handles
            .into_iter()
            .map(|h| {
                h.join()
                    .map_err(|_| "study case panicked".to_string())
                    .and_then(|r| r)
            })
            .collect();
        results.into_iter().collect()
    })
}

pub fn execute_from(root: &Path, first_level: usize) -> Result<(), String> {
    let first = RUNGS
        .iter()
        .position(|r| r.label == format!("L{first_level}"))
        .ok_or("first study rung outside the ladder")?;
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
    let order: Vec<_> = (first..RUNGS.len()).chain(0..first).collect();
    let mut summary = json!({"status":"running","rungs":RUNGS,"execution_order":order.iter().map(|i|RUNGS[*i].label).collect::<Vec<_>>(),
        "cases":Case::ALL,"runs":[],"comparison_label":"L3e","selection_candidates":["L0","L1","L3","L3h","L3q"],
        "informational_labels":["L5"],"rejected_step_fraction_definition":"rejected / (accepted + rejected)",
        "targets":{"period_ppm":58.,"envelope_time_percent":0.1,"harmonics_db":0.1,"residual_db":-60.,"preview_residual_db":-40.},
        "proofs":{},"policy":"D40: record all 28 planned runs. Other simulator errors stop. L3e self-comparison cannot select a reference."});
    note::write_json(&root.join("study.json"), &summary)?;
    let result = (|| -> Result<(), String> {
        let mut runs = vec![None; RUNGS.len()];
        for i in order {
            let rung = RUNGS[i];
            for case in Case::ALL {
                summary["runs"].as_array_mut().ok_or("run array")?.push(json!({"label":rung.label,"case":case,"directory":root.join(format!("{}-{}",rung.label,case.id()))}));
            }
            note::write_json(&root.join("study.json"), &summary)?;
            runs[i] = Some(run_cases(&ng, rung.options, root, rung.label)?);
        }
        let runs = runs
            .into_iter()
            .collect::<Option<Vec<_>>>()
            .ok_or("incomplete ladder")?;
        if (0..Case::ALL.len()).any(|j| runs.iter().all(|l| l[j].timed_out)) {
            return Err("a case exceeded its CPU limit at every rung".into());
        }
        summary["informational_cases_all_collapsed"] =
            json!(runs[6..].iter().all(|l| l.iter().all(|r| r.collapsed)));
        let baseline = BASELINE_INDEX;
        let comparisons: Vec<Vec<_>> = runs
            .iter()
            .map(|level| {
                Case::ALL
                    .into_iter()
                    .enumerate()
                    .map(|(j, case)| comparison(&runs[baseline][j], &level[j], case))
                    .collect()
            })
            .collect();
        summary["comparisons_against_baseline"] = json!(comparisons);
        let baseline_ready = runs[baseline]
            .iter()
            .all(|r| r.startup.is_ok() && r.measured.is_ok() && !r.collapsed && !r.timed_out);
        summary["baseline_guards_and_measures_pass"] = json!(baseline_ready);
        note::write_json(&root.join("study.json"), &summary)?;
        let eligible = eligible_candidates(&runs, &comparisons)?;
        summary["eligible_candidates"] =
            json!(eligible.iter().map(|i| RUNGS[*i].label).collect::<Vec<_>>());
        let preview = (0..baseline).find(|i| {
            baseline_ready
                && comparisons[*i]
                    .iter()
                    .zip(&runs[*i])
                    .all(|(c, r)| c.as_ref().is_ok_and(|c| r.qualifies(c, true)))
        });
        if let Some(i) = preview {
            summary["preview_candidate_label"] = json!(RUNGS[i].label);
            summary["preview_candidate_options"] = json!(RUNGS[i].options);
            summary["preview_speedup_against_baseline"] = json!(
                (0..Case::ALL.len())
                    .map(|j| runs[baseline][j].cpu_seconds / runs[i][j].cpu_seconds)
                    .collect::<Vec<_>>()
            );
        }
        if eligible.is_empty() {
            summary["status"] = json!("no-choice");
            summary["reason"] = json!(
                "No independent candidate meets every target and start guard against L3e; report measured gaps for the lead."
            );
            return Ok(());
        }
        let mut chosen = None;
        for i in eligible {
            let options = RUNGS[i].options.half_step();
            let half = if let Some(k) = RUNGS.iter().position(|r| r.options == options) {
                runs[k].clone()
            } else {
                run_cases(&ng, options, root, &format!("half-{}", RUNGS[i].label))?
            };
            let proof: Vec<_> = Case::ALL
                .into_iter()
                .enumerate()
                .map(|(j, case)| comparison(&half[j], &runs[i][j], case))
                .collect();
            let guards: Vec<_> = half
                .iter()
                .map(|r| r.startup.is_ok() && !r.timed_out && !r.collapsed)
                .collect();
            summary["proofs"][RUNGS[i].label] = json!({"comparisons":proof,"half_step_guards_pass":guards,"half_step_options":options});
            note::write_json(&root.join("study.json"), &summary)?;
            if proof
                .iter()
                .zip(&guards)
                .all(|(c, g)| *g && c.as_ref().is_ok_and(|c| c.meets_reference_targets))
            {
                chosen = Some(i);
                break;
            }
        }
        let Some(chosen) = chosen else {
            summary["status"] = json!("no-proved-choice");
            summary["reason"] = json!("Every eligible candidate misses its half-step proof.");
            return Ok(());
        };
        summary["reference_label"] = json!(RUNGS[chosen].label);
        summary["reference_options"] = json!(RUNGS[chosen].options);
        let preview = preview.ok_or("no preview meets residual and startup targets")?;
        summary["preview_label"] = json!(RUNGS[preview].label);
        summary["preview_options"] = json!(RUNGS[preview].options);
        summary["preview_speedup_by_case"] = json!(
            (0..Case::ALL.len())
                .map(|j| runs[chosen][j].cpu_seconds / runs[preview][j].cpu_seconds)
                .collect::<Vec<_>>()
        );
        summary["preview_speedup_total"] = json!(
            runs[chosen].iter().map(|r| r.cpu_seconds).sum::<f64>()
                / runs[preview].iter().map(|r| r.cpu_seconds).sum::<f64>()
        );
        Ok(())
    })();
    if result.is_err() {
        summary["status"] = json!("failed");
    } else if summary["status"] == "running" {
        summary["status"] = json!("complete");
    }
    if let Err(error) = &result {
        summary["error"] = json!(error);
    }
    note::write_json(&root.join("study.json"), &summary)?;
    result
}
