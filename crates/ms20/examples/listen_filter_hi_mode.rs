//! The listening comparison of the REV 1 filters' qualities (`docs/realtime/fidelity.md`): three
//! cases, each from ngspice 47's run of the lab's bench (the tests' decks, from their cache; the
//! self-oscillation run longer, to 2.4 s), the four-times model and HI. Each model runs at its
//! rate on a 48 kHz host, fed the drive itself, and is decimated to 48 kHz by the production
//! path's decimator (the kit's `over::Half`). Writes `CASE-ngspice.txt` (time, value),
//! `CASE-higher.txt` and `CASE-hi.txt` (48 kHz samples) into OUT_DIR. Then HI's change of rate
//! (D115): the high-pass alone swept through the threshold by EG2 at PEAK 7 and PEAK 10 (the
//! tests' `hi_switch` decks), HI's path as the plug-in runs it (the drive sampled at 48 kHz)
//! changing rate, and held at twice and at four times: `switch-peakN-hi.txt`, `-twice.txt`,
//! `-four.txt`. Opens no audio device.
//!
//!     cargo run -p ms20 --release --example listen_filter_hi_mode -- OUT_DIR
#[path = "../tests/common/mod.rs"]
mod common;

use common::*;
use ms20::hi::rev1::{Controls, Path, Quality, Rate, Read, Rev1};
use ms20_circuit::Panel;
use plugin_kit_circuit::over::Half;
use std::io::Write;

const HOST: f64 = 48_000.0;

fn create(path: std::path::PathBuf) -> Result<std::io::BufWriter<std::fs::File>, String> {
    Ok(std::io::BufWriter::new(
        std::fs::File::create(path).map_err(|e| e.to_string())?,
    ))
}

