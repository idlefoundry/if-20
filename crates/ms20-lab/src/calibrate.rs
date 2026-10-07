//! Service manual section 7, on the lab's current typed voice and solver.
//! The numbered C keys are ordinals; the absolute concert-C octave is explicit.
use crate::{models, netlist, pitch, power, voice};
use ms20_circuit::{Panel, Trims, circuit, panel::*, part::Section};
use plugin_kit_spice::{Ngspice, Plot};
use serde::{Deserialize, Serialize};
use std::{fmt::Write, path::Path};

pub const PITCH_CENTS: f64 = 2.0;
pub const HALVING_RELATIVE: f64 = 0.001;
pub const FILTER_HZ: f64 = 1.0;
pub const MIN_CYCLES: usize = 20;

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

/// Reuses every voice part; only selects one of the already exposed contacts.
/// Held-key operating point, release at 10--20 us, press at 50 ms (D23).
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
            circuit::keyboard::parts_for_keys(
                p,
                trims,
                circuit::keyboard::Ladder::DrawingRegular18,
                &[key],
            )
        } else {
            circuit::section(section, p, trims)?
        };
        s.push_str(&netlist::elements(&parts)?);
    }
    s.push_str("v_calibration_key key_pressed 0 PWL(0 5 10u 5 20u 0 50m 0 50.01m 5)\nv_absent_white white 0 0\n");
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
    let c = plugin_kit_spice::crossings(t, y, (lo + hi) / 2.0, true);
    if c.len() <= MIN_CYCLES {
        return Err(format!(
            "main output has {} complete cycles, need {MIN_CYCLES}",
            c.len().saturating_sub(1)
        ));
    }
    let cycles = c.len() - 1;
    let period = (c[cycles] - c[0]) / cycles as f64;
    let spread = c
        .windows(2)
        .map(|w| ((w[1] - w[0]) / period - 1.0).abs())
        .fold(0.0, f64::max);
    if !period.is_finite() || period <= 0.0 || !spread.is_finite() || spread > 0.001 {
        return Err(format!("main output is not steady: period spread {spread}"));
    }
    Ok(Frequency {
        hz: 1.0 / period,
        cycles,
        period_spread: spread,
        swing_volts: swing,
        window_seconds: [c[0], c[cycles]],
    })
}

pub fn cents(measured: f64, target: f64) -> Result<f64, String> {
    if !measured.is_finite() || !target.is_finite() || measured <= 0.0 || target <= 0.0 {
        return Err("invalid pitch comparison".into());
    }
    Ok(1200.0 * (measured / target).log2())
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
    // Release/repress and allow ten cycles after the press before measuring 24.
    let start = 0.05001 + (10.0 / nominal_hz).max(0.05);
    let duration = start + 24.0 / nominal_hz;
    let plot = run(ng, p, trims, key, duration, root)?;
    frequency(&plot, start, duration)
}

pub fn keyboard_voltage(
    ng: &Ngspice,
    p: &Panel,
    trims: &Trims,
    key: usize,
    root: &Path,
) -> Result<f64, String> {
    let plot = run(ng, p, trims, key, 0.07, root)?;
    let t = plot.get("time").ok_or("missing keyboard time")?;
    let y = plot.get("keyboard_cv").ok_or("missing KBD CV OUT")?;
    let a = t.partition_point(|v| *v < 0.06);
    let y = &y[a..];
    let mean = y.iter().sum::<f64>() / y.len() as f64;
    if !mean.is_finite()
        || mean <= 0.0
        || y.iter().any(|v| (v / mean - 1.0).abs() > HALVING_RELATIVE)
    {
        return Err("keyboard voltage is not positive and settled".into());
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
