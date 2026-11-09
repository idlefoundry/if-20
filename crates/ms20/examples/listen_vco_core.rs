//! The VCO 1 core's listening comparison: the real-time core (`hi::vco_core`) beside ngspice's
//! reset subtotal at C-1 and C-4 at 8' and C-4 at 4', as 16-bit 48 kHz WAVs in `OUT_DIR`.
//!
//!     listen_vco_core OUT_DIR
//!
//! ngspice runs the deck `tests/vco_core.rs` runs (its cache reused); its last whole period is
//! made periodic by exact Fourier synthesis of its piecewise-linear cycle, harmonics below 20 kHz,
//! two seconds. The model is its own 48 kHz output for two seconds after 50 ms. Both are the ramp
//! node itself (not the saw output, whose buffer and AC coupling are not modelled yet), DC
//! removed, one gain a pair for a -3 dBFS peak, 10 ms end fades.

use ms20::hi::{
    vco_core::{Core, CoreMap, I_MAX, I_MIN},
    vco_prep,
};
use ms20_circuit::{circuit::Build, part::Section};
use std::{fmt::Write as _, io::Write as _, path::PathBuf};

const RATE: f64 = 48_000.0;
const SECONDS: f64 = 2.0;

fn current_for(map: &CoreMap, hz: f64) -> f64 {
    let (mut lo, mut hi) = (libm::log(I_MIN), libm::log(I_MAX));
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        if 1.0 / map.period(libm::exp(mid)) > hz {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    libm::exp(0.5 * (lo + hi))
}

/// As `tests/vco_core.rs` writes it, so that its cached runs are reused.
fn deck(current: f64) -> Result<String, String> {
    let typed = ms20::hi::vco_reset::parts(Section::Vco1, Build::REFERENCE_2026_11_06)?;
    let mut deck = String::from(
        "MS-20 VCO 1 core subtotal, ideal current; omarchy\n.temp 25\n.options method=gear maxord=2 reltol=1e-6 abstol=1e-15 vntol=1e-9\n",
    );
    deck.push_str(&ms20_lab::models::library());
    for (rail, volts) in ms20_circuit::circuit::RAILS {
        writeln!(deck, "v_{rail} {rail} 0 {volts}").map_err(|e| e.to_string())?;
    }
    deck.push_str(&ms20_lab::netlist::elements(&typed)?);
    writeln!(
        deck,
        "i_sink vco1_ramp 0 {current:.12e}\ni_kick 0 vco1_ramp PWL(0 0 1u 0 1.01u 1u 1.02u 1u 1.03u 0)\n.save v(vco1_ramp)"
    )
    .map_err(|e| e.to_string())?;
    Ok(deck)
}

/// Complex Fourier coefficient `n` of the piecewise-linear waveform over [a, a + period].
fn coefficient(t: &[f64], y: &[f64], a: f64, period: f64, n: usize) -> (f64, f64) {
    let w = 2.0 * std::f64::consts::PI * n as f64 / period;
    let at = |x: f64| {
        let k = t.partition_point(|v| *v < x).clamp(1, t.len() - 1);
        y[k - 1] + (y[k] - y[k - 1]) * (x - t[k - 1]) / (t[k] - t[k - 1])
    };
    let mut pts = vec![(a, at(a))];
    let mut k = t.partition_point(|x| *x < a);
    while k < t.len() && t[k] < a + period {
        pts.push((t[k], y[k]));
        k += 1;
    }
    pts.push((a + period, at(a + period)));
    let (mut re, mut im) = (0.0, 0.0);
    for s in pts.windows(2) {
        let ((t0, y0), (t1, y1)) = (s[0], s[1]);
        if t1 <= t0 {
            continue;
        }
        let b = (y1 - y0) / (t1 - t0);
        let f = |t: f64, yv: f64| {
            let (c, s) = (libm::cos(w * t), -libm::sin(w * t));
            (-yv * s / w + b * c / (w * w), yv * c / w + b * s / (w * w))
        };
        let (r1, i1) = f(t1, y1);
        let (r0, i0) = f(t0, y0);
        re += r1 - r0;
        im += i1 - i0;
    }
    (2.0 / period * re, 2.0 / period * im)
}

fn wav(path: &PathBuf, x: &[f64]) -> Result<(), String> {
    let mut f = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let data = (x.len() * 2) as u32;
    let mut h = Vec::with_capacity(44 + x.len() * 2);
    h.extend_from_slice(b"RIFF");
    h.extend_from_slice(&(36 + data).to_le_bytes());
    h.extend_from_slice(b"WAVEfmt ");
    h.extend_from_slice(&16u32.to_le_bytes());
    h.extend_from_slice(&1u16.to_le_bytes());
    h.extend_from_slice(&1u16.to_le_bytes());
    h.extend_from_slice(&48_000u32.to_le_bytes());
    h.extend_from_slice(&96_000u32.to_le_bytes());
    h.extend_from_slice(&2u16.to_le_bytes());
    h.extend_from_slice(&16u16.to_le_bytes());
    h.extend_from_slice(b"data");
    h.extend_from_slice(&data.to_le_bytes());
    for v in x {
        let q = (v * 32767.0).round();
        if !q.is_finite() || q.abs() > 32767.0 {
            return Err("clipped or non-finite listening sample".into());
        }
        h.extend_from_slice(&(q as i16).to_le_bytes());
    }
    f.write_all(&h).map_err(|e| e.to_string())
}

fn main() -> Result<(), String> {
    let out = PathBuf::from(std::env::args().nth(1).ok_or("OUT_DIR")?);
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let ng = plugin_kit_spice::Ngspice::find().map_err(|e| e.to_string())?;
    let map = CoreMap::shared(Section::Vco1, Build::REFERENCE_2026_11_06)?;
    let cache = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/rt-vco-hi-2/core");
    let low_c = 130.812_782_650_299_3;
    let mut record = String::from("[");
    for (name, hz) in [
        ("c1-8ft", low_c),
        ("c4-8ft", low_c * 8.0),
        ("c4-4ft", low_c * 16.0),
    ] {
        let current = current_for(&map, hz);
        let period = 1.0 / hz;
        // The test's run: 3 + 8 + 1 periods and 0.1 ms, a step of a 2000th of the period.
        let rounded = |v: f64| format!("{v:.6e}").parse::<f64>().unwrap_or(f64::NAN);
        let stop = rounded(period * 12.0 + 1e-4);
        let step = rounded(period / 2000.0);
        let plot = ms20_lab::power::run_cached(
            &ng,
            &deck(current)?,
            &[&format!("tran {step:.6e} {stop:.6e} 0 {step:.6e}")],
            &cache,
        )?
        .remove(0);
        ms20_lab::audio::validate_with_step(&plot, stop, step)?;
        let t = plot.get("time").ok_or("time")?;
        let y = plot.get("vco1_ramp").ok_or("ramp")?;
        let c = plugin_kit_spice::crossings(t, y, vco_prep::MID, false);
        if c.len() < 4 {
            return Err("too few ngspice periods".into());
        }
        let p = c[c.len() - 1] - c[c.len() - 2];
        let a = c[c.len() - 2];
        let n = (20_000.0 * p) as usize;
        let coefficients: Vec<(f64, f64)> = (1..=n).map(|k| coefficient(t, y, a, p, k)).collect();
        let frames = (SECONDS * RATE) as usize;
        let ngspice: Vec<f64> = (0..frames)
            .map(|j| {
                let tt = j as f64 / RATE;
                coefficients
                    .iter()
                    .enumerate()
                    .fold(0.0, |s, (k, (re, im))| {
                        let ph = 2.0 * std::f64::consts::PI * (k + 1) as f64 * tt / p;
                        s + re * libm::cos(ph) - im * libm::sin(ph)
                    })
            })
            .collect();
        let mut core = Core::new(map.clone(), RATE)?;
        let mut model = Vec::with_capacity(frames);
        for k in 0..frames + (0.05 * RATE) as usize {
            let v = core.tick(current);
            if k >= (0.05 * RATE) as usize {
                model.push(v);
            }
        }
        let mean = model.iter().sum::<f64>() / model.len() as f64;
        model.iter_mut().for_each(|v| *v -= mean);
        let peak = model
            .iter()
            .chain(&ngspice)
            .fold(0.0f64, |m, v| m.max(v.abs()));
        let gain = libm::pow(10.0, -3.0 / 20.0) / peak;
        let fade = (0.01 * RATE) as usize;
        for (label, x) in [("model", &model), ("ngspice", &ngspice)] {
            let mut x: Vec<f64> = x.iter().map(|v| v * gain).collect();
            let len = x.len();
            for k in 0..fade {
                let g = k as f64 / fade as f64;
                x[k] *= g;
                x[len - 1 - k] *= g;
            }
            wav(&out.join(format!("{name}-{label}.wav")), &x)?;
        }
        let cents = 1200.0 * libm::log2(p / map.period(current));
        write!(
            record,
            "{}{{\"case\":\"{name}\",\"target_hz\":{hz:.6},\"current_a\":{current:.9e},\"ngspice_period_s\":{p:.12e},\"model_period_s\":{:.12e},\"model_minus_ngspice_cents\":{cents:.5},\"ngspice_harmonics\":{n},\"gain\":{gain:.9}}}",
            if record.len() > 1 { "," } else { "" },
            map.period(current),
        )
        .map_err(|e| e.to_string())?;
        eprintln!("{name}: {hz:.3} Hz, model against ngspice {cents:+.5} cents");
    }
    record.push(']');
    std::fs::write(out.join("cases.json"), record + "\n").map_err(|e| e.to_string())
}
