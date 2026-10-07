//! First-run audio conversion. This is not the reference's convergence study.
use plugin_kit_spice::Plot;
use std::{f64::consts::PI, path::Path};

pub const RATE: u32 = 96_000;
const OVERSAMPLE: usize = 8;

/// Reject partial, mismatched, non-finite or inadequately sampled transient results.
pub fn validate(plot: &Plot, duration: f64) -> Result<(), String> {
    validate_with_step(plot, duration, 2e-6)
}

pub fn validate_with_step(plot: &Plot, duration: f64, maximum_step: f64) -> Result<(), String> {
    if !duration.is_finite() || duration <= 0.0 {
        return Err("invalid transient duration".into());
    }
    if !maximum_step.is_finite() || maximum_step <= 0.0 {
        return Err("invalid maximum step".into());
    }
    let time = plot.get("time").ok_or("missing time vector")?;
    if time.len() < 4 || time[0] != 0.0 || *time.last().ok_or("empty time")? < duration - 1e-12 {
        return Err("short transient".into());
    }
    if plot.real.len() != plot.names.len() || !plot.complex.is_empty() {
        return Err("invalid real transient graph".into());
    }
    for (name, vector) in plot.names.iter().zip(&plot.real) {
        if vector.len() != time.len() || vector.iter().any(|v| !v.is_finite()) {
            return Err(format!("short or non-finite vector {name}"));
        }
    }
    if time
        .windows(2)
        .any(|t| t[1] <= t[0] || t[1] - t[0] > maximum_step * (1.0 + 1e-8))
    {
        return Err("non-monotonic time or step above requested maximum".into());
    }
    Ok(())
}

/// Linear interpolation at 768 kHz, followed by a 513-tap Blackman low-pass at 44 kHz.
/// The centered filter extends endpoints constantly, without moving the note in time.
pub fn from_plot(plot: &Plot, node: &str, duration: f64) -> Result<Vec<f32>, String> {
    from_plot_with_step(plot, node, duration, 2e-6)
}

pub fn from_plot_with_step(
    plot: &Plot,
    node: &str,
    duration: f64,
    maximum_step: f64,
) -> Result<Vec<f32>, String> {
    validate_with_step(plot, duration, maximum_step)?;
    let time = plot.get("time").ok_or("missing time")?;
    let voltage = plot
        .get(node)
        .ok_or_else(|| format!("missing output {node}"))?;
    let frames = (duration * f64::from(RATE)).round() as usize;
    let grid_rate = f64::from(RATE) * OVERSAMPLE as f64;
    let mut grid = Vec::with_capacity(frames * OVERSAMPLE + 1);
    let mut index = 0;
    for k in 0..=frames * OVERSAMPLE {
        let t = k as f64 / grid_rate;
        while index + 2 < time.len() && time[index + 1] < t {
            index += 1;
        }
        let fraction = ((t - time[index]) / (time[index + 1] - time[index])).clamp(0.0, 1.0);
        grid.push(voltage[index] + fraction * (voltage[index + 1] - voltage[index]));
    }
    let half = 256;
    let cutoff = 44_000.0 / grid_rate;
    let mut filter: Vec<f64> = (0..=2 * half)
        .map(|k| {
            let x = k as f64 - half as f64;
            let sinc = if x == 0.0 {
                2.0 * cutoff
            } else {
                (2.0 * PI * cutoff * x).sin() / (PI * x)
            };
            let phase = PI * k as f64 / half as f64;
            sinc * (0.42 - 0.5 * phase.cos() + 0.08 * (2.0 * phase).cos())
        })
        .collect();
    let sum: f64 = filter.iter().sum();
    for tap in &mut filter {
        *tap /= sum;
    }
    let mut samples = Vec::with_capacity(frames);
    for frame in 0..frames {
        let center = frame * OVERSAMPLE;
        let value: f64 = filter
            .iter()
            .enumerate()
            .map(|(k, tap)| {
                let index = (center + k).saturating_sub(half).min(grid.len() - 1);
                tap * grid[index]
            })
            .sum();
        let sample = value as f32;
        if !sample.is_finite() {
            return Err("audio conversion overflow".into());
        }
        samples.push(sample);
    }
    Ok(samples)
}

pub fn remove_dc(samples: &[f32]) -> Result<(Vec<f32>, f64), String> {
    if samples.is_empty() || samples.iter().any(|v| !v.is_finite()) {
        return Err("empty or non-finite audio".into());
    }
    let mean = samples.iter().map(|v| f64::from(*v)).sum::<f64>() / samples.len() as f64;
    let out: Vec<f32> = samples
        .iter()
        .map(|v| (f64::from(*v) - mean) as f32)
        .collect();
    if out.iter().any(|v| !v.is_finite()) {
        return Err("DC removal overflow".into());
    }
    Ok((out, mean))
}

/// Mono IEEE float WAV, with no level normalization: one sample unit is one volt.
pub fn write_wav(path: &Path, samples: &[f32]) -> Result<(), String> {
    if samples.is_empty() || samples.iter().any(|v| !v.is_finite()) {
        return Err("empty or non-finite WAV samples".into());
    }
    let size = u32::try_from(samples.len().checked_mul(4).ok_or("WAV too large")?)
        .map_err(|e| e.to_string())?;
    let mut bytes = Vec::with_capacity(size as usize + 56);
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(size.checked_add(48).ok_or("WAV too large")?).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt \x10\0\0\0");
    bytes.extend_from_slice(&3u16.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&RATE.to_le_bytes());
    bytes.extend_from_slice(&(RATE * 4).to_le_bytes());
    bytes.extend_from_slice(&4u16.to_le_bytes());
    bytes.extend_from_slice(&32u16.to_le_bytes());
    bytes.extend_from_slice(b"fact\x04\0\0\0");
    bytes.extend_from_slice(&(size / 4).to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&size.to_le_bytes());
    for sample in samples {
        bytes.extend_from_slice(&sample.to_le_bytes());
    }
    std::fs::write(path, bytes).map_err(|e| e.to_string())
}

