//! The EG1 and MG benches the real-time models (`ms20::hi::eg1`, `ms20::hi::mg`) are held to:
//! the lab's isolated section deck (`filters::deck_with`) on a calibration's build, with EG1's
//! S-trigger replaced by a note pattern (idle high, 0 V held, 10 us edges, as EG2's bench) and
//! the MG started by the deck's own kick, every node the models name saved. Nothing in either
//! section is changed; the outputs are unloaded, as the isolated deck leaves them.

use crate::filters;
use ms20_circuit::{Panel, Trims, circuit::Build, part::Section};
use plugin_kit_spice::{Ngspice, Plot};
use std::{fmt::Write, path::Path};

/// The S-trigger's edges, s.
pub const EDGE: f64 = 10e-6;

/// EG1's saved nodes.
pub const EG1_NAMES: [&str; 16] = [
    "eg1_trigger",
    "eg1_trigger_collector",
    "eg1_delay_cap_terminal",
    "eg1_delay_cap",
    "eg1_delay_gate",
    "eg1_first",
    "eg1_control",
    "eg1_env",
    "eg1_buffer",
    "eg1_release_terminal",
    "eg1_attack_terminal",
    "eg1_negative",
    "eg1_reverse",
    "eg1_vco",
    "eg1_j12",
    "eg1_mvca",
];

/// The MG's saved nodes.
pub const MG_NAMES: [&str; 10] = [
    "mg_triangle",
    "mg_pulse",
    "mg_triangle_drive",
    "mg_square_drive",
    "mg_inverted_square",
    "mg_integration_sum",
    "mg_rate_feed",
    "mg_gate17",
    "mg_gate18",
    "mg_schmitt_plus",
];

const EG1_FIXTURE: &str = "v_fixture_gate eg2_trigger 0 PWL(0 5 1m 5 1.01m 0 3m 0 3.01m 5)";

/// The S-trigger's knots for `notes` ((on, off) pairs, s): `high` V idle, 0 V held, [`EDGE`]
/// ramps, as an ngspice PWL and as the model's linear source.
pub fn trigger_knots(notes: &[(f64, f64)], high: f64) -> Vec<(f64, f64)> {
    let mut k = vec![(0.0, high)];
    for &(on, off) in notes {
        k.extend([(on, high), (on + EDGE, 0.0), (off, 0.0), (off + EDGE, high)]);
    }
    k
}

/// EG1's deck on `build` with `trims` at `panel`, its trigger the note pattern.
pub fn eg1_deck(
    build: Build,
    trims: &Trims,
    panel: &Panel,
    notes: &[(f64, f64)],
    high: f64,
    stop: f64,
) -> Result<String, String> {
    if !stop.is_finite() || stop <= 0.0 || !high.is_finite() {
        return Err("invalid EG1 bench duration or level".into());
    }
    let mut last = 0.0;
    for &(on, off) in notes {
        if !on.is_finite()
            || !off.is_finite()
            || on < last + EDGE
            || off <= on + EDGE
            || off + EDGE >= stop
        {
            return Err("invalid EG1 note ordering".into());
        }
        last = off;
    }
    let mut source = String::from("v_fixture_gate eg2_trigger 0 PWL(");
    for (k, (t, v)) in trigger_knots(notes, high).iter().enumerate() {
        if k > 0 {
            source.push(' ');
        }
        write!(source, "{t:.12e} {v}").expect("string");
    }
    source.push(')');
    let original = filters::deck_with(&[Section::Eg1], false, panel, trims, build)?;
    if !original.contains(EG1_FIXTURE) {
        return Err("EG1 source fixture changed".into());
    }
    let mut s = original.replace(EG1_FIXTURE, &source);
    s.push_str(".save");
    for n in EG1_NAMES {
        write!(s, " v({n})").expect("string");
    }
    s.push('\n');
    Ok(s)
}

/// The MG's deck on `build` with `trims` at `panel` (started by the deck's 1 uA kick at 1 ms).
pub fn mg_deck(build: Build, trims: &Trims, panel: &Panel) -> Result<String, String> {
    let mut s = filters::deck_with(&[Section::ModulationGenerator], false, panel, trims, build)?;
    if !s.contains("i_fixture_mg_kick") {
        return Err("MG kick fixture changed".into());
    }
    s.push_str(".save");
    for n in MG_NAMES {
        write!(s, " v({n})").expect("string");
    }
    s.push('\n');
    Ok(s)
}

