//! First-note waveform measurements, with their resolution recorded explicitly.
use crate::{audio, voice};
use plugin_kit_spice::Plot;
use serde_json::{Value, json};

pub const PERIOD_LIMIT: f64 = 0.001;
pub const SETTLING_WINDOW: f64 = 0.01;

/// D23 requires ten measured cycles, within 0.1 percent both of their mean
/// period and cycle to cycle. Record the first qualified window and the last.
pub fn startup(plot: &Plot) -> Result<Value, String> {
    startup_after(plot, 20e-6)
}

fn startup_after(plot: &Plot, after: f64) -> Result<Value, String> {
    let time = checked_time(plot)?;
    let mut result = serde_json::Map::new();
    for name in ["vco1_ramp", "vco2_ramp"] {
        let y = checked_vector(plot, name, time.len())?;
        let first = time.partition_point(|v| *v < after);
        let tail = &y[first..];
        let lo = tail.iter().copied().fold(f64::INFINITY, f64::min);
        let hi = tail.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        if hi - lo < 0.1 {
            return Err(format!(
                "{name} remains at equilibrium: swing {:.9} V",
                hi - lo
            ));
        }
        let crossings = plugin_kit_spice::crossings(&time[first..], tail, (lo + hi) / 2., true);
        let evaluate = |c: &[f64]| -> Result<Value, String> {
            let periods: Vec<_> = c.windows(2).map(|w| w[1] - w[0]).collect();
            let mean = periods.iter().sum::<f64>() / 10.;
            let spread = periods
                .iter()
                .map(|p| (p / mean - 1.).abs())
                .fold(0., f64::max);
            let adjacent = periods
                .windows(2)
                .map(|p| (p[1] / p[0] - 1.).abs())
                .fold(0., f64::max);
            let a = time.partition_point(|t| *t < c[0]);
            let b = time.partition_point(|t| *t < c[10]);
            let swing = y[a..b].iter().copied().fold(f64::NEG_INFINITY, f64::max)
                - y[a..b].iter().copied().fold(f64::INFINITY, f64::min);
            if !mean.is_finite()
                || periods.iter().any(|p| !p.is_finite() || *p <= 0.)
                || !swing.is_finite()
                || swing < 0.1
                || spread > PERIOD_LIMIT
                || adjacent > PERIOD_LIMIT
            {
                return Err(format!(
                    "{name} is not steady over ten cycles: mean-period spread {spread}, cycle-to-cycle change {adjacent}"
                ));
            }
            Ok(
                json!({"frequency_hz":1./mean,"swing_volts":swing,"maximum_relative_period_spread":spread,"maximum_cycle_to_cycle_period_change":adjacent,"period_limit":PERIOD_LIMIT,"cycles":10,"steady_window_seconds":[c[0],c[10]],"condition_met_at_seconds":c[10]}),
            )
        };
        if crossings.len() < 11 {
            return Err(format!("{name} has fewer than ten complete cycles"));
        }
        let initial = crossings
            .windows(11)
            .find_map(|c| evaluate(c).ok())
            .ok_or_else(|| format!("{name} never meets the ten-cycle 0.1 percent limit"))?;
        let mut last = evaluate(&crossings[crossings.len() - 11..])?;
        last["first_steady_window_seconds"] = initial["steady_window_seconds"].clone();
        last["condition_met_at_seconds"] = initial["condition_met_at_seconds"].clone();
        result.insert(name.into(), last);
    }
    Ok(result.into())
}

fn checked_time(plot: &Plot) -> Result<&[f64], String> {
    let t = plot.get("time").ok_or("missing time")?;
    if t.len() < 4 || t.iter().any(|v| !v.is_finite()) || t.windows(2).any(|w| w[1] <= w[0]) {
        return Err("short or invalid measurement time".into());
    }
    Ok(t)
}
fn checked_vector<'a>(plot: &'a Plot, name: &str, length: usize) -> Result<&'a [f64], String> {
    let y = plot.get(name).ok_or_else(|| format!("missing {name}"))?;
    if y.len() != length || y.iter().any(|v| !v.is_finite()) {
        return Err(format!("short or non-finite {name}"));
    }
    Ok(y)
}

/// Settling means every output remains within 0.1 percent of its released
/// excursion (at least 1 uV) around the measured final plateau for 10 ms.
/// Released outputs can have a nonzero DC level; do not force them to zero.
pub fn released_envelopes(plot: &Plot) -> Result<Value, String> {
    released_envelopes_after(plot, 20e-6)
}

