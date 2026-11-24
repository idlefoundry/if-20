//! The REV 1 filters' rate against their predicted pole pair (D115): for a CUTOFF sweep at
//! PEAK 10, each filter's least damped pair (`rev1::pairs`) beside the path's Newton iterations
//! and block times at twice and four times the host's rate. This opens no audio device; run it
//! under the exclusive timing lock (`scripts/realtime/study_filter_switch.sh`).
//!
//!     filters_hi_switch threshold PERIOD FROM TO STEP SERIES...
//!     filters_hi_switch pairs HP_CUTOFF HP_PEAK EG_DEPTH EG2...
//!     filters_hi_switch sweep PERIOD HP_CUTOFF HP_PEAK EG_DEPTH EG2_TOP SECONDS OUT.csv EVENTS.csv
//!
//! `sweep`: the high-pass alone (the low-pass open, VOLUME 10, drive 1), EG2 rising from 0 to
//! EG2_TOP over half of SECONDS and falling back, set every 16 host samples; HI's path beside the
//! fixed paths at twice and four times, each output at the time it stands for (its latency
//! removed), one row a host sample. At each change of rate a copy of HI's path that does not
//! change runs on for 5 ms beside it: EVENTS.csv holds their largest difference.
//!
//! SERIES: `both` (both filters at the CUTOFF, PEAK 10, drive 2), `lp` (the low-pass alone,
//! drive 1), `hp` (the high-pass alone, the low-pass open, drive 1); `both7`, `lp7` and `hp7` at
//! PEAK 7. Each case settles 50 ms untimed, as the cost bench does, then runs 1 s in 256-frame blocks
//! back to back; one CSV row a case and rate.
use ms20::hi::rev1::{self, Controls, Options, Path, Rate, Read};
use ms20_circuit::Panel;
use std::{hint::black_box, time::Instant};

const RATE: f64 = 48_000.0;
const BLOCK: usize = 256;

fn knots(path: &str) -> Result<Vec<(f64, f64)>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let mut k = Vec::new();
    for line in text.lines().filter(|s| !s.trim().is_empty()) {
        let w: Vec<f64> = line
            .split_whitespace()
            .map(|s| s.parse::<f64>().map_err(|e| e.to_string()))
            .collect::<Result<_, _>>()?;
        if w.len() != 2 || w.iter().any(|v| !v.is_finite()) {
            return Err("drive rows need a finite time and voltage".into());
        }
        k.push((w[0], w[1]));
    }
    if k.len() < 3 || k[0].0 != 0.0 || k.windows(2).any(|w| w[1].0 <= w[0].0) {
        return Err("the drive needs three knots from zero, rising in time".into());
    }
    Ok(k)
}

fn at(k: &[(f64, f64)], t: f64, scale: f64) -> f64 {
    let tp = t % k[k.len() - 1].0;
    let i = k.partition_point(|x| x.0 <= tp).clamp(1, k.len() - 1);
    let ((t0, v0), (t1, v1)) = (k[i - 1], k[i]);
    scale * (v0 + (v1 - v0) * (tp - t0) / (t1 - t0))
}

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    match a.first().map(String::as_str) {
        Some("threshold") if a.len() >= 6 => {
            let n = |s: &str| s.parse::<f64>().map_err(|e| format!("{s}: {e}"));
            let (from, to, step) = (n(&a[2])?, n(&a[3])?, n(&a[4])?);
            if !(0.0..=1.0).contains(&from) || !(from..=1.0).contains(&to) || step <= 0.0 {
                return Err("CUTOFF from 0 to 1, rising, a positive step".into());
            }
            let cutoffs: Vec<f64> = (0..=((to - from) / step + 1e-9) as usize)
                .map(|i| from + step * i as f64)
                .collect();
            threshold(&knots(&a[1])?, &cutoffs, &a[5..])
        }
        Some("pairs") if a.len() >= 5 => {
            let n = |s: &str| s.parse::<f64>().map_err(|e| format!("{s}: {e}"));
            let mut p = Panel::default();
            (p.high_pass.cutoff, p.high_pass.peak, p.high_pass.eg_depth) =
                (n(&a[1])?, n(&a[2])?, n(&a[3])?);
            (p.low_pass.cutoff, p.low_pass.peak) = (1.0, 0.0);
            p.volume = 1.0;
            for v in &a[4..] {
                let c = Controls {
                    eg2_vcf: n(v)?,
                    ..Controls::default()
                };
                let t = Instant::now();
                let q = rev1::pairs_on(ms20::calibration::from_env()?, &p, c)?;
                println!("eg2 {v} V: high-pass pair {:?} Hz ({:.1} ms)", q[0], t.elapsed().as_secs_f64() * 1e3);
            }
            Ok(())
        }
        Some("sweep") if a.len() == 9 => {
            let n = |s: &str| s.parse::<f64>().map_err(|e| format!("{s}: {e}"));
            sweep(
                &knots(&a[1])?,
                [n(&a[2])?, n(&a[3])?, n(&a[4])?, n(&a[5])?, n(&a[6])?],
                &a[7],
                &a[8],
            )
        }
        _ => Err("usage: filters_hi_switch threshold PERIOD FROM TO STEP SERIES... | pairs HP_CUTOFF HP_PEAK EG_DEPTH EG2... | sweep PERIOD HP_CUTOFF HP_PEAK EG_DEPTH EG2_TOP SECONDS OUT.csv EVENTS.csv".into()),
    }
}

