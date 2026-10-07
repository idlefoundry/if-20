//! First-note waveform measurements, with their resolution recorded explicitly.
use crate::audio;
use plugin_kit_spice::Plot;
use serde_json::{Value, json};

/// Five consecutive periods must agree in period and swing within 5 percent.
/// The 0.1 V floor excludes the millivolt kick of a stopped timing capacitor.
pub fn startup(plot: &Plot) -> Result<Value, String> {
    let time = plot.get("time").ok_or("missing startup time")?;
    if time.len() < 4
        || time.iter().any(|v| !v.is_finite())
        || time.windows(2).any(|w| w[1] <= w[0])
    {
        return Err("short or invalid startup time".into());
    }
    let mut result = serde_json::Map::new();
    for name in ["vco1_ramp", "vco2_ramp"] {
        let y = plot.get(name).ok_or("missing oscillator ramp")?;
        if y.len() != time.len() || y.iter().any(|v| !v.is_finite()) {
            return Err(format!("short or non-finite {name}"));
        }
        let first = time.partition_point(|v| *v < 0.00105);
        let tail = y.get(first..).ok_or("short startup")?;
        let lo = tail.iter().copied().fold(f64::INFINITY, f64::min);
        let hi = tail.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        if hi - lo < 0.1 {
            return Err(format!(
                "{name} has no steady swing: only {:.9} V after the kick",
                hi - lo
            ));
        }
        let crossings = plugin_kit_spice::crossings(&time[first..], tail, (lo + hi) / 2., true);
        if crossings.len() < 6 {
            return Err(format!("{name} has fewer than five complete periods"));
        }
        let c = &crossings[crossings.len() - 6..];
        let periods: Vec<_> = c.windows(2).map(|w| w[1] - w[0]).collect();
        let mean = periods.iter().sum::<f64>() / 5.;
        let spread = periods
            .iter()
            .map(|p| (p / mean - 1.).abs())
            .fold(0., f64::max);
        let swings: Vec<_> = c
            .windows(2)
            .map(|w| {
                let a = time.partition_point(|t| *t < w[0]);
                let b = time.partition_point(|t| *t < w[1]);
                let slice = &y[a..b];
                slice.iter().copied().fold(f64::NEG_INFINITY, f64::max)
                    - slice.iter().copied().fold(f64::INFINITY, f64::min)
            })
            .collect();
        if periods.iter().any(|p| !p.is_finite() || *p <= 0.0)
            || swings.iter().any(|s| !s.is_finite() || *s < 0.1)
        {
            return Err(format!(
                "{name} has invalid periods or inadequate cycle swing"
            ));
        }
        let swing = swings.iter().sum::<f64>() / 5.;
        let swing_spread = swings
            .iter()
            .map(|s| (s / swing - 1.).abs())
            .fold(0., f64::max);
        if !mean.is_finite() || !swing.is_finite() || spread > 0.05 || swing_spread > 0.05 {
            return Err(format!(
                "{name} is not steady: period spread {spread}, swing spread {swing_spread}"
            ));
        }
        result.insert(name.into(),json!({"frequency_hz":1./mean,"swing_volts":swing,"maximum_relative_period_spread":spread,"maximum_relative_swing_spread":swing_spread,"steady_window_seconds":[c[0],c[5]]}));
    }
    Ok(result.into())
}

pub fn ramp_pitch(plot: &Plot, name: &str, start: f64, end: f64) -> Result<Value, String> {
    let time = plot.get("time").ok_or("missing pitch time")?;
    let y = plot.get(name).ok_or("missing pitch ramp")?;
    if y.len() != time.len()
        || time.len() < 4
        || time.iter().chain(y).any(|v| !v.is_finite())
        || !start.is_finite()
        || !end.is_finite()
        || start < 0.
        || end <= start
        || time[0] > start
        || *time.last().ok_or("short pitch")? < end
        || time.windows(2).any(|w| w[1] <= w[0])
    {
        return Err("invalid or short ramp pitch".into());
    }
    let a = time.partition_point(|t| *t < start);
    let b = time.partition_point(|t| *t <= end);
    let y = &y[a..b];
    let t = &time[a..b];
    let lo = y.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = y.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    if hi - lo < 0.1 {
        return Err("stopped oscillator".into());
    }
    let c = plugin_kit_spice::crossings(t, y, (lo + hi) / 2., true);
    if c.len() < 6 {
        return Err("fewer than five pitch periods".into());
    }
    let periods: Vec<_> = c.windows(2).map(|w| w[1] - w[0]).collect();
    let period = periods.iter().sum::<f64>() / periods.len() as f64;
    Ok(
        json!({"frequency_hz":1./period,"periods":periods.len(),"maximum_relative_period_spread":periods.iter().map(|p|(p/period-1.).abs()).fold(0.,f64::max),"window_seconds":[start,end]}),
    )
}