/// Rising mean crossings over a steady interval. Report the spread as well as the mean.
pub fn pitch(samples: &[f32], start: f64, end: f64) -> Result<(f64, f64, usize), String> {
    if !start.is_finite()
        || !end.is_finite()
        || start < 0.0
        || end <= start
        || samples.iter().any(|v| !v.is_finite())
    {
        return Err("invalid pitch input".into());
    }
    let first = (start * f64::from(RATE)).ceil() as usize;
    let last = (end * f64::from(RATE)).floor() as usize;
    let window = samples.get(first..last).ok_or("short pitch input")?;
    if window.len() < 4 {
        return Err("short pitch interval".into());
    }
    let mean = window.iter().map(|v| f64::from(*v)).sum::<f64>() / window.len() as f64;
    let crossings: Vec<f64> = window
        .windows(2)
        .enumerate()
        .filter_map(|(k, pair)| {
            let a = f64::from(pair[0]) - mean;
            let b = f64::from(pair[1]) - mean;
            (a <= 0.0 && b > 0.0).then(|| (k as f64 - a / (b - a)) / f64::from(RATE))
        })
        .collect();
    if crossings.len() < 6 {
        return Err("fewer than five output periods".into());
    }
    let periods: Vec<f64> = crossings.windows(2).map(|t| t[1] - t[0]).collect();
    let period = periods.iter().sum::<f64>() / periods.len() as f64;
    let spread = periods
        .iter()
        .map(|p| (p / period - 1.0).abs())
        .fold(0.0, f64::max);
    if !period.is_finite() || period <= 0.0 || !spread.is_finite() {
        return Err("invalid output pitch periods".into());
    }
    Ok((1.0 / period, spread, periods.len()))
}

/// Normalised autocorrelation over 40 to 5000 Hz. Select the shortest strong
/// local peak, rather than counting extra mean crossings in a complex wave.
/// A parabolic fit locates the peak between samples. This measures one output
/// period estimate; two detuned oscillators need their separate ramp pitches too.
pub fn periodic_pitch(samples: &[f32], start: f64, end: f64) -> Result<(f64, f64, usize), String> {
    if !start.is_finite()
        || !end.is_finite()
        || start < 0.
        || end <= start
        || samples.iter().any(|v| !v.is_finite())
    {
        return Err("invalid periodic pitch input".into());
    }
    let rate = f64::from(RATE);
    let first = (start * rate).ceil() as usize;
    let last = (end * rate).floor() as usize;
    let input = samples
        .get(first..last)
        .ok_or("short periodic pitch input")?;
    if input.len() < (0.05 * rate) as usize {
        return Err("short periodic pitch window".into());
    }
    let mean = input.iter().map(|v| f64::from(*v)).sum::<f64>() / input.len() as f64;
    let y: Vec<_> = input.iter().map(|v| f64::from(*v) - mean).collect();
    let mut energy = vec![0.];
    for v in &y {
        energy.push(energy.last().ok_or("energy")? + v * v);
    }
    let total = *energy.last().ok_or("empty energy")?;
    if !total.is_finite() || total / (input.len() as f64) < 1e-18 {
        return Err("silent periodic pitch input".into());
    }
    let low = (rate / 5000.).ceil() as usize;
    let high = ((rate / 40.).floor() as usize).min(input.len() / 5);
    let mut correlation = vec![0.; high + 2];
    for (lag, c) in correlation.iter_mut().enumerate().skip(low - 1) {
        let n = y.len() - lag;
        let dot = y[..n]
            .iter()
            .zip(&y[lag..])
            .map(|(a, b)| a * b)
            .sum::<f64>();
        let denom = (energy[n] * (total - energy[lag])).sqrt();
        if !denom.is_finite() || denom <= 0. {
            return Err("invalid pitch correlation energy".into());
        }
        *c = dot / denom;
        if !c.is_finite() {
            return Err("non-finite pitch correlation".into());
        }
    }
    let peaks: Vec<_> = (low..=high)
        .filter(|i| correlation[*i] >= correlation[*i - 1] && correlation[*i] > correlation[*i + 1])
        .collect();
    let strongest = peaks
        .iter()
        .map(|i| correlation[*i])
        .fold(f64::NEG_INFINITY, f64::max);
    if strongest < 0.9 {
        return Err("output has no strong periodic correlation".into());
    }
    let index = *peaks
        .iter()
        .find(|i| correlation[**i] >= strongest * 0.98)
        .ok_or("missing periodic pitch peak")?;
    let left = correlation[index - 1];
    let center = correlation[index];
    let right = correlation[index + 1];
    let offset = 0.5 * (left - right) / (left - 2. * center + right);
    let period = index as f64 + offset;
    if !period.is_finite() || period <= 0. || offset.abs() > 0.5 {
        return Err("invalid pitch peak interpolation".into());
    }
    Ok((
        rate / period,
        center,
        (input.len() as f64 / period).floor() as usize,
    ))
}