fn threshold(k: &[(f64, f64)], cutoffs: &[f64], series: &[String]) -> Result<(), String> {
    println!(
        "series,cutoff,hp_pair_hz,lp_pair_hz,factor,iterations_a_solve,worst_block_iterations,mean_block_us,worst_block_us,capped"
    );
    for series in series {
        let peak = if series.ends_with('7') { 0.7 } else { 1.0 };
        for &c in cutoffs {
            let mut p = Panel::default();
            let scale = match series.trim_end_matches('7') {
                "both" => {
                    (p.high_pass.cutoff, p.high_pass.peak) = (c, peak);
                    (p.low_pass.cutoff, p.low_pass.peak) = (c, peak);
                    2.0
                }
                "lp" => {
                    (p.high_pass.cutoff, p.high_pass.peak) = (0.0, 0.0);
                    (p.low_pass.cutoff, p.low_pass.peak) = (c, peak);
                    1.0
                }
                "hp" => {
                    (p.high_pass.cutoff, p.high_pass.peak) = (c, peak);
                    (p.low_pass.cutoff, p.low_pass.peak) = (1.0, 0.0);
                    1.0
                }
                _ => return Err(format!("unknown series {series}")),
            };
            p.volume = 1.0;
            let pairs = rev1::pairs_on(ms20::calibration::from_env()?, &p, Controls::default())?;
            let hz = |v: Option<f64>| v.map_or("none".into(), |v| format!("{v:.1}"));
            let factors: Vec<usize> = std::env::var("MS20_HI_FACTORS")
                .unwrap_or("2,4".into())
                .split(',')
                .map(|f| f.parse().map_err(|e| format!("factor {f}: {e}")))
                .collect::<Result<_, String>>()?;
            for &factor in &factors {
                let mut path = Path::on(
                    ms20::calibration::from_env()?,
                    Read::SignalOut,
                    RATE,
                    Rate::Fixed(factor),
                    &p,
                    Controls::default(),
                    Options::from_env()?,
                )?;
                let mut n = 0usize;
                let mut input = [0.0; BLOCK];
                let mut fill = |input: &mut [f64; BLOCK]| {
                    for x in input.iter_mut() {
                        *x = at(k, n as f64 / RATE, scale);
                        n += 1;
                    }
                };
                for _ in 0..(0.05 * RATE / BLOCK as f64).ceil() as usize {
                    fill(&mut input);
                    for &x in &input {
                        black_box(path.process(x));
                    }
                }
                let before = path.model.total();
                let (mut worst_it, mut worst_us, mut total_us) = (0u64, 0.0f64, 0.0);
                let blocks = (RATE / BLOCK as f64).ceil() as usize;
                for _ in 0..blocks {
                    fill(&mut input);
                    let i0 = path.model.total().iterations;
                    let t = Instant::now();
                    for &x in &input {
                        black_box(path.process(x));
                    }
                    let us = t.elapsed().as_secs_f64() * 1e6;
                    worst_it = worst_it.max(path.model.total().iterations - i0);
                    worst_us = worst_us.max(us);
                    total_us += us;
                }
                let c1 = path.model.total();
                let rate = RATE * factor as f64;
                eprintln!(
                    "{series} {c:.2} x{factor}: tracked oscillation {:.0} Hz high-pass, {:.0} Hz low-pass",
                    rate / path.model.hp.period_steps(),
                    rate / path.model.lp.period_steps()
                );
                println!(
                    "{series},{c:.2},{},{},{factor},{:.3},{worst_it},{:.1},{worst_us:.1},{}",
                    hz(pairs[0]),
                    hz(pairs[1]),
                    (c1.iterations - before.iterations) as f64 / (c1.steps - before.steps) as f64,
                    total_us / blocks as f64,
                    c1.capped
                );
            }
        }
    }
    Ok(())
}