fn released_envelopes_after(plot: &Plot, after: f64) -> Result<Value, String> {
    let time = checked_time(plot)?;
    let end = *time.last().ok_or("short envelope settling")?;
    if end - after < 2. * SETTLING_WINDOW {
        return Err("short envelope settling window".into());
    }
    let first = time.partition_point(|t| *t < after);
    let tail = time.partition_point(|t| *t < end - SETTLING_WINDOW);
    let mut result = serde_json::Map::new();
    for (label, nodes) in [
        (
            "eg1",
            &[
                "eg1_negative",
                "eg1_reverse",
                "eg1_vco",
                "eg1_j12",
                "eg1_mvca",
            ][..],
        ),
        ("eg2", &["eg2_vca", "eg2_vcf", "eg2_reverse"][..]),
    ] {
        let mut outputs = serde_json::Map::new();
        let mut confirmed: f64 = 0.;
        for name in nodes {
            let y = checked_vector(plot, name, time.len())?;
            let plateau = y[tail..].iter().sum::<f64>() / (y.len() - tail) as f64;
            let excursion = y[first..]
                .iter()
                .map(|v| (*v - plateau).abs())
                .fold(0., f64::max);
            let tolerance = (excursion * 0.001).max(1e-6);
            let last_above = y
                .iter()
                .enumerate()
                .skip(first)
                .rfind(|(_, v)| (**v - plateau).abs() > tolerance)
                .map(|(i, _)| i);
            let index = last_above.map_or(first, |i| i + 1);
            if index >= time.len() || end - time[index] < SETTLING_WINDOW {
                return Err(format!("{name} has not settled for 10 ms"));
            }
            let at = time[index];
            let condition = at + SETTLING_WINDOW;
            confirmed = confirmed.max(condition);
            outputs.insert((*name).into(),json!({"released_plateau_volts":plateau,"excursion_volts":excursion,"settling_tolerance_volts":tolerance,"settled_at_seconds":at,"condition_met_at_seconds":condition,"confirmation_window_seconds":SETTLING_WINDOW}));
        }
        result.insert(
            label.into(),
            json!({"condition_met_at_seconds":confirmed,"outputs":outputs}),
        );
    }
    Ok(result.into())
}

/// D28: verify both conditions after the previous release and before the
/// second key press. Times remain absolute transient times.
pub fn readiness(plot: &Plot, before: f64) -> Result<Value, String> {
    let time = checked_time(plot)?;
    if plot
        .real
        .iter()
        .any(|v| v.len() != time.len() || v.iter().any(|n| !n.is_finite()))
    {
        return Err("short or non-finite readiness vector".into());
    }
    if !before.is_finite() || before <= 0. || *time.last().ok_or("short readiness")? < before - 2e-6
    {
        return Err("short readiness interval".into());
    }
    let length = time.partition_point(|t| *t <= before);
    let mut cut = plot.clone();
    for v in &mut cut.real {
        v.truncate(length);
    }
    let oscillators = startup_after(&cut, voice::PREVIOUS_NOTE_RELEASED)?;
    let envelopes = released_envelopes_after(&cut, voice::PREVIOUS_NOTE_RELEASED)?;
    let mut met: f64 = 0.;
    for node in ["vco1_ramp", "vco2_ramp"] {
        met = met.max(
            oscillators[node]["condition_met_at_seconds"]
                .as_f64()
                .ok_or("oscillator readiness")?,
        );
    }
    for node in ["eg1", "eg2"] {
        met = met.max(
            envelopes[node]["condition_met_at_seconds"]
                .as_f64()
                .ok_or("envelope readiness")?,
        );
    }
    Ok(
        json!({"oscillators":oscillators,"envelopes":envelopes,"all_conditions_met_at_seconds":met,"measured_after_seconds":voice::PREVIOUS_NOTE_RELEASED,"measured_until_seconds":cut.vec("time").last()}),
    )
}

