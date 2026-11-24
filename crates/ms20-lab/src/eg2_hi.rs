//! Continuous EG2 bench with a verified <=1 us time grid around source and CMOS edges.
//! The extra voltage source is electrically isolated. Its alternating PWL breakpoints
//! constrain ngspice's time grid without changing any EG2 part or cutting the transient.

use ms20_circuit::{Panel, Trims, circuit::Build, part::Section};
use plugin_kit_spice::{Ngspice, Plot};
use std::{fmt::Write, path::Path};

pub const EDGE: f64 = 10e-6;
pub const FINE: f64 = 1e-6;
pub const NAMES: [&str; 18] = [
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
    "eg2_comparator_base",
    "eg2_trigger_ac",
    "eg2_hold_second_gate",
    "eg2_trigger_pulse_inverted",
    "eg2_hold_first_drive",
    "eg2_hold_charge",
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
    deck_on(Build::DRAWING, &Trims::FACTORY, panel, notes, stop, windows)
}

/// As [`deck`], with EG2 built as `build` with `trims` (the drawing's with the factory trims in
/// [`deck`]; the real-time models' re-verification on a calibrated build).
pub fn deck_on(
    build: Build,
    trims: &Trims,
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
    let original = crate::filters::deck_with(&[Section::Eg2], false, panel, trims, build)?;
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
    validate_step(p, stop, windows, 100e-6)
}

pub fn validate_step(p: &Plot, stop: f64, windows: &[Window], step: f64) -> Result<(), String> {
    let t = p.get("time").ok_or("missing time")?;
    if t.len() < 2
        || t[0] != 0.0
        || !t.iter().all(|v| v.is_finite())
        || t[t.len() - 1] < stop - 1e-9
        || t.windows(2)
            .any(|w| w[1] <= w[0] || w[1] - w[0] > step + 1e-10)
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
    run_with_step(ng, panel, notes, stop, work, 100e-6)
}

/// As `run`, with the transient's maximum step outside the 1 us windows set to `step`
/// (the original bench's 100 us, or one host sample so that the reference's own linear
/// interpolation cannot dominate a comparison at the host rate).
pub fn run_with_step(
    ng: &Ngspice,
    panel: &Panel,
    notes: &[(f64, f64)],
    stop: f64,
    work: &Path,
    step: f64,
) -> Result<(Plot, Vec<Window>), String> {
    run_with_options(ng, panel, notes, stop, work, step, "")
}

/// As `run_with_step`, with `options` (for example "reltol=1e-5 trtol=1") appended to the
/// deck's own `.options` line: a convergence check of the reference, not its default.
pub fn run_with_options(
    ng: &Ngspice,
    panel: &Panel,
    notes: &[(f64, f64)],
    stop: f64,
    work: &Path,
    step: f64,
    options: &str,
) -> Result<(Plot, Vec<Window>), String> {
    run_on(
        ng,
        Build::DRAWING,
        &Trims::FACTORY,
        panel,
        notes,
        stop,
        work,
        step,
        options,
    )
}