/// HI's path through a CUTOFF sweep by EG2, beside HI's path held at each rate (see the
/// module's notes).
fn sweep(k: &[(f64, f64)], v: [f64; 5], out: &str, events: &str) -> Result<(), String> {
    use std::io::Write;
    let [cutoff, peak, depth, top, seconds] = v;
    let mut p = Panel::default();
    (p.high_pass.cutoff, p.high_pass.peak, p.high_pass.eg_depth) = (cutoff, peak, depth);
    (p.low_pass.cutoff, p.low_pass.peak) = (1.0, 0.0);
    p.volume = 1.0;
    let eg2 = |t: f64| top * (1.0 - (2.0 * t / seconds - 1.0).abs()).max(0.0);
    let c = |t: f64| Controls {
        eg2_vcf: eg2(t),
        ..Controls::default()
    };
    let o = Options::from_env()?;
    let cal = ms20::calibration::from_env()?;
    let mut paths = [
        Path::on(cal, Read::SignalOut, RATE, Rate::Hi, &p, c(0.0), o)?,
        Path::on(cal, Read::SignalOut, RATE, Rate::Hi, &p, c(0.0), o)?,
        Path::on(cal, Read::SignalOut, RATE, Rate::Hi, &p, c(0.0), o)?,
    ];
    paths[1].force(Some(false));
    paths[2].force(Some(true));
    let n = (seconds * RATE) as usize;
    let lat = paths[0].latency().round() as usize;
    let mut y = [vec![0.0; n], vec![0.0; n], vec![0.0; n]];
    let mut four = vec![false; n];
    let mut ev = std::io::BufWriter::new(std::fs::File::create(events).map_err(|e| e.to_string())?);
    writeln!(ev, "time_s,eg2_v,predicted_hp_pair_hz,to_four").map_err(|e| e.to_string())?;
    let mut changes = 0;
    for i in 0..n {
        let t = i as f64 / RATE;
        let x = at(k, t, 1.0);
        if i % 16 == 0 {
            for p in &mut paths {
                p.set_controls(c(t))?;
            }
        }
        for (j, p) in paths.iter_mut().enumerate() {
            y[j][i] = p.process(x);
        }
        four[i] = paths[0].four();
        if paths[0].switches() > changes {
            changes = paths[0].switches();
            writeln!(
                ev,
                "{t:.6},{:.4},{:.1},{}",
                eg2(t),
                paths[0].model.predicted_pairs()[0].unwrap_or(0.0),
                paths[0].four()
            )
            .map_err(|e| e.to_string())?;
        }
    }
    let mut f = std::io::BufWriter::new(std::fs::File::create(out).map_err(|e| e.to_string())?);
    writeln!(f, "time_s,eg2_v,hi,held_twice,held_four,hi_at_four").map_err(|e| e.to_string())?;
    // Each output at the time it stands for: the latency (whole host samples) removed.
    for i in 0..n - lat {
        let t = i as f64 / RATE;
        writeln!(
            f,
            "{t:.7},{:.5},{:.9e},{:.9e},{:.9e},{}",
            eg2(t),
            y[0][i + lat],
            y[1][i + lat],
            y[2][i + lat],
            u8::from(four[i + lat])
        )
        .map_err(|e| e.to_string())?;
    }
    let capped: u64 = paths.iter().map(|p| p.model.total().capped).sum();
    eprintln!(
        "latency {lat} samples; HI changed rate {} times; capped {capped}",
        paths[0].switches()
    );
    if capped > 0 {
        return Err("capped solves".into());
    }
    Ok(())
}