/// Checks a transient: time from 0 to `stop`, increasing, no step above `step`, and every
/// vector of `names` present, as long as time and finite.
pub fn validate(p: &Plot, names: &[&str], stop: f64, step: f64) -> Result<(), String> {
    let t = p.get("time").ok_or("missing time")?;
    if t.len() < 2
        || t[0] != 0.0
        || !t.iter().all(|v| v.is_finite())
        || t[t.len() - 1] < stop - 1e-9
        || t.windows(2)
            .any(|w| w[1] <= w[0] || w[1] - w[0] > step * (1.0 + 1e-6) + 1e-12)
    {
        return Err("invalid, short or coarse time".into());
    }
    for n in names {
        let v = p.get(n).ok_or_else(|| format!("missing {n}"))?;
        if v.len() != t.len() || !v.iter().all(|v| v.is_finite()) {
            return Err(format!("invalid {n}"));
        }
    }
    Ok(())
}

/// The decks' own options line, to which a run may append (a convergence setting such as
/// `reltol=1e-6`; the deck's defaults otherwise).
const OPTIONS: &str = ".options method=gear maxord=2";

/// Runs a deck's transient to `stop` with maximum step `step` in `work`, with `options`
/// appended to the deck's options, validated.
fn run(
    ng: &Ngspice,
    deck: &str,
    names: &[&str],
    stop: f64,
    step: f64,
    options: &str,
    work: &Path,
) -> Result<Plot, String> {
    if !step.is_finite() || step <= 0.0 || step > 1e-2 {
        return Err("invalid maximum step".into());
    }
    if options.contains('\n') || !deck.contains(OPTIONS) {
        return Err("invalid options or the deck's options line changed".into());
    }
    let deck = if options.is_empty() {
        deck.to_string()
    } else {
        deck.replacen(OPTIONS, &format!("{OPTIONS} {options}"), 1)
    };
    let deck = deck.as_str();
    let plots = ng
        .run(
            deck,
            &[&format!("tran {step:.6e} {stop:.12e} 0 {step:.6e}")],
            work,
        )
        .map_err(|e| e.to_string())?;
    let p = plots.into_iter().next().ok_or("missing transient")?;
    validate(&p, names, stop, step)?;
    Ok(p)
}

/// EG1's reference for a note pattern ([`eg1_deck`]), maximum step `step`.
#[allow(clippy::too_many_arguments)]
pub fn run_eg1(
    ng: &Ngspice,
    build: Build,
    trims: &Trims,
    panel: &Panel,
    notes: &[(f64, f64)],
    high: f64,
    stop: f64,
    step: f64,
    work: &Path,
) -> Result<Plot, String> {
    let deck = eg1_deck(build, trims, panel, notes, high, stop)?;
    run(ng, &deck, &EG1_NAMES, stop, step, "", work)
}

/// The MG's reference ([`mg_deck`]) to `stop`, maximum step `step`, `options` appended to the
/// deck's (the MG's comparisons use `reltol=1e-6`: at the default tolerances its turning
/// levels wander by 0.6 mV from cycle to cycle, `docs/realtime/eg1-mg-hi.md`).
#[allow(clippy::too_many_arguments)]
pub fn run_mg(
    ng: &Ngspice,
    build: Build,
    trims: &Trims,
    panel: &Panel,
    stop: f64,
    step: f64,
    options: &str,
    work: &Path,
) -> Result<Plot, String> {
    let deck = mg_deck(build, trims, panel)?;
    run(ng, &deck, &MG_NAMES, stop, step, options, work)
}

/// `y` at `t`, linear between the plot's points (as ngspice's own interpolation).
pub fn at(time: &[f64], y: &[f64], t: f64) -> f64 {
    let k = time.partition_point(|x| *x <= t).clamp(1, time.len() - 1);
    let (t0, t1) = (time[k - 1], time[k]);
    let f = ((t - t0) / (t1 - t0)).clamp(0.0, 1.0);
    y[k - 1] + f * (y[k] - y[k - 1])
}

