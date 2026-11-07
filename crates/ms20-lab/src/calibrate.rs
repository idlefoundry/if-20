//! Service manual section 7, on the lab's current typed voice and solver.
//! The numbered C keys are ordinals; the absolute concert-C octave is explicit.
use crate::{block_chain, measurements, pitch, power, voice};
use ms20_circuit::{Panel, Trims, panel::*};
use plugin_kit_spice::{Ngspice, Plot};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{io::Write as IoWrite, path::Path};

mod candidate_limits;
mod pitch_chain;
use candidate_limits::CandidateWatch;
use pitch_chain::{chain_note, run_source};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Source {
    Voice,
    PitchChain,
}

pub const PITCH_CENTS: f64 = 2.0;
pub const SCALE_CENTS: f64 = 10.0;
pub const HALVING_RELATIVE: f64 = 0.001;
pub const FILTER_HZ: f64 = 1.0;
pub const MIN_CYCLES: usize = 20;
/// Manual C-1..C-4 are keyboard ordinals. The archive's explicit concert-C
/// convention is C3..C6 at 8', with A = 440 Hz; no octave is read from the tuner.
pub const LOW_C_HZ: f64 = 130.812_782_650_299_3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Procedure {
    One,
    Two,
    Keyboard,
    HighPass,
    LowPass,
}

/// Figure 1, with the selected oscillator audible; Figure 2's peak overrides
/// its drawing's two simultaneous 10s as section 7-4 explicitly instructs.
pub fn panel(procedure: Procedure) -> Panel {
    let mut p = Panel {
        waveform_one: WaveformOne::Pulse,
        waveform_two: WaveformTwo::Square,
        range_one: 2,
        range_two: 4,
        mixer_one: if procedure == Procedure::Two {
            0.0
        } else {
            1.0
        },
        mixer_two: if procedure == Procedure::Two {
            1.0
        } else {
            0.0
        },
        mg_rate: 0.0,
        mg_shape: 0.0,
        volume: 1.0,
        wheel: 0.0,
        esp_gain: 0.0,
        esp_low_cut: 0.0,
        esp_high_cut: 0.0,
        esp_cv_adjust: 0.0,
        esp_threshold: 0.0,
        ..Panel::default()
    };
    p.eg2.sustain = 1.0;
    p.high_pass.cutoff = 0.0;
    p.low_pass.cutoff = 1.0;
    if matches!(procedure, Procedure::HighPass | Procedure::LowPass) {
        p.mixer_one = 0.0;
        p.mixer_two = 0.0;
        p.high_pass.cutoff = 0.5;
        p.low_pass.cutoff = 0.5;
        p.high_pass.peak = if procedure == Procedure::HighPass {
            1.0
        } else {
            0.0
        };
        p.low_pass.peak = if procedure == Procedure::LowPass {
            1.0
        } else {
            0.0
        };
    }
    p
}

fn key_on_seconds(p: &Panel) -> f64 {
    // Previous key 24 is C-3. At 32' its VCO1 period is about 7.6 ms,
    // so the original 50 ms lead-in cannot contain ten complete cycles.
    // Allow twelve nominal cycles of the slower VCO; readiness still checks
    // the actual native periods and both released envelopes before the press.
    let previous_hz = LOW_C_HZ * 4.0 * (2.0 / p.range_one as f64).min(4.0 / p.range_two as f64);
    voice::PREVIOUS_NOTE_RELEASED + 0.05_f64.max(12.0 / previous_hz)
}

fn setup(p: &Panel, trims: &Trims, key: usize) -> voice::Setup {
    voice::Setup {
        panel: *p,
        trims: *trims,
        key,
        key_on_seconds: key_on_seconds(p),
        key_duration_seconds: 10.0,
        vco_kick_seconds: [None, None],
        build: ms20_circuit::circuit::Build::DRAWING,
    }
}

