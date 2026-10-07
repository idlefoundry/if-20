//! Service manual section 7, on the lab's current typed voice and solver.
//! The numbered C keys are ordinals; the absolute concert-C octave is explicit.
use crate::{measurements, models, netlist, pitch, power, voice};
use ms20_circuit::{Panel, Trims, circuit, panel::*, part::Section};
use plugin_kit_spice::{Ngspice, Plot};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{fmt::Write, io::Write as IoWrite, path::Path};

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
    0.05_f64.max(12.0 / previous_hz)
}

/// Reuses every voice part; selects two of the already exposed contacts.
/// D23's previous key 24 has a valid held-key operating point. Release it at
/// 10--20 us, then allow enough previous cycles before the requested press,
/// rather than asking every requested note's equilibrium to initialise storage.
pub fn deck(p: &Panel, trims: &Trims, key: usize) -> Result<String, String> {
    if key > 36 {
        return Err("calibration key must be in 0..=36".into());
    }
    let mut s = format!(
        "MS-20 factory adjustment, key {key}\n.temp 25\n{}\n",
        voice::OPTIONS
    );
    s.push_str(&models::library());
    for (rail, volts) in circuit::RAILS {
        writeln!(s, "v_rail_{rail} {rail} 0 {volts}").expect("string");
    }
    for section in voice::SECTIONS {
        let parts = if section == Section::Keyboard {
            let keys = if key == 24 { vec![24] } else { vec![24, key] };
            let mut parts = circuit::keyboard::parts_for_keys(
                p,
                trims,
                circuit::keyboard::Ladder::DrawingRegular18,
                &keys,
            );
            if key != 24 {
                for part in &mut parts {
                    if part.refdes == format!("KEY{key}") {
                        part.nodes[2] = "calibration_target".into();
                    }
                }
            }
            parts
        } else {
            circuit::section(section, p, trims)?
        };
        s.push_str(&netlist::elements(&parts)?);
    }
    let key_on = key_on_seconds(p);
    let (on, pressed) = if key_on == 0.05 {
        // Preserve existing 8' cache keys and their exact PWL serialization.
        ("50m".into(), "50.01m".into())
    } else {
        (format!("{key_on:.12e}"), format!("{:.12e}", key_on + 10e-6))
    };
    if key == 24 {
        writeln!(
            s,
            "v_calibration_key key_pressed 0 PWL(0 5 10u 5 20u 0 {on} 0 {pressed} 5)"
        )
        .expect("string");
    } else {
        writeln!(s, "v_calibration_previous key_pressed 0 PWL(0 5 10u 5 20u 0)\nv_calibration_key calibration_target 0 PWL(0 0 {on} 0 {pressed} 5)").expect("string");
    }
    s.push_str("v_absent_white white 0 0\n");
    writeln!(
        s,
        ".save {}",
        voice::SAVED
            .iter()
            .map(|n| format!("v({n})"))
            .collect::<Vec<_>>()
            .join(" ")
    )
    .expect("string");
    Ok(s)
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
    if !period.is_finite() || period <= 0.0 || !spread.is_finite() || spread > 0.001 {
        return Err(format!("main output is not steady: period spread {spread}"));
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
    let analysis = format!(
        "tran {:.12e} {duration:.12e} 0 {:.12e}\nrusage all",
        pitch::MAX_STEP,
        pitch::MAX_STEP
    );
    let mut plots = power::run_cached(ng, &deck(p, trims, key)?, &[&analysis], root)?;
    let plot = plots.remove(0);
    voice::validate(&plot, duration)?;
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
    if !nominal_hz.is_finite() || nominal_hz <= 0.0 {
        return Err("invalid nominal calibration frequency".into());
    }
    // At minimum DECAY the actual EG2 output still decays from about 5 V to
    // its loaded 0.7 V sustain. Its measured tail distorts low-C output phase
    // until about 300 ms. Allow that tail, then ten cycles, before measuring.
    let start = key_on_seconds(p) + 0.30001 + (10.0 / nominal_hz).max(0.05);
    let duration = start + 24.0 / nominal_hz;
    let plot = run(ng, p, trims, key, duration, root)?;
    frequency_from_note(&plot, start, duration)
}

pub fn keyboard_voltage(
    ng: &Ngspice,
    p: &Panel,
    trims: &Trims,
    key: usize,
    root: &Path,
) -> Result<f64, String> {
    // The drawn trigger/hold circuit takes about 15 ms to acquire a different
    // key. Measure 30--40 ms after the press, not that acquisition edge.
    let key_on = key_on_seconds(p);
    let plot = run(ng, p, trims, key, key_on + 0.04, root)?;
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
    ng: &Ngspice,
    root: &Path,
    p: &Panel,
    trims: &Trims,
    key: usize,
    target: f64,
) -> Result<Frequency, String> {
    let result = measure(ng, p, trims, key, target, &root.join("cache"))?;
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

fn voltage(ng: &Ngspice, root: &Path, trims: &Trims, key: usize) -> Result<f64, String> {
    let p = panel(Procedure::Keyboard);
    let volts = keyboard_voltage(ng, &p, trims, key, &root.join("cache"))?;
    event(
        root,
        json!({"panel":p,"trims":trims,"key":key,"keyboard_cv_volts":volts}),
    )?;
    eprintln!("key {key}, KBD CV OUT {volts:.12} V");
    Ok(volts)
}

fn pitch_pair(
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
                    let error = cents(measured(ng, root, &p, trims, key, target)?.hz, target)?;
                    if high {
                        return Ok(error);
                    }
                    // The low screw must also leave C-1 on the lowest scale
                    // within the manual's ten-cent limit. Solve the worse
                    // signed error in units of its own acceptance bound, so
                    // neither the two-cent nor ten-cent tolerance is changed.
                    let mut lowest = p;
                    let lowest_target = if procedure == Procedure::One {
                        lowest.range_one = 8;
                        LOW_C_HZ / 4.0
                    } else {
                        lowest.range_two = 8;
                        LOW_C_HZ / 2.0
                    };
                    let scale_error = cents(
                        measured(ng, root, &lowest, trims, 0, lowest_target)?.hz,
                        lowest_target,
                    )? / SCALE_CENTS;
                    let pitch_error = error / PITCH_CENTS;
                    Ok(if pitch_error.abs() >= scale_error.abs() {
                        pitch_error
                    } else {
                        scale_error
                    })
                },
                initial,
                if high { PITCH_CENTS } else { 1.0 },
            )?;
            adjustments.push(json!({"procedure":procedure,"high":high,"repeat":repeat,"target_hz":target,"residual_units":if high {"cents"} else {"signed error divided by its own 8-foot or lowest-scale tolerance"},"solution":s}));
            match (procedure, high) {
                (Procedure::One, true) => trims.one_pitch = s.fraction,
                (Procedure::One, false) => trims.one_null = s.fraction,
                (Procedure::Two, true) => trims.two_pitch = s.fraction,
                (Procedure::Two, false) => trims.two_null = s.fraction,
                _ => return Err("pitch pair requires a VCO".into()),
            }
        }
        let low = cents(measured(ng, root, &p, trims, 0, LOW_C_HZ)?.hz, LOW_C_HZ)?;
        let high = cents(
            measured(ng, root, &p, trims, 36, LOW_C_HZ * 8.0)?.hz,
            LOW_C_HZ * 8.0,
        )?;
        if low.abs() <= PITCH_CENTS && high.abs() <= PITCH_CENTS {
            return Ok(());
        }
    }
    Err("VCO high/low adjustments did not settle in eight repeats".into())
}

