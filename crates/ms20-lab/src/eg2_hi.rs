//! Continuous EG2 bench with a verified <=1 us time grid around source and CMOS edges.
//! The extra voltage source is electrically isolated. Its alternating PWL breakpoints
//! constrain ngspice's time grid without changing any EG2 part or cutting the transient.

use ms20_circuit::{Panel, Trims, part::Section};
use plugin_kit_spice::{Ngspice, Plot};
use std::{fmt::Write, path::Path};

pub const EDGE: f64 = 10e-6;
pub const FINE: f64 = 1e-6;
pub const NAMES: [&str; 12] = [
    "eg2_vca",
    "eg2_reverse",
    "eg2_attack_gate",
    "eg2_decay_gate",
    "eg2_hold_logic",
    "eg2_env",
    "eg2_hold_cap",
    "eg2_trigger_pulse",
    "eg2_c41_top",
    "eg2_trigger_collector",
    "eg2_comparator_collector",
    "eg2_hold_first_gate",
];
const FIXTURE: &str = "v_fixture_gate keyboard_normal_trigger 0 PWL(0 5 1m 5 1.01m 0 3m 0 3.01m 5)";

#[derive(Debug, Clone, Copy)]
pub struct Window {
    pub from: f64,
    pub to: f64,
}

pub fn deck(
    panel: &Panel,
    notes: &[(f64, f64)],
    stop: f64,
    windows: &[Window],
) -> Result<String, String> {
    if !stop.is_finite() || stop <= 0.0 || notes.is_empty() {
        return Err("invalid EG2 duration/notes".into());
    }
    let mut last = 0.0;
    let mut source = String::from("v_fixture_gate keyboard_normal_trigger 0 PWL(0 5");
    for &(on, off) in notes {
        if !on.is_finite()
            || !off.is_finite()
            || on < last + EDGE
            || off <= on + EDGE
            || off + EDGE >= stop
        {
            return Err("invalid EG2 note ordering".into());
        }
        write!(
            source,
            " {on:.12e} 5 {:.12e} 0 {off:.12e} 0 {:.12e} 5",
            on + EDGE,
            off + EDGE
        )
        .expect("string");
        last = off;
    }
    source.push(')');
    let original = crate::filters::deck(&[Section::Eg2], false, panel, &Trims::FACTORY)?;
    if !original.contains(FIXTURE) {
        return Err("EG2 source fixture changed".into());
    }
    let mut s = original.replace(FIXTURE, &source);
    if !windows.is_empty() {
        s.push_str("v_eg2_fine_grid eg2_fine_grid 0 PWL(0 0");
        let mut previous = 0i64;
        for w in windows {
            if !w.from.is_finite()
                || !w.to.is_finite()
                || w.from <= 0.0
                || w.to <= w.from
                || w.to >= stop
            {
                return Err("invalid fine window".into());
            }
            let first = (w.from / FINE).floor() as i64;
            let final_at = (w.to / FINE).ceil() as i64;
            if first <= previous {
                return Err("overlapping/unordered fine windows".into());
            }
            for k in first..=final_at {
                write!(s, " {:.12e} {}", k as f64 * FINE, (k - first) % 2).expect("string");
            }
            previous = final_at;
        }
        s.push_str(")\n");
    }
    s.push_str(".save");
    for n in NAMES {
        write!(s, " v({n})").expect("string");
    }
    s.push('\n');
    Ok(s)
}

pub fn validate(p: &Plot, stop: f64, windows: &[Window]) -> Result<(), String> {
    let t = p.get("time").ok_or("missing time")?;
    if t.len() < 2
        || t[0] != 0.0
        || !t.iter().all(|v| v.is_finite())
        || t[t.len() - 1] < stop - 1e-9
        || t.windows(2)
            .any(|w| w[1] <= w[0] || w[1] - w[0] > 100e-6 + 1e-10)
    {
        return Err("invalid/short/coarse time".into());
    }
    for n in NAMES {
        let v = p.get(n).ok_or_else(|| format!("missing {n}"))?;
        if v.len() != t.len() || !v.iter().all(|v| v.is_finite()) {
            return Err(format!("invalid {n}"));
        }
    }
    for w in windows {
        let a = t.partition_point(|x| *x < w.from);
        let b = t.partition_point(|x| *x <= w.to);
        if b.saturating_sub(a) < 2 || t[a..b].windows(2).any(|v| v[1] - v[0] > FINE + 1e-10) {
            return Err(format!("fine window {}..{} exceeds 1 us", w.from, w.to));
        }
    }
    Ok(())
}

/// All three gate outputs, not only externally supplied trigger edges, define refinement.
pub fn windows(p: &Plot, notes: &[(f64, f64)], stop: f64) -> Result<Vec<Window>, String> {
    validate(p, stop, &[])?;
    let t = p.get("time").ok_or("time")?;
    let mut edges: Vec<f64> = notes.iter().flat_map(|&(on, off)| [on, off]).collect();
    for n in ["eg2_attack_gate", "eg2_decay_gate", "eg2_hold_logic"] {
        let v = p.get(n).ok_or("gate")?;
        for k in 1..t.len() {
            if (v[k - 1] < 7.5 && v[k] >= 7.5) || (v[k - 1] > 7.5 && v[k] <= 7.5) {
                edges.push(t[k]);
            }
        }
    }
    edges.sort_by(f64::total_cmp);
    let mut out: Vec<Window> = Vec::new();
    for edge in edges {
        let w = Window {
            from: (edge - 0.0005).max(2e-6),
            to: (edge + 0.0005).min(stop - 2e-6),
        };
        if let Some(last) = out.last_mut()
            && w.from <= last.to + 2e-6
        {
            last.to = last.to.max(w.to);
        } else {
            out.push(w);
        }
    }
    Ok(out)
}

pub fn run(
    ng: &Ngspice,
    panel: &Panel,
    notes: &[(f64, f64)],
    stop: f64,
    work: &Path,
) -> Result<(Plot, Vec<Window>), String> {
    let simulate = |windows: &[Window], name: &str| -> Result<Plot, String> {
        let d = deck(panel, notes, stop, windows)?;
        let plots = ng
            .run(
                &d,
                &[&format!("tran 100u {stop:.12e} 0 100u")],
                &work.join(name),
            )
            .map_err(|e| e.to_string())?;
        let p = plots.into_iter().next().ok_or("missing transient")?;
        validate(&p, stop, windows)?;
        Ok(p)
    };
    let coarse = simulate(&[], "coarse")?;
    let intervals = windows(&coarse, notes, stop)?;
    let fine = simulate(&intervals, "fine")?;
    // A newly exposed edge must itself fall in a fine window; never silently certify
    // an unrefined switching event that the coarse predictor missed.
    let t = fine.get("time").ok_or("time")?;
    for n in ["eg2_attack_gate", "eg2_decay_gate", "eg2_hold_logic"] {
        let v = fine.get(n).ok_or("gate")?;
        for k in 1..t.len() {
            if ((v[k - 1] < 7.5 && v[k] >= 7.5) || (v[k - 1] > 7.5 && v[k] <= 7.5))
                && !intervals.iter().any(|w| t[k - 1] >= w.from && t[k] <= w.to)
            {
                return Err(format!("unrefined {n} edge at {}", t[k]));
            }
        }
    }
    Ok((fine, intervals))
}