/// The lab's shared note builder supplies the contacts, D28 start and sections.
pub fn deck(p: &Panel, trims: &Trims, key: usize) -> Result<String, String> {
    voice::deck_for_duration(&setup(p, trims, key), pitch::DURATION)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Frequency {
    pub hz: f64,
    pub cycles: usize,
    pub period_spread: f64,
    pub swing_volts: f64,
    pub window_seconds: [f64; 2],
    pub crossing_method: String,
}

fn schmitt_crossings(time: &[f64], y: &[f64], low: f64, high: f64) -> Vec<f64> {
    let mut armed = false;
    let mut crossings = Vec::new();
    for i in 1..time.len() {
        if y[i - 1] <= low {
            armed = true;
        }
        if armed && y[i - 1] < high && y[i] >= high {
            crossings.push(
                time[i - 1] + (time[i] - time[i - 1]) * (high - y[i - 1]) / (y[i] - y[i - 1]),
            );
            armed = false;
        }
    }
    crossings
}

fn period_statistics(c: &[f64]) -> (f64, f64) {
    let period = (c[c.len() - 1] - c[0]) / (c.len() - 1) as f64;
    let spread = c
        .windows(2)
        .map(|w| ((w[1] - w[0]) / period - 1.0).abs())
        .fold(0.0, f64::max);
    (period, spread)
}

/// Period over at least twenty complete cycles of the native output trace.
/// A 0.1 percent spread verifies steady pitch; it is not a tuning tolerance.
pub fn frequency(plot: &Plot, start: f64, end: f64) -> Result<Frequency, String> {
    let reading = frequency_statistics(plot, start, end)?;
    if reading.period_spread > 0.001 {
        return Err(format!(
            "main output is not steady: period spread {}",
            reading.period_spread
        ));
    }
    Ok(reading)
}

/// Diagnostic mean and spread for a scale finding. All data and twenty-cycle
/// guards still apply; an unsteady mean is reported, not accepted as tuned.
pub fn frequency_statistics(plot: &Plot, start: f64, end: f64) -> Result<Frequency, String> {
    power::validate_plots(std::slice::from_ref(plot), 1)?;
    if !start.is_finite() || !end.is_finite() || start < 0.0 || end <= start {
        return Err("invalid calibration measurement interval".into());
    }
    let t = plot.get("time").ok_or("missing calibration time")?;
    let y = plot.get("signal_output").ok_or("missing main output")?;
    if t.len() < 4
        || t[0] > start
        || *t.last().ok_or("short trace")? < end
        || t.windows(2).any(|w| w[1] <= w[0])
        || !plot.complex.is_empty()
    {
        return Err("short or unordered calibration trace".into());
    }
    let a = t.partition_point(|v| *v < start);
    let b = t.partition_point(|v| *v <= end);
    let t = &t[a..b];
    let y = &y[a..b];
    let lo = y.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = y.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let swing = hi - lo;
    if !swing.is_finite() || swing < 1e-6 {
        return Err(format!("silent calibration output; swing {swing} V"));
    }
    let mut c = plugin_kit_spice::crossings(t, y, (lo + hi) / 2.0, true);
    let dominant = schmitt_crossings(t, y, lo + swing * 0.25, lo + swing * 0.75);
    let mut crossing_method = "midpoint";
    if c.len() > dominant.len() + 1 || (c.len() > MIN_CYCLES && period_statistics(&c).1 > 0.001) {
        // The low-C main output has a small secondary lobe that crosses its
        // midpoint, but never reaches the upper quarter of its full excursion.
        // A Schmitt crossing identifies the dominant lobe once per period.
        // The same twenty-cycle and 0.1 percent gates apply to these crossings.
        c = dominant;
        crossing_method = "Schmitt 25/75 percent";
    }
    if c.len() <= MIN_CYCLES {
        return Err(format!(
            "main output has {} complete cycles, need {MIN_CYCLES}",
            c.len().saturating_sub(1)
        ));
    }
    let cycles = c.len() - 1;
    let (period, spread) = period_statistics(&c);
    if !period.is_finite() || period <= 0.0 || !spread.is_finite() {
        return Err(format!(
            "invalid output period or spread: {period}, {spread}"
        ));
    }
    Ok(Frequency {
        hz: 1.0 / period,
        cycles,
        period_spread: spread,
        swing_volts: swing,
        window_seconds: [c[0], c[cycles]],
        crossing_method: crossing_method.into(),
    })
}

pub fn cents(measured: f64, target: f64) -> Result<f64, String> {
    if !measured.is_finite() || !target.is_finite() || measured <= 0.0 || target <= 0.0 {
        return Err("invalid pitch comparison".into());
    }
    Ok(1200.0 * (measured / target).log2())
}

/// The lab validates complete coverage to 1 ps, since its deck writes times
/// to twelve decimal places in scientific notation. Use the validated trace's
/// actual final timestamp, not an unrounded Rust expression, for crossings.
pub fn frequency_from_note(
    plot: &Plot,
    start: f64,
    requested_duration: f64,
) -> Result<Frequency, String> {
    voice::validate(plot, requested_duration)?;
    let end = *plot
        .get("time")
        .and_then(|t| t.last())
        .ok_or("missing final note timestamp")?;
    frequency(plot, start, end)
}

pub fn run(
    ng: &Ngspice,
    p: &Panel,
    trims: &Trims,
    key: usize,
    duration: f64,
    root: &Path,
) -> Result<Plot, String> {
    if !ng.path.is_file() || ng.version != plugin_kit_spice::REFERENCE {
        return Err(
            "calibration requires an existing ngspice 47 executable, including cache reads".into(),
        );
    }
    if !duration.is_finite() || duration < 0.06 {
        return Err("invalid calibration duration".into());
    }
    let plot = voice::run_cached(ng, &setup(p, trims, key), duration, root)?;
    measurements::readiness(&plot, key_on_seconds(p))?;
    Ok(plot)
}

pub fn measure(
    ng: &Ngspice,
    p: &Panel,
    trims: &Trims,
    key: usize,
    nominal_hz: f64,
    root: &Path,
) -> Result<Frequency, String> {
    measure_note(
        Source::Voice,
        ng,
        p,
        trims,
        key,
        nominal_hz,
        root,
        Steadiness::Required,
    )
}

#[derive(Clone, Copy)]
enum Steadiness {
    Required,
    Reported,
}

#[allow(clippy::too_many_arguments)]
fn measure_note(
    source: Source,
    ng: &Ngspice,
    p: &Panel,
    trims: &Trims,
    key: usize,
    nominal_hz: f64,
    root: &Path,
    steadiness: Steadiness,
) -> Result<Frequency, String> {
    if !nominal_hz.is_finite() || nominal_hz <= 0.0 {
        return Err("invalid nominal calibration frequency".into());
    }
    // D28 exercises the filters' startup from the acquired previous key.
    // Before D35 the output also followed EG2 down to 0.7 V; R169 now gives
    // full sustain. The revised cards' measured output previously grew
    // through 600 ms. Allow 750 ms, then ten cycles; the unchanged period
    // guard still decides whether the selected output window is steady.
    // The two-group path has no slowly settling filter/output stage. Use
    // the block chain's 60 ms post-press interval, then ten nominal cycles.
    let settle = if source == Source::PitchChain {
        0.06
    } else {
        0.75001
    };
    let start = key_on_seconds(p) + settle + (10.0 / nominal_hz).max(0.05);
    let duration = start + 24.0 / nominal_hz;
    let plot = run_source(source, ng, p, trims, key, duration, root)?;
    if source == Source::PitchChain {
        let end = *plot
            .get("time")
            .and_then(|t| t.last())
            .ok_or("missing final chain timestamp")?;
        return match steadiness {
            Steadiness::Required => frequency(&plot, start, end),
            Steadiness::Reported => frequency_statistics(&plot, start, end),
        };
    }
    match steadiness {
        Steadiness::Required => frequency_from_note(&plot, start, duration),
        Steadiness::Reported => {
            voice::validate(&plot, duration)?;
            let end = *plot
                .get("time")
                .and_then(|t| t.last())
                .ok_or("missing final note timestamp")?;
            frequency_statistics(&plot, start, end)
        }
    }
}

pub fn keyboard_voltage(
    ng: &Ngspice,
    p: &Panel,
    trims: &Trims,
    key: usize,
    root: &Path,
) -> Result<f64, String> {
    keyboard_voltage_source(Source::Voice, ng, p, trims, key, root)
}

fn keyboard_voltage_source(
    source: Source,
    ng: &Ngspice,
    p: &Panel,
    trims: &Trims,
    key: usize,
    root: &Path,
) -> Result<f64, String> {
    // The drawn trigger/hold circuit takes about 15 ms to acquire a different
    // key. Measure 30--40 ms after the press, not that acquisition edge.
    let key_on = key_on_seconds(p);
    let plot = if source == Source::PitchChain {
        let [control, _] = chain_note(ng, &setup(p, trims, key), key_on + 0.04, root)?;
        control.plot
    } else {
        run(ng, p, trims, key, key_on + 0.04, root)?
    };
    let t = plot.get("time").ok_or("missing keyboard time")?;
    let y = plot.get("keyboard_cv").ok_or("missing KBD CV OUT")?;
    let a = t.partition_point(|v| *v < key_on + 0.03);
    let y = &y[a..];
    let mean = y.iter().sum::<f64>() / y.len() as f64;
    if !mean.is_finite()
        || mean <= 0.0
        || y.iter().any(|v| (v / mean - 1.0).abs() > HALVING_RELATIVE)
    {
        return Err(format!(
            "keyboard voltage is not positive and settled; mean {mean:.12} V"
        ));
    }
    Ok(mean)
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Solution {
    pub fraction: f64,
    pub residual: f64,
    pub evaluations: usize,
}

/// Secant within an electrical track. An escaped secant is bracketed by the
/// actual endpoints; an unreachable target is a finding, never an extrapolation.
pub fn solve(
    mut evaluate: impl FnMut(f64) -> Result<f64, String>,
    initial: f64,
    tolerance: f64,
) -> Result<Solution, String> {
    if !initial.is_finite()
        || !(0.0..=1.0).contains(&initial)
        || !tolerance.is_finite()
        || tolerance <= 0.0
    {
        return Err("invalid trim solver input".into());
    }
    let mut evaluations = 0;
    let mut eval = |x: f64| -> Result<f64, String> {
        evaluations += 1;
        let r = evaluate(x)?;
        if !r.is_finite() {
            return Err("nonfinite trim residual".into());
        }
        eprintln!("trim fraction {x:.12}: residual {r:.9}");
        Ok(r)
    };
    let mut x0 = initial;
    let mut r0 = eval(x0)?;
    if r0.abs() <= tolerance {
        return Ok(Solution {
            fraction: x0,
            residual: r0,
            evaluations,
        });
    }
    let mut x1 = if initial <= 0.8 {
        initial + 0.1
    } else {
        initial - 0.1
    };
    let mut r1 = eval(x1)?;
    for _ in 0..16 {
        if r1.abs() <= tolerance {
            return Ok(Solution {
                fraction: x1,
                residual: r1,
                evaluations,
            });
        }
        let x2 = x1 - r1 * (x1 - x0) / (r1 - r0);
        if !x2.is_finite() || !(0.0..=1.0).contains(&x2) {
            let mut lo = 0.0;
            let mut hi = 1.0;
            let mut rl = eval(lo)?;
            let rh = eval(hi)?;
            if rl.abs() <= tolerance {
                return Ok(Solution {
                    fraction: lo,
                    residual: rl,
                    evaluations,
                });
            }
            if rh.abs() <= tolerance {
                return Ok(Solution {
                    fraction: hi,
                    residual: rh,
                    evaluations,
                });
            }
            if rl.signum() == rh.signum() {
                return Err(format!(
                    "target outside trim range: residual at 0 = {rl:.9}, at 1 = {rh:.9}; tolerance {tolerance}"
                ));
            }
            for _ in 0..24 {
                let mid = (lo + hi) / 2.0;
                let rm = eval(mid)?;
                if rm.abs() <= tolerance {
                    return Ok(Solution {
                        fraction: mid,
                        residual: rm,
                        evaluations,
                    });
                }
                if rm.signum() == rl.signum() {
                    lo = mid;
                    rl = rm;
                } else {
                    hi = mid;
                }
            }
            return Err("trim bisection exhausted its evaluations".into());
        }
        x0 = x1;
        r0 = r1;
        x1 = x2;
        r1 = eval(x1)?;
    }
    Err("trim secant exhausted its evaluations".into())
}

fn save(root: &Path, name: &str, value: &Value) -> Result<(), String> {
    std::fs::create_dir_all(root).map_err(|e| e.to_string())?;
    std::fs::write(
        root.join(name),
        serde_json::to_string_pretty(value).map_err(|e| e.to_string())? + "\n",
    )
    .map_err(|e| e.to_string())
}

fn event(root: &Path, value: Value) -> Result<(), String> {
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(root.join("measurements.jsonl"))
        .map_err(|e| e.to_string())?;
    writeln!(
        f,
        "{}",
        serde_json::to_string(&value).map_err(|e| e.to_string())?
    )
    .map_err(|e| e.to_string())
}

fn measured(
    source: Source,
    ng: &Ngspice,
    root: &Path,
    p: &Panel,
    trims: &Trims,
    key: usize,
    target: f64,
) -> Result<Frequency, String> {
    let result = measure_note(
        source,
        ng,
        p,
        trims,
        key,
        target,
        &root.join("cache"),
        Steadiness::Required,
    )?;
    event(
        root,
        json!({"panel":p,"trims":trims,"key":key,"nominal_hz":target,"frequency":result}),
    )?;
    eprintln!(
        "key {key}, main output {:.9} Hz over {} cycles",
        result.hz, result.cycles
    );
    Ok(result)
}

/// Independent notes use three workers and the kit's machine-wide slots.
/// Start the expensive high-frequency notes first; a worker takes another
/// complete note as soon as it finishes, without a fixed batch barrier.
fn measured_jobs(
    source: Source,
    ng: &Ngspice,
    root: &Path,
    inputs: &[(Panel, Trims, usize, f64)],
    steadiness: Steadiness,
) -> Result<Vec<Frequency>, String> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let mut order = (0..inputs.len()).collect::<Vec<_>>();
    order.sort_by(|&a, &b| inputs[b].3.total_cmp(&inputs[a].3));
    let next = AtomicUsize::new(0);
    let mut readings =
        std::thread::scope(|scope| {
            let jobs =
                (0..if source == Source::PitchChain {
                    1.min(inputs.len())
                } else {
                    3.min(inputs.len())
                })
                    .map(|_| {
                        let order = &order;
                        let next = &next;
                        scope.spawn(move || {
                    let mut result = Vec::new();
                    while let Some(&i) = order.get(next.fetch_add(1, Ordering::Relaxed)) {
                        let (p, trims, key, target) = &inputs[i];
                        let reading = measure_note(source,
                            ng, p, trims, *key, *target, &root.join("cache"), steadiness,
                        );
                        if let Ok(f) = &reading {
                            eprintln!(
                                "key {key}, ranges {}/{}, main output {:.9} Hz over {} cycles",
                                p.range_one, p.range_two, f.hz, f.cycles
                            );
                        } else if let Err(error) = &reading {
                            eprintln!(
                                "key {key}, ranges {}/{} failed: {error}",
                                p.range_one, p.range_two
                            );
                        }
                        let failed = reading.is_err();
                        result.push((i, reading));
                        if failed { break; }
                    }
                    result
                })
                    })
                    .collect::<Vec<_>>();
            jobs.into_iter()
                .map(|job| {
                    job.join()
                        .map_err(|_| "calibration measurement thread panicked".to_owned())
                })
                .collect::<Result<Vec<_>, String>>()
        })?
        .into_iter()
        .flatten()
        .collect::<Vec<_>>();
    readings.sort_by_key(|(i, _)| *i);
    let mut results = Vec::new();
    for (i, result) in readings {
        let result = result?;
        let (p, trims, key, target) = &inputs[i];
        event(
            root,
            json!({"panel":p,"trims":trims,"key":key,"nominal_hz":target,"frequency":result}),
        )?;
        results.push(result);
    }
    Ok(results)
}
fn measured_batch(
    source: Source,
    ng: &Ngspice,
    root: &Path,
    trims: &Trims,
    inputs: &[(Panel, usize, f64)],
) -> Result<Vec<Frequency>, String> {
    measured_jobs(
        source,
        ng,
        root,
        &inputs
            .iter()
            .map(|&(p, key, target)| (p, *trims, key, target))
            .collect::<Vec<_>>(),
        Steadiness::Required,
    )
}

fn voltage(
    source: Source,
    ng: &Ngspice,
    root: &Path,
    trims: &Trims,
    key: usize,
) -> Result<f64, String> {
    let p = panel(Procedure::Keyboard);
    let volts = keyboard_voltage_source(source, ng, &p, trims, key, &root.join("cache"))?;
    event(
        root,
        json!({"panel":p,"trims":trims,"key":key,"keyboard_cv_volts":volts}),
    )?;
    eprintln!("key {key}, KBD CV OUT {volts:.12} V");
    Ok(volts)
}

/// Minimise the largest absolute, tolerance-normalised residual of a two-screw
/// linearisation, including both screws' complete electrical travel.
/// The optimum of this three-variable linear program is a vertex: enumerate
/// triples of active residual/travel planes, rather than choosing one note.
pub fn joint_step(
    position: [f64; 2],
    errors: &[f64],
    slopes: &[[f64; 2]],
) -> Result<([f64; 2], f64), String> {
    if errors.len() < 2
        || errors.len() != slopes.len()
        || position
            .iter()
            .any(|x| !x.is_finite() || !(0.0..=1.0).contains(x))
        || errors
            .iter()
            .chain(slopes.iter().flatten())
            .any(|x| !x.is_finite())
    {
        return Err("invalid joint trim linearisation".into());
    }
    let mut planes = Vec::new();
    for (&e, &[a, b]) in errors.iter().zip(slopes) {
        planes.push([a, b, -1.0, -e]);
        planes.push([-a, -b, -1.0, e]);
    }
    planes.extend([
        [1.0, 0.0, 0.0, 1.0 - position[0]],
        [-1.0, 0.0, 0.0, position[0]],
        [0.0, 1.0, 0.0, 1.0 - position[1]],
        [0.0, -1.0, 0.0, position[1]],
        [0.0, 0.0, -1.0, 0.0],
    ]);
    let mut best: Option<[f64; 3]> = None;
    for i in 0..planes.len() {
        for j in i + 1..planes.len() {
            for k in j + 1..planes.len() {
                let mut m = [planes[i], planes[j], planes[k]];
                let mut valid = true;
                for c in 0..3 {
                    let pivot = (c..3)
                        .max_by(|&u, &v| m[u][c].abs().total_cmp(&m[v][c].abs()))
                        .expect("pivot");
                    m.swap(c, pivot);
                    if m[c][c].abs() < 1e-12 {
                        valid = false;
                        break;
                    }
                    let scale = m[c][c];
                    for v in &mut m[c][c..] {
                        *v /= scale;
                    }
                    for r in 0..3 {
                        if r == c {
                            continue;
                        }
                        let scale = m[r][c];
                        let pivot = m[c];
                        for (v, p) in m[r][c..].iter_mut().zip(&pivot[c..]) {
                            *v -= scale * p;
                        }
                    }
                }
                if !valid {
                    continue;
                }
                let x = [m[0][3], m[1][3], m[2][3]];
                // Roundoff allowance belongs only to algebraic feasibility;
                // every accepted note is checked against the unchanged manual bound.
                if x.iter().all(|v| v.is_finite())
                    && planes
                        .iter()
                        .all(|p| p[0] * x[0] + p[1] * x[1] + p[2] * x[2] <= p[3] + 1e-9)
                    && best.is_none_or(|b| x[2] < b[2])
                {
                    best = Some(x);
                }
            }
        }
    }
    let x = best.ok_or("joint trim linear program has no bounded solution")?;
    Ok((
        [
            (position[0] + x[0]).clamp(0.0, 1.0),
            (position[1] + x[1]).clamp(0.0, 1.0),
        ],
        x[2].max(0.0),
    ))
}

fn pitch_position(t: &Trims, procedure: Procedure) -> [f64; 2] {
    [
        if procedure == Procedure::One {
            t.one_null
        } else {
            t.two_null
        },
        t.keyboard_null,
    ]
}
fn set_pitch_position(t: &mut Trims, procedure: Procedure, x: [f64; 2]) {
    if procedure == Procedure::One {
        t.one_null = x[0];
    } else {
        t.two_null = x[0];
    }
    t.keyboard_null = x[1];
}
fn halving_errors(
    source: Source,
    ng: &Ngspice,
    root: &Path,
    trims: &Trims,
) -> Result<Vec<f64>, String> {
    let v = [
        voltage(source, ng, root, trims, 0)?,
        voltage(source, ng, root, trims, 12)?,
        voltage(source, ng, root, trims, 24)?,
        voltage(source, ng, root, trims, 36)?,
    ];
    Ok(v.windows(2)
        .map(|p| (2.0 * p[0] / p[1] - 1.0) / HALVING_RELATIVE)
        .collect())
}

fn scale_panel(procedure: Procedure, sections: usize) -> (Panel, f64) {
    let mut p = panel(procedure);
    let scale = if procedure == Procedure::One {
        p.range_one = sections;
        2.0 / sections as f64
    } else {
        p.range_two = sections;
        4.0 / sections as f64
    };
    (p, scale)
}
fn constraint_errors(
    source: Source,
    ng: &Ngspice,
    root: &Path,
    trims: &Trims,
    procedure: Procedure,
    constraints: &[(usize, usize)],
) -> Result<Vec<f64>, String> {
    let inputs = constraints
        .iter()
        .map(|&(sections, key)| {
            let (p, scale) = scale_panel(procedure, sections);
            (p, key, LOW_C_HZ * 2.0_f64.powi((key / 12) as i32) * scale)
        })
        .collect::<Vec<_>>();
    measured_batch(source, ng, root, trims, &inputs)?
        .iter()
        .zip(&inputs)
        .zip(constraints)
        .map(|((f, (_, _, target)), &(sections, _))| {
            let (_, scale) = scale_panel(procedure, sections);
            Ok(cents(f.hz, *target)?
                / if scale == 1.0 {
                    PITCH_CENTS
                } else {
                    SCALE_CENTS
                })
        })
        .collect()
}

fn joint_pitch(
    source: Source,
    ng: &Ngspice,
    root: &Path,
    trims: &mut Trims,
    procedure: Procedure,
    adjustments: &mut Vec<Value>,
    watch: &mut Option<CandidateWatch>,
) -> Result<(), String> {
    let eight = if procedure == Procedure::One { 2 } else { 4 };
    let constraints = vec![(eight, 0), (eight, 12), (eight, 24), (eight, 36)];
    for repeat in 1..=8 {
        let candidate = watch
            .as_mut()
            .map(|w| w.begin(root, procedure, trims))
            .transpose()?
            .flatten();
        let position = pitch_position(trims, procedure);
        let mut errors = constraint_errors(source, ng, root, trims, procedure, &constraints)?;
        errors.extend(halving_errors(source, ng, root, trims)?);
        if let (Some(w), Some(candidate)) = (watch.as_mut(), candidate) {
            w.measured(root, candidate, &errors)?;
        }
        if errors.iter().all(|e| e.abs() <= 1.0) {
            return Ok(());
        }
        if let (Some(w), Some(candidate)) = (watch.as_mut(), candidate) {
            w.require_remaining(root, candidate)?;
        }
        let mut slopes = vec![[0.0; 2]; errors.len()];
        let probes = [0, 1].map(|screw| {
            let mut probe = *trims;
            let mut x = position;
            x[screw] += if x[screw] <= 0.95 { 0.05 } else { -0.05 };
            set_pitch_position(&mut probe, procedure, x);
            (probe, x[screw] - position[screw])
        });
        let inputs = probes
            .iter()
            .flat_map(|(probe, _)| {
                constraints.iter().map(move |&(sections, key)| {
                    let (p, scale) = scale_panel(procedure, sections);
                    (
                        p,
                        *probe,
                        key,
                        LOW_C_HZ * 2.0_f64.powi((key / 12) as i32) * scale,
                    )
                })
            })
            .collect::<Vec<_>>();
        let response = measured_jobs(source, ng, root, &inputs, Steadiness::Required)?;
        for screw in 0..2 {
            for (i, (&(sections, _), &e)) in constraints.iter().zip(&errors).enumerate() {
                let (_, scale) = scale_panel(procedure, sections);
                let j = screw * constraints.len() + i;
                let r = cents(response[j].hz, inputs[j].3)?
                    / if scale == 1.0 {
                        PITCH_CENTS
                    } else {
                        SCALE_CENTS
                    };
                slopes[i][screw] = (r - e) / probes[screw].1;
            }
            for (i, r) in halving_errors(source, ng, root, &probes[screw].0)?
                .into_iter()
                .enumerate()
            {
                let j = constraints.len() + i;
                slopes[j][screw] = (r - errors[j]) / probes[screw].1;
            }
        }
        let (next, predicted) = joint_step(position, &errors, &slopes)?;
        adjustments.push(json!({"procedure":procedure,"variables":[if procedure==Procedure::One {"one_null"} else {"two_null"},"keyboard_null"],"joint_repeat":repeat,"constraints":constraints,"halving_constraints":[[0,12],[12,24],[24,36]],"position":position,"normalised_errors":errors,"normalised_slopes":slopes,"next_position":next,"predicted_worst_normalised_error":predicted}));
        save(root, "joint-progress.json", &json!(adjustments))?;
        eprintln!(
            "7-2 {procedure:?} joint repeat {repeat}: {position:?} -> {next:?}, predicted worst error {predicted:.9}"
        );
        set_pitch_position(trims, procedure, next);
    }
    Err("joint pitch and halving did not meet the adjustment targets in eight iterations; inspect joint-progress.json".into())
}

/// Solve a previously measured candidate jointly, retaining every constraint
/// and finite-difference evaluation before the complete midpoint re-derivation.
pub fn joint_candidate(
    ng: &Ngspice,
    root: &Path,
    mut trims: Trims,
    procedure: Procedure,
) -> Result<Trims, String> {
    if !matches!(procedure, Procedure::One | Procedure::Two) {
        return Err("joint pitch requires one or two".into());
    }
    std::fs::create_dir_all(root).map_err(|e| e.to_string())?;
    let source = Source::Voice;
    let initial = trims;
    let mut adjustments = Vec::new();
    let result = joint_pitch(
        source,
        ng,
        root,
        &mut trims,
        procedure,
        &mut adjustments,
        &mut None,
    );
    save(
        root,
        &format!("joint-result-{procedure:?}.json"),
        &json!({"machine":power::machine(),"initial_trims":initial,"candidate_trims":trims,"adjustments":adjustments,"status":if result.is_ok(){"passed"}else{"failed"},"failure":result.as_ref().err()}),
    )?;
    result?;
    Ok(trims)
}

fn pitch_pair(
    source: Source,
    ng: &Ngspice,
    root: &Path,
    trims: &mut Trims,
    procedure: Procedure,
    adjustments: &mut Vec<Value>,
) -> Result<(), String> {
    let p = panel(procedure);
    for repeat in 1..=8 {
        for (high, key, target) in [(true, 36, 8.0 * LOW_C_HZ), (false, 0, LOW_C_HZ)] {
            let initial = match (procedure, high) {
                (Procedure::One, true) => trims.one_pitch,
                (Procedure::One, false) => trims.one_null,
                (Procedure::Two, true) => trims.two_pitch,
                (Procedure::Two, false) => trims.two_null,
                _ => return Err("pitch pair requires a VCO".into()),
            };
            eprintln!(
                "7-2 {procedure:?}, {} screw, repeat {repeat}, target {target:.9} Hz",
                if high { "high" } else { "low" }
            );
            let s = solve(
                |fraction| {
                    match (procedure, high) {
                        (Procedure::One, true) => trims.one_pitch = fraction,
                        (Procedure::One, false) => trims.one_null = fraction,
                        (Procedure::Two, true) => trims.two_pitch = fraction,
                        (Procedure::Two, false) => trims.two_null = fraction,
                        _ => return Err("pitch pair requires a VCO".into()),
                    }
                    let error = cents(
                        measured(source, ng, root, &p, trims, key, target)?.hz,
                        target,
                    )?;
                    if high {
                        return Ok(error);
                    }
                    Ok(error)
                },
                initial,
                PITCH_CENTS,
            )?;
            adjustments.push(json!({"procedure":procedure,"high":high,"repeat":repeat,"target_hz":target,"residual_units":"cents","solution":s}));
            match (procedure, high) {
                (Procedure::One, true) => trims.one_pitch = s.fraction,
                (Procedure::One, false) => trims.one_null = s.fraction,
                (Procedure::Two, true) => trims.two_pitch = s.fraction,
                (Procedure::Two, false) => trims.two_null = s.fraction,
                _ => return Err("pitch pair requires a VCO".into()),
            }
        }
        let low = cents(
            measured(source, ng, root, &p, trims, 0, LOW_C_HZ)?.hz,
            LOW_C_HZ,
        )?;
        let high = cents(
            measured(source, ng, root, &p, trims, 36, LOW_C_HZ * 8.0)?.hz,
            LOW_C_HZ * 8.0,
        )?;
        if low.abs() <= PITCH_CENTS && high.abs() <= PITCH_CENTS {
            return Ok(());
        }
    }
    Err("VCO high/low adjustments did not settle in eight repeats".into())
}

fn keyboard(
    source: Source,
    ng: &Ngspice,
    root: &Path,
    trims: &mut Trims,
    adjustments: &mut Vec<Value>,
) -> Result<(), String> {
    for repeat in 1..=8 {
        for (high, low_key, high_key) in [(true, 24, 36), (false, 0, 12)] {
            eprintln!(
                "7-3 {} screw, repeat {repeat}",
                if high { "high" } else { "low" }
            );
            let initial = if high {
                trims.keyboard_ratio
            } else {
                trims.keyboard_null
            };
            let s = solve(
                |fraction| {
                    if high {
                        trims.keyboard_ratio = fraction;
                    } else {
                        trims.keyboard_null = fraction;
                    }
                    let low = voltage(source, ng, root, trims, low_key)?;
                    let high = voltage(source, ng, root, trims, high_key)?;
                    Ok(2.0 * low / high - 1.0)
                },
                initial,
                HALVING_RELATIVE,
            )?;
            if high {
                trims.keyboard_ratio = s.fraction;
            } else {
                trims.keyboard_null = s.fraction;
            }
            adjustments
                .push(json!({"procedure":"Keyboard","high":high,"repeat":repeat,"solution":s}));
        }
        let v = [
            voltage(source, ng, root, trims, 0)?,
            voltage(source, ng, root, trims, 12)?,
            voltage(source, ng, root, trims, 24)?,
            voltage(source, ng, root, trims, 36)?,
        ];
        if v.windows(2)
            .all(|p| (2.0 * p[0] / p[1] - 1.0).abs() <= HALVING_RELATIVE)
        {
            return Ok(());
        }
    }
    Err("keyboard halving did not settle in eight repeats".into())
}

fn filter(
    source: Source,
    ng: &Ngspice,
    root: &Path,
    trims: &mut Trims,
    procedure: Procedure,
    adjustments: &mut Vec<Value>,
) -> Result<(), String> {
    let p = panel(procedure);
    let high = procedure == Procedure::HighPass;
    let initial = if high {
        trims.high_pass_cutoff
    } else {
        trims.low_pass_cutoff
    };
    let s = solve(
        |fraction| {
            if high {
                trims.high_pass_cutoff = fraction;
            } else {
                trims.low_pass_cutoff = fraction;
            }
            Ok(measured(source, ng, root, &p, trims, 24, 500.0)?.hz - 500.0)
        },
        initial,
        FILTER_HZ,
    )?;
    if high {
        trims.high_pass_cutoff = s.fraction;
    } else {
        trims.low_pass_cutoff = s.fraction;
    }
    adjustments.push(json!({"procedure":procedure,"target_hz":500.0,"solution":s}));
    Ok(())
}

fn targets(
    source: Source,
    ng: &Ngspice,
    root: &Path,
    trims: &Trims,
    endpoints_only: bool,
) -> Result<Value, String> {
    let keys = if endpoints_only {
        vec![0, 36]
    } else {
        vec![0, 12, 24, 36]
    };
    let mut readings = Vec::new();
    for procedure in [Procedure::One, Procedure::Two] {
        let inputs = keys
            .iter()
            .map(|&key| {
                (
                    panel(procedure),
                    key,
                    LOW_C_HZ * 2.0_f64.powi((key / 12) as i32),
                )
            })
            .collect::<Vec<_>>();
        for (f, (_, key, target)) in measured_batch(source, ng, root, trims, &inputs)?
            .into_iter()
            .zip(inputs)
        {
            readings.push(json!({"procedure":procedure,"key":key,"target_hz":target,"cents":cents(f.hz,target)?,"frequency":f}));
        }
    }
    let v = [
        voltage(source, ng, root, trims, 0)?,
        voltage(source, ng, root, trims, 12)?,
        voltage(source, ng, root, trims, 24)?,
        voltage(source, ng, root, trims, 36)?,
    ];
    Ok(
        json!({"pitch":readings,"keyboard_cv_volts":v,"halving_relative_errors":v.windows(2).map(|p|2.0*p[0]/p[1]-1.0).collect::<Vec<_>>()}),
    )
}

/// Repeat the previous candidate's eight-foot and filter readings on current cards.
pub fn confirm(ng: &Ngspice, trims: &Trims, root: &Path) -> Result<Value, String> {
    confirm_on(Source::Voice, ng, trims, root)
}

fn confirm_on(source: Source, ng: &Ngspice, trims: &Trims, root: &Path) -> Result<Value, String> {
    std::fs::create_dir_all(root).map_err(|e| e.to_string())?;
    let mut report = json!({"machine":power::machine(), "trims":trims, "options":voice::OPTIONS});
    report["eight_foot"] = targets(source, ng, root, trims, false)?;
    if source == Source::PitchChain {
        report["options"] = json!({"control":block_chain::RUNGS[0].options,"oscillators":block_chain::RUNGS[1].options,"control_replay_hz":block_chain::CONTROL_REPLAY_HZ});
        report["pitch_node"] = json!("mixed; the selected VCO at the mixer output");
        report["filters"] = json!("7-4 not run; awaiting the filter group");
        save(root, "confirmation.json", &report)?;
        return Ok(report);
    }
    for (name, procedure) in [
        ("high_pass", Procedure::HighPass),
        ("low_pass", Procedure::LowPass),
    ] {
        report[name] = json!(measured(
            source,
            ng,
            root,
            &panel(procedure),
            trims,
            24,
            500.0
        )?);
        save(root, "confirmation.json", &report)?;
    }
    Ok(report)
}

/// Re-derive the adjustments from the unadjusted instrument. D37 makes the
/// other-scale readings findings, independent of adjustment acceptance.
pub fn execute(ng: &Ngspice, root: &Path, procedure: &str) -> Result<Trims, String> {
    execute_from(ng, root, procedure, Trims::MIDPOINT)
}

/// Repeat the manual's ordered adjustments from explicitly supplied positions,
/// including the filters in the confirming pass that must leave nothing moved.
pub fn execute_from(
    ng: &Ngspice,
    root: &Path,
    procedure: &str,
    initial: Trims,
) -> Result<Trims, String> {
    std::fs::create_dir_all(root).map_err(|e| e.to_string())?;
    let source = if procedure == "pitch-chain" {
        Source::PitchChain
    } else {
        Source::Voice
    };
    let mut watch = if source == Source::PitchChain {
        CandidateWatch::load(root)?
    } else {
        None
    };
    std::fs::write(root.join("measurements.jsonl"), "").map_err(|e| e.to_string())?;
    let mut trims = initial;
    let mut adjustments = Vec::new();
    let mut report = json!({"machine":power::machine(),"ngspice":ng.version,"options":voice::OPTIONS,"maximum_step_seconds":pitch::MAX_STEP,"low_c_hz":LOW_C_HZ,"initial_trims":trims,"procedure":procedure});
    if source == Source::PitchChain {
        report["options"] = json!({"control":block_chain::RUNGS[0].options,"oscillators":block_chain::RUNGS[1].options,"control_replay_hz":block_chain::CONTROL_REPLAY_HZ});
        report["filters"] = json!("7-4 not run; awaiting the filter group");
        report["pitch_node"] = json!("mixed; the selected VCO at the mixer output");
    }
    report["status"] = json!("running");
    save(root, "result.json", &report)?;
    let result = (|| {
        if procedure == "keyboard" {
            return keyboard(source, ng, root, &mut trims, &mut adjustments);
        }
        if procedure == "hp" {
            return filter(
                source,
                ng,
                root,
                &mut trims,
                Procedure::HighPass,
                &mut adjustments,
            );
        }
        if procedure == "lp" {
            return filter(
                source,
                ng,
                root,
                &mut trims,
                Procedure::LowPass,
                &mut adjustments,
            );
        }
        if !matches!(procedure, "all" | "pitch-chain") {
            return Err(
                "calibration procedure must be all, pitch-chain, keyboard, hp or lp".into(),
            );
        }
        report["before"] = targets(source, ng, root, &trims, true)?;
        save(root, "result.json", &report)?;
        for pass in 1..=8 {
            let before_pass = trims;
            report["passes"] = json!(pass);
            let mut provisional = Vec::new();
            for vco in [Procedure::One, Procedure::Two] {
                if let Err(e) = pitch_pair(source, ng, root, &mut trims, vco, &mut adjustments) {
                    if pass == 1 && e.contains("target outside trim range") {
                        provisional.push(json!({"procedure":vco,"failure":e}));
                    } else {
                        return Err(format!("7-2 {vco:?}, pass {pass}: {e}"));
                    }
                }
            }
            if !provisional.is_empty() {
                report["initial_range_misses"] = json!(provisional);
            }
            keyboard(source, ng, root, &mut trims, &mut adjustments)?;
            for vco in [Procedure::One, Procedure::Two] {
                joint_pitch(
                    source,
                    ng,
                    root,
                    &mut trims,
                    vco,
                    &mut adjustments,
                    &mut watch,
                )?;
            }
            if source == Source::Voice {
                for f in [Procedure::HighPass, Procedure::LowPass] {
                    filter(source, ng, root, &mut trims, f, &mut adjustments)?;
                }
            }
            let after = targets(source, ng, root, &trims, false)?;
            let in_tune = after["pitch"]
                .as_array()
                .ok_or("missing pitch checks")?
                .iter()
                .all(|v| {
                    v["cents"]
                        .as_f64()
                        .is_some_and(|x| x.is_finite() && x.abs() <= PITCH_CENTS)
                });
            report["after"] = after;
            save(root, "result.json", &report)?;
            if in_tune && trims == before_pass {
                break;
            }
            if pass == 8 {
                return Err(
                    "ordered pitch/keyboard sequence did not settle in eight passes".into(),
                );
            }
        }
        report["ranges"] = range_findings_on(source, ng, root, &trims)?;
        Ok(())
    })();
    report["candidate_trims"] = json!(trims);
    report["adjustments"] = json!(adjustments);
    report["status"] = json!(if result.is_ok() { "passed" } else { "failed" });
    if let Err(e) = &result {
        report["failure"] = json!(e);
    }
    save(root, "result.json", &report)?;
    result?;
    Ok(trims)
}

/// D37: all available scale/key readings are retained beside the manual's
/// ten-cent check. A numerical miss is reported; an invalid measurement fails.
pub fn range_findings(ng: &Ngspice, root: &Path, trims: &Trims) -> Result<Value, String> {
    range_findings_on(Source::Voice, ng, root, trims)
}

fn range_findings_on(
    source: Source,
    ng: &Ngspice,
    root: &Path,
    trims: &Trims,
) -> Result<Value, String> {
    let mut inputs = Vec::new();
    let mut labels = Vec::new();
    for procedure in [Procedure::One, Procedure::Two] {
        for sections in [8, 4, 2, 1] {
            let (p, scale) = scale_panel(procedure, sections);
            for key in [0, 12, 24, 36] {
                let target = LOW_C_HZ * 2.0_f64.powi((key / 12) as i32) * scale;
                inputs.push((p, key, target));
                labels.push((procedure, sections, key));
            }
        }
    }
    let jobs = inputs
        .iter()
        .map(|&(p, key, target)| (p, *trims, key, target))
        .collect::<Vec<_>>();
    measured_jobs(source, ng, root, &jobs, Steadiness::Reported)?.into_iter().zip(inputs).zip(labels)
        .map(|((frequency, (_, _, target)), (procedure, sections, key))| {
            let error = cents(frequency.hz, target)?;
            let feet = if procedure == Procedure::One { sections * 4 } else { sections * 2 };
            let steady = frequency.period_spread <= 0.001;
            Ok(json!({"procedure":procedure,"range_sections":sections,"feet":feet,"key":key,"target_hz":target,"frequency":frequency,"cents":error,"manual_tolerance_cents":SCALE_CENTS,"period_steady":steady,"mean_within_manual_check":error.abs()<=SCALE_CENTS,"within_manual_check":steady.then_some(error.abs()<=SCALE_CENTS)}))
        }).collect::<Result<Vec<_>, String>>().map(|rows| json!(rows))
}

/// Exactly the adjustment targets, as distinguished from D37's scale checks.
/// The fixed counts require every C, successive half and filter to be present.
pub fn validate_adjustment_targets(
    pitch_cents: &[f64],
    halving_errors: &[f64],
    filter_hz: &[f64],
) -> Result<(), String> {
    if pitch_cents.len() != 8 || halving_errors.len() != 3 || filter_hz.len() != 2 {
        return Err("incomplete adjustment measurements".into());
    }
    validate_pitch_targets(pitch_cents, halving_errors)?;
    for (i, &reading) in filter_hz.iter().enumerate() {
        if !reading.is_finite() || (reading - 500.0).abs() > FILTER_HZ {
            return Err(format!(
                "filter reading {i}: {reading}, target 500, limit {FILTER_HZ}"
            ));
        }
    }
    Ok(())
}

/// Re-derived and stored positions each meet the adjustment's physical targets.
/// A tolerance interval admits multiple positions; their errors need not agree.
/// Other-scale checks are measured and saved, never asserted as adjustments.
pub fn verify_stored(
    ng: &Ngspice,
    root: &Path,
    derived: &Trims,
    stored: &Trims,
) -> Result<(), String> {
    verify_stored_on(Source::Voice, ng, root, derived, stored)
}

/// D48 re-derives only 7-2 and 7-3; the filters remain explicitly unrun.
pub fn verify_pitch_stored(
    ng: &Ngspice,
    root: &Path,
    derived: &Trims,
    stored: &Trims,
) -> Result<(), String> {
    verify_stored_on(Source::PitchChain, ng, root, derived, stored)
}

fn verify_stored_on(
    source: Source,
    ng: &Ngspice,
    root: &Path,
    derived: &Trims,
    stored: &Trims,
) -> Result<(), String> {
    let mut report =
        json!({"machine":power::machine(), "derived_trims":derived, "stored_trims":stored});
    for (name, trims) in [("derived", derived), ("stored", stored)] {
        let measurements = confirm_on(source, ng, trims, root)?;
        let errors = measurements["eight_foot"]["pitch"]
            .as_array()
            .ok_or("missing pitch readings")?
            .iter()
            .map(|v| {
                v["cents"]
                    .as_f64()
                    .ok_or_else(|| "invalid pitch reading".to_owned())
            })
            .collect::<Result<Vec<_>, String>>()?;
        let halves = measurements["eight_foot"]["halving_relative_errors"]
            .as_array()
            .ok_or("missing halves")?
            .iter()
            .map(|v| {
                v.as_f64()
                    .ok_or_else(|| "invalid halving reading".to_owned())
            })
            .collect::<Result<Vec<_>, String>>()?;
        if source == Source::PitchChain {
            validate_pitch_targets(&errors, &halves)?;
            report[name] = measurements;
            save(root, "verification.json", &report)?;
            continue;
        }
        let filters = ["high_pass", "low_pass"]
            .into_iter()
            .map(|f| {
                measurements[f]["hz"]
                    .as_f64()
                    .ok_or_else(|| "invalid filter reading".to_owned())
            })
            .collect::<Result<Vec<_>, String>>()?;
        validate_adjustment_targets(&errors, &halves, &filters)?;
        report[name] = measurements;
        save(root, "verification.json", &report)?;
    }
    report["stored_scale_findings"] = range_findings_on(source, ng, root, stored)?;
    save(root, "verification.json", &report)
}

/// Every 8-foot C and successive keyboard half is required for D48.
pub fn validate_pitch_targets(pitch_cents: &[f64], halving_errors: &[f64]) -> Result<(), String> {
    if pitch_cents.len() != 8 || halving_errors.len() != 3 {
        return Err("incomplete pitch and keyboard measurements".into());
    }
    for (name, readings, bound) in [
        ("8-foot pitch", pitch_cents, PITCH_CENTS),
        ("keyboard halving", halving_errors, HALVING_RELATIVE),
    ] {
        for (i, &reading) in readings.iter().enumerate() {
            if !reading.is_finite() || reading.abs() > bound {
                return Err(format!(
                    "{name} reading {i}: {reading}, target 0, limit {bound}"
                ));
            }
        }
    }
    Ok(())
}