fn keyboard(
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
                    let low = voltage(ng, root, trims, low_key)?;
                    let high = voltage(ng, root, trims, high_key)?;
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
            voltage(ng, root, trims, 0)?,
            voltage(ng, root, trims, 12)?,
            voltage(ng, root, trims, 24)?,
            voltage(ng, root, trims, 36)?,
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
            Ok(measured(ng, root, &p, trims, 24, 500.0)?.hz - 500.0)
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
    ng: &Ngspice,
    root: &Path,
    trims: &Trims,
    endpoints_only: bool,
) -> Result<Value, String> {
    let mut readings = Vec::new();
    for procedure in [Procedure::One, Procedure::Two] {
        let p = panel(procedure);
        for key in if endpoints_only {
            vec![0, 36]
        } else {
            vec![0, 12, 24, 36]
        } {
            let target = LOW_C_HZ * 2.0_f64.powi((key / 12) as i32);
            let f = measured(ng, root, &p, trims, key, target)?;
            readings.push(json!({"procedure":procedure,"key":key,"target_hz":target,"cents":cents(f.hz,target)?,"frequency":f}));
        }
    }
    let v = [
        voltage(ng, root, trims, 0)?,
        voltage(ng, root, trims, 12)?,
        voltage(ng, root, trims, 24)?,
        voltage(ng, root, trims, 36)?,
    ];
    Ok(
        json!({"pitch":readings,"keyboard_cv_volts":v,"halving_relative_errors":v.windows(2).map(|p|2.0*p[0]/p[1]-1.0).collect::<Vec<_>>()}),
    )
}