/// Interpolate a saved voltage only when the finite native data cover it.
pub fn voltage_at(plot: &Plot, node: &str, at: f64) -> Result<f64, String> {
    let time = checked_time(plot)?;
    let values = checked_vector(plot, node, time.len())?;
    if !at.is_finite() || at < time[0] || at > time[time.len() - 1] {
        return Err("voltage measurement outside saved interval".into());
    }
    let b = time.partition_point(|t| *t < at);
    if time[b] == at {
        return Ok(values[b]);
    }
    let a = b - 1;
    Ok(values[a] + (values[b] - values[a]) * (at - time[a]) / (time[b] - time[a]))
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

/// Validate uniformly sampled audio before any recording or reference measure.
fn checked_audio(samples: &[f64], rate: f64, minimum: usize) -> Result<(), String> {
    if !rate.is_finite()
        || rate <= 0.
        || samples.len() < minimum
        || samples.iter().any(|x| !x.is_finite())
    {
        return Err("short or non-finite sampled measurement input".into());
    }
    let mean = samples.iter().sum::<f64>() / samples.len() as f64;
    let energy = samples.iter().map(|x| (x - mean).powi(2)).sum::<f64>();
    if !energy.is_finite() || energy <= 1e-24 {
        return Err("silent or overflowing measurement input".into());
    }
    Ok(())
}

fn spectrum(samples: &[f64], size: usize) -> Vec<f64> {
    let mean = samples.iter().sum::<f64>() / samples.len() as f64;
    let window = plugin_kit_analysis::fft::hann(samples.len());
    let mut real = vec![0.; size];
    let mut imaginary = vec![0.; size];
    for (i, x) in samples.iter().enumerate() {
        real[i] = (x - mean) * window[i];
    }
    plugin_kit_analysis::fft::fft(&mut real, &mut imaginary);
    (0..=size / 2)
        .map(|i| real[i].powi(2) + imaginary[i].powi(2))
        .collect()
}

/// Autocorrelation selects the shortest strong period in an explicitly supplied band.
/// A Hann spectrum refines its fundamental, with eightfold zero padding for interpolation.
/// Zero padding does not improve the window's resolution.
pub fn sampled_pitch(samples: &[f64], rate: f64, low: f64, high: f64) -> Result<f64, String> {
    checked_audio(samples, rate, 32)?;
    if !low.is_finite()
        || !high.is_finite()
        || low <= 0.
        || high <= low
        || high >= rate / 2.
        || samples.len() as f64 / rate * low < 5.
    {
        return Err("invalid pitch band or fewer than five periods".into());
    }
    let length = samples.len();
    let mean = samples.iter().sum::<f64>() / length as f64;
    let size = length.next_power_of_two() * 2;
    let mut real = vec![0.; size];
    let mut imaginary = vec![0.; size];
    let mut energy = vec![0.];
    for (i, x) in samples.iter().enumerate() {
        real[i] = x - mean;
        energy.push(energy.last().ok_or("energy")? + real[i] * real[i]);
    }
    plugin_kit_analysis::fft::fft(&mut real, &mut imaginary);
    for i in 0..size {
        real[i] = real[i] * real[i] + imaginary[i] * imaginary[i];
        imaginary[i] = 0.;
    }
    // Interpolate the correlation by padding its spectrum, keeping positive and
    // negative frequencies in place. Integer lags alone can prefer two cycles
    // when a high note's true period falls between samples.
    const SUBSAMPLES: usize = 8;
    let expanded_size = size * SUBSAMPLES;
    let mut expanded = vec![0.; expanded_size];
    expanded[0] = real[0];
    for i in 1..=size / 2 {
        let power = real[i] * if i == size / 2 { 0.5 } else { 1. };
        expanded[i] = power;
        expanded[expanded_size - i] = power;
    }
    let mut imaginary = vec![0.; expanded_size];
    plugin_kit_analysis::fft::fft(&mut expanded, &mut imaginary);
    let first = (rate / high * SUBSAMPLES as f64).floor() as usize;
    let last = ((rate / low * SUBSAMPLES as f64).ceil() as usize).min(length / 5 * SUBSAMPLES);
    if first < 2 * SUBSAMPLES || last <= first + 2 {
        return Err("unresolved pitch band".into());
    }
    let mut correlation = vec![0.; last + 2];
    for lag in first - 1..=last + 1 {
        let fraction = lag as f64 / SUBSAMPLES as f64;
        let denominator = (interpolate(&energy, length as f64 - fraction)
            * (energy[length] - interpolate(&energy, fraction)))
        .sqrt();
        if !denominator.is_finite() || denominator <= 0. {
            return Err("invalid autocorrelation energy".into());
        }
        correlation[lag] = expanded[lag] / size as f64 / denominator;
        if !correlation[lag].is_finite() {
            return Err("non-finite pitch autocorrelation".into());
        }
    }
    let peaks: Vec<_> = (first..=last)
        .filter(|i| correlation[*i] >= correlation[*i - 1] && correlation[*i] > correlation[*i + 1])
        .collect();
    let strongest = peaks
        .iter()
        .map(|i| correlation[*i])
        .fold(f64::NEG_INFINITY, f64::max);
    if !strongest.is_finite() || strongest < 0.7 {
        return Err("no strong periodic fundamental".into());
    }
    let k = *peaks
        .iter()
        .find(|i| correlation[**i] >= strongest * 0.98)
        .ok_or("period peak")?;
    let offset = 0.5 * (correlation[k - 1] - correlation[k + 1])
        / (correlation[k - 1] - 2. * correlation[k] + correlation[k + 1]);
    let coarse = rate * SUBSAMPLES as f64 / (k as f64 + offset);
    if !coarse.is_finite() || offset.abs() > 0.5 {
        return Err("invalid period interpolation".into());
    }
    let low = low.max(coarse * 0.9);
    let high = high.min(coarse * 1.1);
    let size = samples.len().next_power_of_two() * 8;
    let power = spectrum(samples, size);
    if power.iter().any(|p| !p.is_finite()) {
        return Err("non-finite pitch spectrum".into());
    }
    let a = (low * size as f64 / rate).ceil() as usize;
    let b = (high * size as f64 / rate).floor() as usize;
    let k = (a..=b)
        .max_by(|a, b| power[*a].total_cmp(&power[*b]))
        .ok_or("empty pitch band")?;
    if k <= a || k >= b || power[k] <= 1e-24 {
        return Err("pitch peak at band boundary or absent".into());
    }
    let (left, center, right) = (
        power[k - 1].max(1e-300).ln(),
        power[k].ln(),
        power[k + 1].max(1e-300).ln(),
    );
    let offset = 0.5 * (left - right) / (left - 2. * center + right);
    let frequency = (k as f64 + offset) * rate / size as f64;
    if !frequency.is_finite() || offset.abs() > 0.5 {
        return Err("invalid spectral pitch interpolation".into());
    }
    Ok(frequency)
}

/// The first twenty Hann-weighted sinusoidal projections, relative to harmonic one.
/// Harmonics at or above Nyquist are explicitly unavailable, never reported as zero.
pub fn harmonic_ratios(samples: &[f64], rate: f64, frequency: f64) -> Result<Value, String> {
    checked_audio(samples, rate, 32)?;
    if !frequency.is_finite()
        || frequency <= 0.
        || frequency >= rate / 2.
        || samples.len() as f64 / rate * frequency < 5.
    {
        return Err("invalid harmonic frequency or short interval".into());
    }
    let mean = samples.iter().sum::<f64>() / samples.len() as f64;
    let window = plugin_kit_analysis::fft::hann(samples.len());
    let mut powers = Vec::new();
    for h in 1..=20 {
        if frequency * h as f64 >= rate / 2. {
            powers.push(None);
            continue;
        }
        let angle = 2. * std::f64::consts::PI * frequency * h as f64 / rate;
        let (mut real, mut imaginary) = (0., 0.);
        for (i, x) in samples.iter().enumerate() {
            real += (x - mean) * window[i] * (angle * i as f64).cos();
            imaginary += (x - mean) * window[i] * (angle * i as f64).sin();
        }
        let power = real * real + imaginary * imaginary;
        if !power.is_finite() {
            return Err("non-finite harmonic projection".into());
        }
        powers.push(Some(power));
    }
    let fundamental = powers[0].ok_or("missing fundamental")?;
    if !fundamental.is_finite() || fundamental <= 1e-24 {
        return Err("absent fundamental".into());
    }
    let harmonics: Vec<_> = powers.iter().enumerate().map(|(i,p)| json!({
        "harmonic":i+1,"relative_db":p.map(|v|10.*(v.max(fundamental*1e-15)/fundamental).log10()),
        "status":if p.is_none(){"at or above Nyquist"}else{"measured; floor -150 dB"}
    })).collect();
    Ok(json!(harmonics))
}

fn cycle_edges(samples: &[f64], rate: f64, frequency: f64) -> Result<Vec<f64>, String> {
    checked_audio(samples, rate, 32)?;
    if !frequency.is_finite()
        || frequency <= 0.
        || frequency > rate / 8.
        || samples.len() as f64 * frequency / rate < 5.
    {
        return Err("short cycles or invalid frequency".into());
    }
    let period = rate / frequency;
    let derivative: Vec<_> = samples.windows(2).map(|w| w[1] - w[0]).collect();
    let edge = |a: usize, b: usize| -> Result<f64, String> {
        let k = (a..b)
            .max_by(|a, b| derivative[*a].total_cmp(&derivative[*b]))
            .ok_or("empty cycle edge interval")?;
        if derivative[k] <= 0. {
            return Err("cycle has no rising edge".into());
        }
        let (left, center, right) = (derivative[k - 1], derivative[k], derivative[k + 1]);
        let curvature = left - 2. * center + right;
        let offset = if curvature < 0. {
            0.5 * (left - right) / curvature
        } else {
            0.
        };
        if !offset.is_finite() || offset.abs() > 0.5 {
            return Err("invalid cycle edge interpolation".into());
        }
        Ok(k as f64 + 0.5 + offset)
    };
    // A mean crossing can multiply when AC coupling and ringing move a pulse's
    // threshold. Follow the strongest rising slope around each predicted period.
    let first = edge(
        (0.5 * period).ceil() as usize,
        (2.5 * period).floor() as usize,
    )?;
    let mut edges = vec![first];
    let mut previous = first;
    loop {
        let a = (previous + 0.8 * period).ceil() as usize;
        let b = (previous + 1.2 * period).floor() as usize;
        if b + 1 >= derivative.len() {
            break;
        }
        let at = edge(a, b)?;
        if at <= previous {
            return Err("nonmonotonic cycle edges".into());
        }
        edges.push(at);
        previous = at;
    }
    if edges.len() < 6 {
        return Err("fewer than five complete cycles".into());
    }
    Ok(edges)
}

fn interpolate(samples: &[f64], at: f64) -> f64 {
    let a = at.floor() as usize;
    samples[a] + (samples[a + 1] - samples[a]) * (at - a as f64)
}

fn cycle_duty(samples: &[f64], a: f64, b: f64) -> f64 {
    let cycle: Vec<_> = (0..512)
        .map(|i| interpolate(samples, a + (b - a) * i as f64 / 512.))
        .collect();
    let lo = cycle.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = cycle.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let threshold = (lo + hi) / 2.;
    let mut above = 0.;
    for i in 0..512 {
        let x = cycle[i] - threshold;
        let y = cycle[(i + 1) % 512] - threshold;
        above += if x >= 0. && y >= 0. {
            1.
        } else if x < 0. && y < 0. {
            0.
        } else if x >= 0. {
            x / (x - y)
        } else {
            y / (y - x)
        };
    }
    above / 512.
}

/// Every resolved cycle's pitch and positive duty, gain independent and polarity explicit.
pub fn cycle_track(samples: &[f64], rate: f64, frequency: f64) -> Result<Value, String> {
    let crossings = cycle_edges(samples, rate, frequency)?;
    let rows: Vec<_> = crossings
        .windows(2)
        .map(|c| {
            json!({
                "time_seconds":(c[0]+c[1])/2./rate,"frequency_hz":rate/(c[1]-c[0]),
                "positive_duty":cycle_duty(samples,c[0],c[1])
            })
        })
        .collect();
    Ok(json!(rows))
}

/// Fold independently measured cycles to remove slow gain changes, then measure their shape.
/// No absolute amplitude is returned or compared.
pub fn waveform_shape(
    samples: &[f64],
    rate: f64,
    frequency: f64,
    kind: &str,
) -> Result<Value, String> {
    if !["saw", "triangle", "pulse"].contains(&kind) {
        return Err("unknown waveform shape".into());
    }
    checked_audio(samples, rate, 32)?;
    if !frequency.is_finite()
        || frequency <= 0.
        || frequency > rate / 8.
        || samples.len() as f64 * frequency / rate < 5.
    {
        return Err("short shape interval or invalid frequency".into());
    }
    const BINS: usize = 1024;
    let period = rate / frequency;
    let cycles = ((samples.len() - 2) as f64 / period).floor() as usize;
    let mut folded = vec![0.; BINS];
    let mut individual = Vec::new();
    let mut duties = Vec::new();
    for k in 0..cycles {
        let a = k as f64 * period;
        let b = a + period;
        let cycle: Vec<_> = (0..BINS)
            .map(|i| interpolate(samples, a + period * i as f64 / BINS as f64))
            .collect();
        let lo = cycle.iter().copied().fold(f64::INFINITY, f64::min);
        let hi = cycle.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        if hi - lo <= 1e-12 {
            return Err("silent folded cycle".into());
        }
        let cycle: Vec<_> = cycle.iter().map(|x| (x - lo) / (hi - lo)).collect();
        for (out, x) in folded.iter_mut().zip(&cycle) {
            *out += x / cycles as f64;
        }
        individual.push(cycle);
        duties.push(cycle_duty(samples, a, b));
    }
    let periodic_residual = individual
        .iter()
        .flat_map(|c| c.iter().zip(&folded).map(|(x, y)| (x - y).powi(2)))
        .sum::<f64>()
        / (cycles * BINS) as f64;
    let minimum = folded.iter().copied().fold(f64::INFINITY, f64::min);
    let maximum = folded.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    if maximum - minimum <= 1e-12 {
        return Err("no coherent folded waveform".into());
    }
    for x in &mut folded {
        *x = (*x - minimum) / (maximum - minimum);
    }
    let lo = (0..BINS)
        .min_by(|a, b| folded[*a].total_cmp(&folded[*b]))
        .ok_or("minimum")?;
    let hi = (0..BINS)
        .max_by(|a, b| folded[*a].total_cmp(&folded[*b]))
        .ok_or("maximum")?;
    let rise = ((hi + BINS - lo) % BINS) as f64 / BINS as f64;
    let mut result = json!({"cycles":cycles,"sample_interval_seconds":1./rate,"samples_per_period":rate/frequency,"normalized_cycle_residual_rms":periodic_residual.sqrt()});
    if kind == "triangle" {
        result["rise_fraction"] = json!(rise);
        result["symmetry_error"] = json!((rise - 0.5).abs());
    }
    if kind == "pulse" {
        let duty = duties.iter().sum::<f64>() / duties.len() as f64;
        result["positive_duty"] = json!(duty);
        result["positive_duty_min"] = json!(duties.iter().copied().fold(f64::INFINITY, f64::min));
        result["positive_duty_max"] =
            json!(duties.iter().copied().fold(f64::NEG_INFINITY, f64::max));
        result["minority_duty"] = json!(duty.min(1. - duty));
    }
    if kind == "saw" {
        let edge = (0..BINS)
            .max_by(|a, b| {
                (folded[(*a + 1) % BINS] - folded[*a])
                    .abs()
                    .total_cmp(&(folded[(*b + 1) % BINS] - folded[*b]).abs())
            })
            .ok_or("reset edge")?;
        let sign = if folded[(edge + 1) % BINS] > folded[edge] {
            1.
        } else {
            -1.
        };
        // AC coupling can put the full-cycle maximum far from the reset. Measure
        // 10 to 90 percent of the local reset jump, bounded by its steep slope.
        let slope = |i: usize| sign * (folded[(i + 1) % BINS] - folded[i % BINS]);
        let steep = slope(edge);
        let pre = (1..BINS / 4)
            .find(|j| slope(edge + BINS - j) <= steep * 0.05)
            .ok_or("unresolved reset start")?;
        let post = (1..BINS / 4)
            .find(|j| slope(edge + j) <= steep * 0.05)
            .ok_or("unresolved reset end")?;
        let start = (edge + BINS - pre) % BINS;
        let length = pre + post + 1;
        let segment: Vec<_> = (0..=length)
            .map(|i| sign * folded[(start + i) % BINS])
            .collect();
        let jump = segment[length] - segment[0];
        if jump <= 0. {
            return Err("reset has no local jump".into());
        }
        let at = |fraction: f64| -> Result<f64, String> {
            let threshold = segment[0] + fraction * jump;
            (1..=length)
                .find_map(|i| {
                    (segment[i - 1] <= threshold && segment[i] > threshold).then(|| {
                        i as f64 - 1. + (threshold - segment[i - 1]) / (segment[i] - segment[i - 1])
                    })
                })
                .ok_or("reset threshold not crossed".into())
        };
        result["reset_10_to_90_seconds"] = json!((at(0.9)? - at(0.1)?) / BINS as f64 / frequency);
        result["reset_jump_fraction_of_cycle_swing"] = json!(jump);
        let reset_end = (start + length) % BINS;
        let ramp_length = BINS - length;
        let ramp: Vec<_> = (ramp_length / 10..ramp_length * 9 / 10)
            .map(|i| folded[(reset_end + i) % BINS])
            .collect();
        let n = ramp.len() as f64;
        let mean = ramp.iter().sum::<f64>() / n;
        let mx = (n - 1.) / 2.;
        let denom = (0..ramp.len())
            .map(|i| (i as f64 - mx).powi(2))
            .sum::<f64>();
        let slope = ramp
            .iter()
            .enumerate()
            .map(|(i, y)| (i as f64 - mx) * (y - mean))
            .sum::<f64>()
            / denom;
        let residual = ramp
            .iter()
            .enumerate()
            .map(|(i, y)| (y - mean - slope * (i as f64 - mx)).powi(2))
            .sum::<f64>();
        let total = ramp.iter().map(|y| (y - mean).powi(2)).sum::<f64>();
        if total <= 1e-24 {
            return Err("flat saw ramp".into());
        }
        result["ramp_r_squared"] = json!(1. - residual / total);
        result["ramp_normalized_rms_error"] = json!((residual / n).sqrt());
    }
    Ok(result)
}

/// Hann spectrogram's strongest line and its apparent -3 dB width, not a filter transfer Q.
pub fn spectral_peak_track(
    samples: &[f64],
    rate: f64,
    size: usize,
    hop: usize,
) -> Result<Value, String> {
    spectral_peak_track_in_band(
        samples,
        rate,
        size,
        hop,
        rate / size as f64,
        rate / 2. - rate / size as f64,
    )
}

/// Restrict spectrogram peaks to a declared band, for example audio-rate LFO proxies.
pub fn spectral_peak_track_in_band(
    samples: &[f64],
    rate: f64,
    size: usize,
    hop: usize,
    low: f64,
    high: f64,
) -> Result<Value, String> {
    checked_audio(samples, rate, size)?;
    if size < 64 || !size.is_power_of_two() || hop == 0 || hop > size {
        return Err("invalid spectrogram grid".into());
    }
    let bin = rate / size as f64;
    if !low.is_finite() || !high.is_finite() || low <= 0. || high <= low || high >= rate / 2. {
        return Err("invalid spectrogram frequency band".into());
    }
    let first = (low / bin).ceil() as usize;
    let last = (high / bin).floor() as usize;
    if first > last || last >= size / 2 {
        return Err("unresolved spectral band".into());
    }
    let mut rows = Vec::new();
    for a in (0..=samples.len() - size).step_by(hop) {
        let power = spectrum(&samples[a..a + size], size);
        if power.iter().any(|p| !p.is_finite()) {
            return Err("non-finite spectrogram".into());
        }
        let k = (first..=last)
            .max_by(|a, b| power[*a].total_cmp(&power[*b]))
            .ok_or("empty spectrum")?;
        let threshold = power[k] * 0.5;
        let mut left = k;
        let mut right = k;
        while left > 0 && power[left] > threshold {
            left -= 1;
        }
        while right + 1 < power.len() && power[right] > threshold {
            right += 1;
        }
        let crossing = |i: usize, j: usize| {
            i as f64 + (threshold - power[i]) / (power[j] - power[i]) * (j as f64 - i as f64)
        };
        let censored = power[left] > threshold || power[right] > threshold;
        let width =
            (!censored).then(|| (crossing(right, right - 1) - crossing(left, left + 1)) * bin);
        let l = power[k - 1].max(1e-300).ln();
        let c = power[k].max(1e-300).ln();
        let r = power[k + 1].max(1e-300).ln();
        let offset = (0.5 * (l - r) / (l - 2. * c + r)).clamp(-0.5, 0.5);
        let peak = (k as f64 + offset) * bin;
        let total = power.iter().sum::<f64>();
        if width.is_some_and(|w| !w.is_finite() || w <= 0.)
            || !peak.is_finite()
            || !total.is_finite()
            || total <= 1e-24
        {
            return Err(format!(
                "invalid spectral peak: frequency {peak}, width {width:?}, power {total}"
            ));
        }
        let concentration = power[k.saturating_sub(2)..=(k + 2).min(power.len() - 1)]
            .iter()
            .sum::<f64>()
            / total;
        rows.push(json!({"time_seconds":(a as f64+size as f64/2.)/rate,"peak_hz":peak,"apparent_width_hz":width,"apparent_peak_over_width":width.map(|w|peak/w),"window_limited":width.map(|w|w<=2.*bin),"width_status":if censored{"half-power crossing outside DC or Nyquist boundary"}else{"measured"},"peak_at_search_boundary":k==first || k==last,"five_bin_power_fraction":concentration}));
    }
    Ok(
        json!({"window_seconds":size as f64/rate,"bin_hz":bin,"hop_seconds":hop as f64/rate,"peak_search_band_hz":[low,high],"frames":rows}),
    )
}

/// Third-octave Welch powers, normalized to the 1 kHz band's power density.
/// The fitted density slope avoids the +3 dB/octave bandwidth of white-noise band power.
pub fn noise_slope(samples: &[f64], rate: f64) -> Result<Value, String> {
    const SIZE: usize = 16384;
    checked_audio(samples, rate, SIZE * 2)?;
    if rate < 24_000. {
        return Err("noise bands need at least 24 kHz sampling".into());
    }
    let mut power = vec![0.; SIZE / 2 + 1];
    let mut frames = 0;
    for a in (0..=samples.len() - SIZE).step_by(SIZE / 2) {
        for (sum, p) in power.iter_mut().zip(spectrum(&samples[a..a + SIZE], SIZE)) {
            *sum += p;
        }
        frames += 1;
    }
    let centers: Vec<_> = (-10..=10)
        .map(|i| 1000. * 2_f64.powf(i as f64 / 3.))
        .collect();
    let mut densities = Vec::new();
    let mut bands = Vec::new();
    for hz in centers {
        let lo = hz / 2_f64.powf(1. / 6.);
        let hi = hz * 2_f64.powf(1. / 6.);
        let bins: Vec<_> = power
            .iter()
            .enumerate()
            .filter(|(i, _)| {
                let f = *i as f64 * rate / SIZE as f64;
                f >= lo && f < hi
            })
            .collect();
        if bins.is_empty() {
            return Err("unresolved third-octave band".into());
        }
        let sum = bins.iter().map(|(_, p)| **p).sum::<f64>();
        if !sum.is_finite() || sum <= 0. {
            return Err("silent noise band".into());
        }
        let density = sum / bins.len() as f64;
        densities.push((hz, density));
        bands.push((hz, sum));
    }
    let reference = densities[10].1;
    let band_reference = bands[10].1;
    let fit: Vec<_> = densities
        .iter()
        .filter(|(f, _)| *f >= 125. && *f <= 8000.)
        .map(|(f, p)| ((f / 1000.).log2(), 10. * (p / reference).log10()))
        .collect();
    let mx = fit.iter().map(|p| p.0).sum::<f64>() / fit.len() as f64;
    let my = fit.iter().map(|p| p.1).sum::<f64>() / fit.len() as f64;
    let slope = fit.iter().map(|p| (p.0 - mx) * (p.1 - my)).sum::<f64>()
        / fit.iter().map(|p| (p.0 - mx).powi(2)).sum::<f64>();
    let rows:Vec<_>=densities.iter().zip(bands).map(|((hz,p),(_,sum))|json!({"center_hz":hz,"relative_density_db":10.*(p/reference).log10(),"relative_band_power_db":10.*(sum/band_reference).log10()})).collect();
    Ok(
        json!({"density_slope_db_per_octave":slope,"fit_band_hz":[125.,8000.],"window_seconds":SIZE as f64/rate,"welch_frames":frames,"bands":rows}),
    )
}

/// Follow the resonant ridge separately from a stronger low-frequency input tone.
/// The initial frequency band is explicit; subsequent frames search around the last peak.
/// End when fewer than four spectral bins cover the period, rather than inventing a tail Q.
pub fn resonance_ridge(
    samples: &[f64],
    rate: f64,
    size: usize,
    hop: usize,
    initial_low: f64,
    initial_high: f64,
) -> Result<Value, String> {
    checked_audio(samples, rate, size)?;
    if size < 64 || !size.is_power_of_two() || hop == 0 || hop > size {
        return Err("invalid ridge grid".into());
    }
    let bin = rate / size as f64;
    let mut low = initial_low;
    let mut high = initial_high;
    let mut rows = Vec::new();
    let mut stop_reason = "recording ended";
    for a in (0..=samples.len() - size).step_by(hop) {
        let measured =
            spectral_peak_track_in_band(&samples[a..a + size], rate, size, size, low, high)?;
        let mut row = measured["frames"][0].clone();
        row["time_seconds"] = json!((a as f64 + size as f64 / 2.) / rate);
        row["peak_search_band_hz"] = json!([low, high]);
        let f = row["peak_hz"].as_f64().ok_or("ridge frequency")?;
        if row["peak_at_search_boundary"] == true {
            stop_reason =
                "peak reached the search boundary; ridge identity is no longer established";
            break;
        }
        rows.push(row);
        if f < 4. * bin {
            stop_reason = "peak fell below four bins; low-frequency ridge is unresolved";
            break;
        }
        low = (f * 0.55).max(bin);
        high = (f * 1.4).min(rate / 2. - bin);
    }
    Ok(
        json!({"window_seconds":size as f64/rate,"bin_hz":bin,"hop_seconds":hop as f64/rate,"initial_search_band_hz":[initial_low,initial_high],"minimum_resolved_frequency_hz":4.*bin,"stop_reason":stop_reason,"frames":rows}),
    )
}