/// The times `y` crosses `level` (linear between points), with the direction (+1 rising).
pub fn crossings(time: &[f64], y: &[f64], level: f64) -> Vec<(f64, f64)> {
    let mut out = Vec::new();
    for k in 1..time.len() {
        let (a, b) = (y[k - 1] - level, y[k] - level);
        if (a < 0.0 && b >= 0.0) || (a > 0.0 && b <= 0.0) {
            let f = a / (a - b);
            out.push((
                time[k - 1] + f * (time[k] - time[k - 1]),
                if b > a { 1.0 } else { -1.0 },
            ));
        }
    }
    out
}

/// EG1's nodes a model is compared on, in order.
pub const EG1_COMPARED: [&str; 7] = [
    "eg1_env",
    "eg1_buffer",
    "eg1_negative",
    "eg1_reverse",
    "eg1_vco",
    "eg1_j12",
    "eg1_mvca",
];

/// A model's run against EG1's reference.
#[derive(Debug, Clone)]
pub struct Eg1Comparison {
    /// The reference's `control` crossings of half the rail (time, +1 rising), and each
    /// model event's offset from its reference, s.
    pub reference: Vec<(f64, f64)>,
    pub offsets: Vec<f64>,
    /// The largest difference of each compared node between events, the model's segments
    /// translated onto the reference's (one sample either side of each event left out), V.
    pub aligned: [f64; 7],
    /// Where each aligned largest difference falls (reference time), s.
    pub aligned_at: [f64; 7],
    /// The same at the model's own times, unaligned (reported), V.
    pub absolute: [f64; 7],
    pub points: usize,
}

/// Compares a model's events (time, +1 rising) and its outputs (`columns` in
/// [`EG1_COMPARED`]'s order at `times`) with EG1's reference to `stop`.
pub fn compare_eg1(
    p: &Plot,
    events: &[(f64, f64)],
    times: &[f64],
    columns: &[Vec<f64>; 7],
    stop: f64,
    sample: f64,
) -> Result<Eg1Comparison, String> {
    let rt = p.get("time").ok_or("time")?;
    let control = p.get("eg1_control").ok_or("control")?;
    let reference = crossings(rt, control, 7.5);
    if reference.len() != events.len() {
        return Err(format!(
            "event count: model {events:?} against reference {reference:?}"
        ));
    }
    let mut offsets = Vec::new();
    for (m, r) in events.iter().zip(&reference) {
        if m.1 != r.1 {
            return Err(format!("event direction at {}: {m:?} / {r:?}", r.0));
        }
        offsets.push(m.0 - r.0);
    }
    if times.len() < 2 || columns.iter().any(|c| c.len() != times.len()) {
        return Err("short or mismatched model output".into());
    }
    if columns.iter().flatten().any(|v| !v.is_finite()) {
        return Err("non-finite model output".into());
    }
    let refs: Vec<&[f64]> = EG1_COMPARED
        .iter()
        .map(|n| p.get(n).ok_or(format!("missing {n}")))
        .collect::<Result<_, _>>()?;
    let mut absolute = [0.0f64; 7];
    for (i, col) in columns.iter().enumerate() {
        for (&t, &v) in times.iter().zip(col) {
            absolute[i] = absolute[i].max((v - at(rt, refs[i], t)).abs());
        }
    }
    let mut pairs = vec![(0.0, 0.0)];
    pairs.extend(events.iter().zip(&reference).map(|(m, r)| (m.0, r.0)));
    pairs.push((stop, stop));
    let mut aligned = [0.0f64; 7];
    let mut aligned_at = [0.0f64; 7];
    let mut points = 0;
    for w in pairs.windows(2) {
        let ((tm, tr), (tm1, tr1)) = (w[0], w[1]);
        let shift = tm - tr;
        for (k, &t) in times.iter().enumerate() {
            let r = t - shift;
            if t < tm + sample || t > tm1 - sample || r < tr + sample || r > tr1 - sample {
                continue;
            }
            points += 1;
            for (i, col) in columns.iter().enumerate() {
                let d = (col[k] - at(rt, refs[i], r)).abs();
                if d > aligned[i] {
                    aligned[i] = d;
                    aligned_at[i] = r;
                }
            }
        }
    }
    Ok(Eg1Comparison {
        reference,
        offsets,
        aligned,
        aligned_at,
        absolute,
        points,
    })
}