/// Writes the measurements and partial result even if an adjustment fails.
/// A range miss on the first, unadjusted keyboard is provisional: run 7-3 in
/// the manual's order and repeat 7-2 once before declaring it unreachable.
pub fn execute(ng: &Ngspice, root: &Path, procedure: &str) -> Result<Trims, String> {
    std::fs::create_dir_all(root).map_err(|e| e.to_string())?;
    std::fs::write(root.join("measurements.jsonl"), "").map_err(|e| e.to_string())?;
    let mut trims = Trims::MIDPOINT;
    let mut adjustments = Vec::new();
    let mut report = json!({"machine":power::machine(),"ngspice":ng.version,"options":voice::OPTIONS,"maximum_step_seconds":pitch::MAX_STEP,"low_c_hz":LOW_C_HZ,"initial_trims":trims,"procedure":procedure});
    report["status"] = json!("running");
    save(root, "result.json", &report)?;
    let result = (|| {
        if procedure == "keyboard" {
            return keyboard(ng, root, &mut trims, &mut adjustments);
        }
        if procedure == "hp" {
            return filter(ng, root, &mut trims, Procedure::HighPass, &mut adjustments);
        }
        if procedure == "lp" {
            return filter(ng, root, &mut trims, Procedure::LowPass, &mut adjustments);
        }
        if procedure != "all" {
            return Err("calibration procedure must be all, keyboard, hp or lp".into());
        }
        report["before"] = targets(ng, root, &trims, true)?;
        save(root, "result.json", &report)?;
        for pass in 1..=8 {
            let before_pass = trims;
            report["passes"] = json!(pass);
            let mut provisional = Vec::new();
            for vco in [Procedure::One, Procedure::Two] {
                if let Err(e) = pitch_pair(ng, root, &mut trims, vco, &mut adjustments) {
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
            keyboard(ng, root, &mut trims, &mut adjustments)?;
            let after = targets(ng, root, &trims, false)?;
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
        for f in [Procedure::HighPass, Procedure::LowPass] {
            filter(ng, root, &mut trims, f, &mut adjustments)?;
        }
        let mut ranges = Vec::new();
        for vco in [Procedure::One, Procedure::Two] {
            for sections in [8, 4, 2, 1] {
                let mut p = panel(vco);
                let scale = if vco == Procedure::One {
                    p.range_one = sections;
                    2.0 / sections as f64
                } else {
                    p.range_two = sections;
                    4.0 / sections as f64
                };
                for key in [0, 12, 24, 36] {
                    let target = LOW_C_HZ * 2.0_f64.powi((key / 12) as i32) * scale;
                    let f = measured(ng, root, &p, &trims, key, target)?;
                    let error = cents(f.hz, target)?;
                    ranges.push(json!({"procedure":vco,"range_sections":sections,"key":key,"frequency":f,"target_hz":target,"cents":error}));
                    if error.abs() > SCALE_CENTS {
                        report["ranges"] = json!(ranges);
                        return Err(format!(
                            "{vco:?} range {sections}, key {key}: {error:.9} cents, exceeds 10 cents"
                        ));
                    }
                }
            }
        }
        report["ranges"] = json!(ranges);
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

/// Compare stored positions by what the procedures measure, rather than by an
/// arbitrary tolerance on track position. Also enforce each stored target.
pub fn verify_stored(
    ng: &Ngspice,
    root: &Path,
    derived: &Trims,
    stored: &Trims,
) -> Result<(), String> {
    for procedure in [Procedure::One, Procedure::Two] {
        let p = panel(procedure);
        for key in [0, 12, 24, 36] {
            let target = LOW_C_HZ * 2.0_f64.powi((key / 12) as i32);
            let d = measured(ng, root, &p, derived, key, target)?;
            let s = measured(ng, root, &p, stored, key, target)?;
            for error in [
                cents(d.hz, target)?,
                cents(s.hz, target)?,
                cents(s.hz, d.hz)?,
            ] {
                if error.abs() > PITCH_CENTS {
                    return Err(format!(
                        "{procedure:?} key {key}: stored/derived pitch comparison {error:.9} cents, limit {PITCH_CENTS}"
                    ));
                }
            }
        }
    }
    let mut d = Vec::new();
    let mut s = Vec::new();
    for key in [0, 12, 24, 36] {
        d.push(voltage(ng, root, derived, key)?);
        s.push(voltage(ng, root, stored, key)?);
    }
    for (i, (d, s)) in d.windows(2).zip(s.windows(2)).enumerate() {
        let d = 2.0 * d[0] / d[1];
        let s = 2.0 * s[0] / s[1];
        for error in [d - 1.0, s - 1.0, s - d] {
            if !error.is_finite() || error.abs() > HALVING_RELATIVE {
                return Err(format!(
                    "halving pair {i}: stored/derived relative comparison {error}, limit {HALVING_RELATIVE}"
                ));
            }
        }
    }
    for procedure in [Procedure::HighPass, Procedure::LowPass] {
        let p = panel(procedure);
        let d = measured(ng, root, &p, derived, 24, 500.0)?;
        let s = measured(ng, root, &p, stored, 24, 500.0)?;
        for error in [d.hz - 500.0, s.hz - 500.0, s.hz - d.hz] {
            if error.abs() > FILTER_HZ {
                return Err(format!(
                    "{procedure:?}: stored/derived comparison {error:.9} Hz, limit {FILTER_HZ}"
                ));
            }
        }
    }
    for procedure in [Procedure::One, Procedure::Two] {
        for sections in [8, 4, 2, 1] {
            let mut p = panel(procedure);
            let scale = if procedure == Procedure::One {
                p.range_one = sections;
                2.0 / sections as f64
            } else {
                p.range_two = sections;
                4.0 / sections as f64
            };
            for key in [0, 12, 24, 36] {
                let target = LOW_C_HZ * 2.0_f64.powi((key / 12) as i32) * scale;
                let s = measured(ng, root, &p, stored, key, target)?;
                let error = cents(s.hz, target)?;
                if error.abs() > SCALE_CENTS {
                    return Err(format!(
                        "stored {procedure:?}, range {sections}, key {key}: {error:.9} cents, limit 10"
                    ));
                }
            }
        }
    }
    Ok(())
}