/// One-period centred RMS after subtracting each window's mean. Output timing
/// is limited by the carrier period, even when the electrical envelope is faster.
pub fn envelope(samples: &[f32], frequency: f64, on: f64, off: f64) -> Result<Value, String> {
    let rate = f64::from(audio::RATE);
    if !frequency.is_finite()
        || frequency <= 0.
        || !on.is_finite()
        || !off.is_finite()
        || on < 0.
        || off <= on + 0.05
        || samples.iter().any(|s| !s.is_finite())
    {
        return Err("invalid envelope input".into());
    }
    let window = (rate / frequency).round() as usize;
    let start = (on * rate).ceil() as usize;
    let release = (off * rate).ceil() as usize;
    if window < 4
        || window >= (0.05 * rate) as usize
        || window > samples.len() / 4
        || release + window >= samples.len()
    {
        return Err("short envelope input".into());
    }
    let mut sum = vec![0.];
    let mut squared = vec![0.];
    for sample in samples {
        let s = f64::from(*sample);
        sum.push(sum.last().ok_or("sum")? + s);
        squared.push(squared.last().ok_or("square")? + s * s);
    }
    let mut env = vec![0.; samples.len()];
    for (i, e) in env.iter_mut().enumerate() {
        let a = i.saturating_sub(window / 2);
        let b = (a + window).min(samples.len());
        let n = (b - a) as f64;
        let mean = (sum[b] - sum[a]) / n;
        *e = ((squared[b] - squared[a]) / n - mean * mean).max(0.).sqrt();
        if !e.is_finite() {
            return Err("non-finite output envelope".into());
        }
    }
    let (peak_index, &peak) = env[start..release]
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))
        .ok_or("empty note envelope")?;
    let peak_index = peak_index + start;
    if peak <= 1e-9 {
        return Err("silent note has no measurable envelope".into());
    }
    let sustain = env[release - (0.05 * rate) as usize..release - window / 2]
        .iter()
        .sum::<f64>()
        / ((0.05 * rate) as usize - window / 2) as f64;
    let crossing = |a: usize, b: usize, level: f64, rising: bool| -> Option<f64> {
        (a.max(1)..b.min(env.len())).find_map(|i| {
            let x = env[i - 1] - level;
            let y = env[i] - level;
            let hit = if rising {
                x < 0. && y >= 0.
            } else {
                x > 0. && y <= 0.
            };
            hit.then(|| (i as f64 - 1. + x / (x - y)) / rate)
        })
    };
    let a10 = crossing(
        start.saturating_sub(window),
        peak_index + 1,
        peak * 0.1,
        true,
    );
    let a90 = crossing(
        start.saturating_sub(window),
        peak_index + 1,
        peak * 0.9,
        true,
    );
    let decay = if sustain < peak * 0.9 {
        crossing(peak_index, release, sustain + 0.1 * (peak - sustain), false)
            .map(|t| t - peak_index as f64 / rate)
    } else {
        None
    };
    let release_level = env[release.saturating_sub(window)];
    let r90 = crossing(
        release.saturating_sub(window),
        env.len(),
        release_level * 0.9,
        false,
    );
    let r10 = crossing(
        release.saturating_sub(window),
        env.len(),
        release_level * 0.1,
        false,
    );
    let threshold = peak * 0.001;
    let last_above = env
        .iter()
        .enumerate()
        .skip(release)
        .rfind(|(_, e)| **e > threshold)
        .map(|(i, _)| i);
    let end = match last_above {
        Some(i) if i + 1 < env.len() => Some((i + 1) as f64 / rate),
        None => Some(off),
        _ => None,
    };
    Ok(
        json!({"method":"centred one-period RMS, local mean removed","resolution_seconds":window as f64/rate,"peak_rms_volts":peak,"sustain_rms_volts":sustain,"sustain_to_peak":sustain/peak,"attack_10_to_90_seconds":a10.zip(a90).map(|(a,b)|b-a),"attack_10_percent_at_seconds":a10,"attack_90_percent_at_seconds":a90,"decay_to_within_10_percent_of_sustain_seconds":decay,"decay_note":if decay.is_none(){"No separate decay resolved at sustain 1."}else{"Measured from output envelope peak."},"release_90_to_10_seconds":r90.zip(r10).map(|(a,b)|b-a),"release_60_db_after_key_off_seconds":end.map(|t|t-off),"export_end_seconds":end,"threshold_60_db_rms_volts":threshold}),
    )
}
