//! First-run audio conversion. This is not the reference's convergence study.
use plugin_kit_spice::Plot;
use std::{f64::consts::PI, path::Path};

pub const RATE: u32 = 96_000;
const OVERSAMPLE: usize = 8;

/// Reject partial, mismatched, non-finite or inadequately sampled transient results.
pub fn validate(plot: &Plot, duration: f64) -> Result<(), String> {
    if !duration.is_finite() || duration <= 0.0 {
        return Err("invalid transient duration".into());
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
        .any(|t| t[1] <= t[0] || t[1] - t[0] > 2e-6 * (1.0 + 1e-8))
    {
        return Err("non-monotonic time or step above 2 us".into());
    }
    Ok(())
}

/// Linear interpolation at 768 kHz, followed by a 513-tap Blackman low-pass at 44 kHz.
/// The centered filter extends endpoints constantly, without moving the note in time.
pub fn from_plot(plot: &Plot, node: &str, duration: f64) -> Result<Vec<f32>, String> {
    validate(plot, duration)?;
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