/// As [`run_with_options`], with EG2 built as `build` with `trims` ([`deck_on`]).
#[allow(clippy::too_many_arguments)]
pub fn run_on(
    ng: &Ngspice,
    build: Build,
    trims: &Trims,
    panel: &Panel,
    notes: &[(f64, f64)],
    stop: f64,
    work: &Path,
    step: f64,
    options: &str,
) -> Result<(Plot, Vec<Window>), String> {
    if !step.is_finite() || !(FINE..=100e-6).contains(&step) {
        return Err("invalid EG2 maximum step".into());
    }
    if options.contains('\n') {
        return Err("invalid EG2 options".into());
    }
    let simulate = |windows: &[Window], name: &str| -> Result<Plot, String> {
        let mut d = deck_on(build, trims, panel, notes, stop, windows)?;
        if !options.is_empty() {
            const LINE: &str = ".options method=gear maxord=2";
            if !d.contains(LINE) {
                return Err("EG2 deck options changed".into());
            }
            d = d.replacen(LINE, &format!("{LINE} {options}"), 1);
        }
        let plots = ng
            .run(
                &d,
                &[&format!("tran {step:.6e} {stop:.12e} 0 {step:.6e}")],
                &work.join(name),
            )
            .map_err(|e| e.to_string())?;
        let p = plots.into_iter().next().ok_or("missing transient")?;
        validate_step(&p, stop, windows, step)?;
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

/// The reference's gate edges: crossings of half the 15 V rail, named as the model's.
pub fn reference_events(p: &Plot) -> Result<Vec<(f64, &'static str)>, String> {
    let t = p.get("time").ok_or("time")?;
    let mut out = Vec::new();
    for (name, up, down) in [
        ("eg2_trigger_collector", "TriggerOn", "TriggerOff"),
        ("eg2_hold_logic", "HoldOn", "HoldOff"),
        ("eg2_attack_gate", "AttackOff", "AttackOn"),
    ] {
        let v = p.get(name).ok_or_else(|| format!("missing {name}"))?;
        for k in 1..t.len() {
            if (v[k - 1] < 7.5 && v[k] >= 7.5) || (v[k - 1] > 7.5 && v[k] <= 7.5) {
                let at = t[k - 1] + (7.5 - v[k - 1]) / (v[k] - v[k - 1]) * (t[k] - t[k - 1]);
                out.push((at, if v[k] > v[k - 1] { up } else { down }));
            }
        }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    Ok(out)
}

/// One between-event segment's comparison.
#[derive(Debug, Clone)]
pub struct Segment {
    pub from: f64,
    pub to: f64,
    pub shift: f64,
    pub vca: f64,
    pub reverse: f64,
    /// Reference times of each output's largest difference.
    pub vca_at: f64,
    pub reverse_at: f64,
    pub points: usize,
}

/// The edge comparison: events matched one to one by type, each offset gated on its own;
/// between events, segment starts aligned by translation only (no stretching or level
/// change) and one host sample excluded at each end; also the unaligned difference.
/// `aligned` compares the model's own host-rate samples with the reference interpolated
/// at those instants (the reference is continuous; the model has no value between its
/// samples). `aligned_native` instead interpolates the model at the reference's native
/// points, as the earlier rounds did; across a fast step between two host samples that
/// interpolation, not the model, makes a difference, so it is reported, not gated.
#[derive(Debug, Clone)]
pub struct Comparison {
    pub reference: Vec<(f64, &'static str)>,
    pub offsets: Vec<f64>,
    pub segments: Vec<Segment>,
    pub aligned: [f64; 2],
    pub aligned_native: [f64; 2],
    pub absolute: [f64; 2],
    pub points: usize,
}

fn interpolate(t: &[f64], v: &[f64], at: f64) -> f64 {
    if at <= t[0] {
        return v[0];
    }
    if at >= t[t.len() - 1] {
        return v[v.len() - 1];
    }
    let k = t.partition_point(|x| *x < at).clamp(1, t.len() - 1);
    v[k - 1] + (v[k] - v[k - 1]) * (at - t[k - 1]) / (t[k] - t[k - 1])
}

/// `model` holds the model's events; `times`, `vca` and `reverse` its host-rate output.
pub fn compare(
    p: &Plot,
    model: &[(f64, &'static str)],
    times: &[f64],
    vca: &[f64],
    reverse: &[f64],
    stop: f64,
    sample: f64,
) -> Result<Comparison, String> {
    let reference = reference_events(p)?;
    if model.len() != reference.len() {
        return Err(format!(
            "event count: model {} against reference {}: {model:?} / {reference:?}",
            model.len(),
            reference.len()
        ));
    }
    let mut offsets = Vec::new();
    for ((tm, em), (tr, er)) in model.iter().zip(&reference) {
        if em != er {
            return Err(format!(
                "event sequence: model {em} at {tm}, reference {er} at {tr}"
            ));
        }
        offsets.push(tm - tr);
    }
    if times.len() != vca.len() || times.len() != reverse.len() || times.len() < 2 {
        return Err("short or mismatched model output".into());
    }
    if [vca, reverse]
        .iter()
        .any(|v| !v.iter().all(|x| x.is_finite()))
    {
        return Err("non-finite model output".into());
    }
    let rt = p.get("time").ok_or("time")?;
    let refs = [
        p.get("eg2_vca").ok_or("vca")?,
        p.get("eg2_reverse").ok_or("reverse")?,
    ];
    let mut absolute = [0.0f64; 2];
    for (i, values) in [vca, reverse].iter().enumerate() {
        for (&t, &v) in times.iter().zip(values.iter()) {
            absolute[i] = absolute[i].max((v - interpolate(rt, refs[i], t)).abs());
        }
    }
    let mut pairs = vec![(0.0, 0.0)];
    pairs.extend(model.iter().zip(&reference).map(|(a, b)| (a.0, b.0)));
    pairs.push((stop, stop));
    let mut segments = Vec::new();
    let mut aligned = [0.0f64; 2];
    let mut aligned_native = [0.0f64; 2];
    let mut points = 0;
    for w in pairs.windows(2) {
        let ((tm, tr), (tm1, tr1)) = (w[0], w[1]);
        let shift = tm - tr;
        let lo = tr + sample;
        let hi = tr1.min(tm1 - shift) - sample;
        let mut seg = Segment {
            from: tr,
            to: tr1,
            shift,
            vca: 0.0,
            reverse: 0.0,
            vca_at: tr,
            reverse_at: tr,
            points: 0,
        };
        // The model's samples, the reference interpolated at their aligned instants.
        for (k, &at) in times
            .iter()
            .enumerate()
            .take(times.partition_point(|t| *t < hi + shift))
            .skip(times.partition_point(|t| *t < lo + shift))
        {
            let e0 = (vca[k] - interpolate(rt, refs[0], at - shift)).abs();
            let e1 = (reverse[k] - interpolate(rt, refs[1], at - shift)).abs();
            if e0 > seg.vca {
                seg.vca = e0;
                seg.vca_at = at - shift;
            }
            if e1 > seg.reverse {
                seg.reverse = e1;
                seg.reverse_at = at - shift;
            }
            seg.points += 1;
        }
        for (k, &at) in rt
            .iter()
            .enumerate()
            .take(rt.partition_point(|t| *t < hi))
            .skip(rt.partition_point(|t| *t < lo))
        {
            aligned_native[0] =
                aligned_native[0].max((interpolate(times, vca, at + shift) - refs[0][k]).abs());
            aligned_native[1] =
                aligned_native[1].max((interpolate(times, reverse, at + shift) - refs[1][k]).abs());
        }
        aligned[0] = aligned[0].max(seg.vca);
        aligned[1] = aligned[1].max(seg.reverse);
        points += seg.points;
        segments.push(seg);
    }
    Ok(Comparison {
        reference,
        offsets,
        segments,
        aligned,
        aligned_native,
        absolute,
        points,
    })
}
