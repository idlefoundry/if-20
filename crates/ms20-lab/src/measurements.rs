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