/// A model's run against the MG's reference: the last whole period of each, aligned at the
/// triangle's rising crossing of the reference's middle.
#[derive(Debug, Clone)]
pub struct MgComparison {
    /// The periods, s.
    pub period: [f64; 2],
    /// The triangle's top and bottom, model and reference, V.
    pub top: [f64; 2],
    pub bottom: [f64; 2],
    /// Over the aligned period: the largest difference of the triangle, the square and the
    /// pulse (one sample either side of each square edge left out), V.
    pub aligned: [f64; 3],
    /// Where each largest difference falls, s after the alignment crossing.
    pub aligned_at: [f64; 3],
    pub points: usize,
}

/// Compares a model's triangle, square and pulse (`columns`, at `times`) with the MG's
/// reference.
pub fn compare_mg(
    p: &Plot,
    times: &[f64],
    columns: &[Vec<f64>; 3],
    sample: f64,
) -> Result<MgComparison, String> {
    let rt = p.get("time").ok_or("time")?;
    let refs = [
        p.get("mg_triangle_drive").ok_or("triangle")?,
        p.get("mg_square_drive").ok_or("square")?,
        p.get("mg_pulse").ok_or("pulse")?,
    ];
    if times.len() < 4 || columns.iter().any(|c| c.len() != times.len()) {
        return Err("short or mismatched model output".into());
    }
    if columns.iter().flatten().any(|v| !v.is_finite()) {
        return Err("non-finite model output".into());
    }
    // The reference's last three rising crossings of its middle.
    let n = rt.len();
    let (lo, hi) = refs[0][n / 2..]
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| {
            (a.min(*v), b.max(*v))
        });
    let mid = 0.5 * (lo + hi);
    let rising = |t: &[f64], y: &[f64]| -> Vec<f64> {
        crossings(t, y, mid)
            .into_iter()
            .filter(|c| c.1 > 0.0)
            .map(|c| c.0)
            .collect()
    };
    let rc = rising(rt, refs[0]);
    let mc = rising(times, &columns[0]);
    if rc.len() < 3 || mc.len() < 3 {
        return Err(format!(
            "too few periods: reference {}, model {}",
            rc.len(),
            mc.len()
        ));
    }
    let (r0, r1) = (rc[rc.len() - 2], rc[rc.len() - 1]);
    let (m0, m1) = (mc[mc.len() - 2], mc[mc.len() - 1]);
    let extremes = |t: &[f64], y: &[f64], a: f64, b: f64| {
        let i = t.partition_point(|x| *x < a);
        let j = t.partition_point(|x| *x <= b);
        y[i..j]
            .iter()
            .fold((f64::NEG_INFINITY, f64::INFINITY), |(h, l), v| {
                (h.max(*v), l.min(*v))
            })
    };
    let (mt, mb) = extremes(times, &columns[0], m0, m1);
    let (rtop, rbot) = extremes(rt, refs[0], r0, r1);
    // Square edges in the model's period, to leave out.
    let edges: Vec<f64> = crossings(times, &columns[1], 0.0)
        .into_iter()
        .map(|c| c.0)
        .collect();
    let shift = m0 - r0;
    let mut aligned = [0.0f64; 3];
    let mut aligned_at = [0.0; 3];
    let mut points = 0;
    for (k, &t) in times.iter().enumerate() {
        if t < m0 || t > m0 + (r1 - r0) {
            continue;
        }
        if edges.iter().any(|e| (t - e).abs() <= sample) {
            continue;
        }
        points += 1;
        for i in 0..3 {
            let d = (columns[i][k] - at(rt, refs[i], t - shift)).abs();
            if d > aligned[i] {
                aligned[i] = d;
                aligned_at[i] = t - m0;
            }
        }
    }
    Ok(MgComparison {
        period: [m1 - m0, r1 - r0],
        top: [mt, rtop],
        bottom: [mb, rbot],
        aligned,
        aligned_at,
        points,
    })
}