fn main() -> Result<(), String> {
    let out = std::path::PathBuf::from(std::env::args().nth(1).ok_or("usage: OUT_DIR")?);
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let ng = ngspice().ok_or("ngspice 47 is required")?;
    let k = knots();
    let panel = |hp: (f64, f64), lp: (f64, f64)| {
        let mut p = Panel::default();
        (p.high_pass.cutoff, p.high_pass.peak) = hp;
        (p.low_pass.cutoff, p.low_pass.peak) = lp;
        p.volume = 1.0;
        p
    };
    let mut sweep = panel((0.0, 0.0), (0.3, 0.7));
    sweep.low_pass.eg_depth = 1.0;
    let ramp = |t: f64| 8.0 * ((t - 0.05) / 0.3).clamp(0.0, 1.0);
    let kick = |t: f64| {
        if (0.001..0.00101).contains(&t) {
            0.01
        } else {
            0.0
        }
    };
    let drive = |t: f64| drive(&k, t);
    // (name, panel, stop, the analysis, the vector, its model output, the input, swept)
    type Input<'a> = &'a dyn Fn(f64) -> f64;
    type Case<'a> = (
        &'a str,
        Panel,
        f64,
        &'a str,
        &'a str,
        usize,
        Input<'a>,
        bool,
    );
    let cases: [Case; 3] = [
        (
            "lp7-peak7",
            panel((0.0, 0.0), (0.7, 0.7)),
            0.45,
            "tran 1u 0.45 0.25 1u",
            "v(signal_output)",
            2,
            &drive,
            false,
        ),
        (
            "eg2-sweep",
            sweep,
            0.36,
            "tran 1u 0.36 0.04 1u",
            "v(signal_output)",
            2,
            &drive,
            true,
        ),
        (
            "lp6-peak10",
            panel((0.0, 0.0), (0.6, 1.0)),
            2.4,
            "tran 1u 2.4 0.4 1u",
            "v(lp_out)",
            1,
            &kick,
            false,
        ),
    ];
    for (name, p, stop, tran, vector, output, input, swept) in cases {
        // The tests' decks byte for byte, so their cached runs are reused where the analysis is
        // the same.
        let deck = match name {
            "lp7-peak7" => deck(
                OLD,
                &p,
                &pwl(&k, 1.0),
                "",
                &["v(mixed)", "v(lp_out)", "v(signal_output)"],
            ),
            "eg2-sweep" => deck(
                OLD,
                &p,
                &pwl(&k, 1.0),
                "",
                &["v(lp_out)", "v(signal_output)"],
            )
            .replace(
                "v_fixture_filter_envelope eg2_vcf 0 0",
                "v_fixture_filter_envelope eg2_vcf 0 PWL(0 0 0.05 0 0.35 8)",
            ),
            _ => deck(
                OLD,
                &p,
                "PWL(0 0 1m 0 1.0001m 10m 1.01m 10m 1.0101m 0)",
                "",
                &[vector],
            ),
        };
        let plots = ms20_lab::power::run_cached(&ng, &deck, &[tran], &cache())?;
        let (t, v) = (plots[0].vec("time"), plots[0].vec(vector));
        let mut f = create(out.join(format!("{name}-ngspice.txt")))?;
        for (t, v) in t.iter().zip(v) {
            writeln!(f, "{t:.12e} {v:.12e}").map_err(|e| e.to_string())?;
        }
        f.flush().map_err(|e| e.to_string())?;
        for (label, q) in [("higher", Quality::Higher), ("hi", Quality::Hi)] {
            let factor = q.factor();
            let rate = HOST * factor as f64;
            // The decks' calibration, whatever the default.
            let mut m = Rev1::on(
                OLD,
                rate,
                None,
                &p,
                Controls::default(),
                true,
                input(0.0),
                options(),
            )?;
            let stages = factor.trailing_zeros() as usize;
            let rest = m.step(input(0.0))[output];
            let mut down: Vec<Half> = (0..stages)
                .map(|_| {
                    let mut h = Half::new();
                    h.fill(rest);
                    h
                })
                .collect();
            // Each stage's delay at its own output rate, in host samples.
            let delay: f64 = down
                .iter()
                .enumerate()
                .map(|(i, h)| h.delay() as f64 / (1 << (stages - 1 - i)) as f64)
                .sum();
            let mut f = create(out.join(format!("{name}-{label}.txt")))?;
            writeln!(
                f,
                "# 48 kHz from t = 1/48000 s; decimator delay {delay} samples; model at {rate} Hz"
            )
            .map_err(|e| e.to_string())?;
            let mut buf = [0.0; 4];
            for n in 1..=(stop * HOST) as usize {
                for (i, b) in buf[..factor].iter_mut().enumerate() {
                    let t = (factor * (n - 1) + i + 1) as f64 / rate;
                    if swept {
                        m.set_controls(Controls {
                            eg2_vcf: ramp(t),
                            ..Controls::default()
                        })?;
                    }
                    *b = m.step(input(t))[output];
                }
                let mut len = factor;
                for h in &mut down {
                    len /= 2;
                    for i in 0..len {
                        buf[i] = h.push(buf[2 * i], buf[2 * i + 1]);
                    }
                }
                writeln!(f, "{:.12e}", buf[0]).map_err(|e| e.to_string())?;
            }
            f.flush().map_err(|e| e.to_string())?;
            if m.total().capped > 0 {
                return Err(format!("{name} {label}: capped solves"));
            }
            eprintln!("{name} {label}: {:?}", m.total());
        }
    }
    // HI's change of rate through a sweep (the tests' decks and schedule).
    for peak in [0.7, 1.0] {
        let mut p = panel((0.95, peak), (1.0, 0.0));
        p.high_pass.eg_depth = 0.3;
        let name = format!("switch-peak{}", (peak * 10.0) as usize);
        let d = deck(OLD, &p, &pwl(&k, 1.0), "", &["v(signal_output)"]).replace(
            "v_fixture_filter_envelope eg2_vcf 0 0",
            "v_fixture_filter_envelope eg2_vcf 0 PWL(0 0 0.5 4 1 0)",
        );
        let plots = ms20_lab::power::run_cached(&ng, &d, &["tran 1u 1 0 1u"], &cache())?;
        let (t, v) = (plots[0].vec("time"), plots[0].vec("v(signal_output)"));
        let mut f = create(out.join(format!("{name}-ngspice.txt")))?;
        for (t, v) in t.iter().zip(v) {
            writeln!(f, "{t:.12e} {v:.12e}").map_err(|e| e.to_string())?;
        }
        f.flush().map_err(|e| e.to_string())?;
        let eg2 = |t: f64| Controls {
            eg2_vcf: 4.0 * (1.0 - (2.0 * t - 1.0).abs()).max(0.0),
            ..Controls::default()
        };
        for (label, force) in [("hi", None), ("twice", Some(false)), ("four", Some(true))] {
            let mut path = Path::on(
                OLD,
                Read::SignalOut,
                HOST,
                Rate::Hi,
                &p,
                eg2(0.0),
                options(),
            )?;
            path.force(force);
            let mut f = create(out.join(format!("{name}-{label}.txt")))?;
            writeln!(
                f,
                "# 48 kHz from t = 1/48000 s; decimator delay {} samples; HI's path",
                path.latency()
            )
            .map_err(|e| e.to_string())?;
            for n in 1..=HOST as usize {
                let t = n as f64 / HOST;
                if n % 16 == 0 {
                    path.set_controls(eg2(t))?;
                }
                writeln!(f, "{:.12e}", path.process(drive(t))).map_err(|e| e.to_string())?;
            }
            f.flush().map_err(|e| e.to_string())?;
            if path.model.total().capped > 0 {
                return Err(format!("{name} {label}: capped solves"));
            }
            eprintln!("{name} {label}: {} changes of rate", path.switches());
        }
    }
    Ok(())
}
