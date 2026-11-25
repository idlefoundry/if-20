//! The REV 1 filters and VCA at HI from their own equations (`ms20::hi::rev1::Path`), paced at
//! 256 frames and 48 kHz on one thread. This opens no audio device.
//!
//!     filters_hi2 cost PERIOD SECONDS FACTOR
//!     filters_hi2 render PERIOD SCALE HP_CUTOFF HP_PEAK LP_CUTOFF LP_PEAK VOLUME SECONDS OUT.raw
//!
//! `cost` runs each case five times for SECONDS, the oversampling FACTOR (2, 4 or 8, or `hi` for
//! HI's path changing between twice and four times as its settings ask) with the
//! path's interpolator and the kit's decimator, and prints one CSV row a run; invoke it through
//! `scripts/realtime/bench_filter_hi2.sh` for the exclusive timing lock. The drive is the
//! calibration's period sampled at 48 kHz (the mixer's output as the host would give it),
//! computed before each block and not timed. `render` writes SIGNAL OUT at 48 kHz as raw
//! little-endian f64 for the listening comparison. Both read SIGNAL OUT on the calibration
//! `MS20_CALIBRATION` names (`drawing`, `2026-11-06` or `2026-11-23`; unset, the default).
use ms20::hi::rev1::{Controls, Options, Path, Rate, Read};
use ms20_circuit::Panel;
use std::{
    hint::black_box,
    io::Write,
    time::{Duration, Instant},
};

const RATE: f64 = 48_000.0;
fn block_frames() -> Result<usize, String> {
    match std::env::var("MS20_BLOCK_FRAMES") {
        Ok(s) => s
            .parse::<usize>()
            .ok()
            .filter(|&n| (16..=4096).contains(&n))
            .ok_or_else(|| format!("invalid MS20_BLOCK_FRAMES: {s}")),
        Err(_) => Ok(256),
    }
}

fn number(s: &str) -> Result<f64, String> {
    s.parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
        .ok_or_else(|| format!("not a finite number: {s}"))
}

fn knots(path: &str) -> Result<Vec<(f64, f64)>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let mut k = Vec::new();
    for line in text.lines().filter(|s| !s.trim().is_empty()) {
        let w = line
            .split_whitespace()
            .map(number)
            .collect::<Result<Vec<_>, _>>()?;
        if w.len() != 2 {
            return Err("drive rows need a time and a voltage".into());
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

fn panel(v: [f64; 4], volume: f64) -> Panel {
    let mut p = Panel::default();
    (p.high_pass.cutoff, p.high_pass.peak) = (v[0], v[1]);
    (p.low_pass.cutoff, p.low_pass.peak) = (v[2], v[3]);
    p.volume = volume;
    p
}

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    match a.first().map(String::as_str) {
        Some("cost") if a.len() == 4 => {
            let k = knots(&a[1])?;
            let seconds = number(&a[2])?;
            // `hi`: HI's path, changing rate as its settings ask (0 here).
            let factor = if a[3] == "hi" {
                0
            } else {
                number(&a[3])? as usize
            };
            if !(2.0..=60.0).contains(&seconds) {
                return Err("the duration is 2 to 60 s".into());
            }
            println!("case,factor,run,blocks,mean_us_a_sample,worst_block_us,on_cpu_us_a_sample,worst_block_on_cpu_us,solves,iterations,most,capped,rate_changes");
            let mut capped = 0;
            // The switch sweeps: the high-pass alone at CUTOFF 9.5, its EG depth 3, EG2 from 0
            // to 4 V and back over the timed seconds (its pair 22 to 42 kHz, through HI's
            // threshold), set every 16 samples.
            let sweep = |peak: f64| {
                let mut p = panel([0.95, peak, 1.0, 0.0], 1.0);
                p.high_pass.eg_depth = 0.3;
                p
            };
            for (name, p, scale, swept) in [
                ("default", Panel::default(), 1.0, false),
                ("lp7_peak7_drive1", panel([0.0, 0.0, 0.7, 0.7], 1.0), 1.0, false),
                ("high_peak10_drive2", panel([1.0; 4], 1.0), 2.0, false),
                ("switch_sweep_peak7", sweep(0.7), 1.0, true),
                ("switch_sweep_peak10", sweep(1.0), 1.0, true),
            ] {
                for run in 1..=5 {
                    capped += cost(name, run, &k, scale, &p, seconds, factor, swept)?;
                }
            }
            if capped > 0 {
                return Err(format!("{capped} capped solves"));
            }
            Ok(())
        }
        Some("render") if a.len() == 10 => {
            let k = knots(&a[1])?;
            let scale = number(&a[2])?;
            let v = [number(&a[3])?, number(&a[4])?, number(&a[5])?, number(&a[6])?];
            let p = panel(v, number(&a[7])?);
            let seconds = number(&a[8])?;
            let mut path = Path::on(
                ms20::calibration::from_env()?,
                Read::SignalOut,
                RATE,
                Rate::Fixed(4),
                &p,
                Controls::default(),
                Options::DEFAULT,
            )?;
            let mut out = std::io::BufWriter::new(
                std::fs::File::create(&a[9]).map_err(|e| e.to_string())?,
            );
            for n in 0..(seconds * RATE) as usize {
                let y = path.process(at(&k, n as f64 / RATE, scale));
                out.write_all(&y.to_le_bytes()).map_err(|e| e.to_string())?;
            }
            out.flush().map_err(|e| e.to_string())?;
            let c = path.model.total();
            eprintln!("latency {} samples; {c:?}", path.latency());
            if c.capped > 0 {
                return Err("capped solves".into());
            }
            Ok(())
        }
        _ => Err("usage: filters_hi2 cost PERIOD SECONDS FACTOR | render PERIOD SCALE HP_CUTOFF HP_PEAK LP_CUTOFF LP_PEAK VOLUME SECONDS OUT.raw".into()),
    }
}

/// The thread's time on a CPU, ns (Linux's `/proc/thread-self/schedstat`; it includes the
/// paced sleeps' wake-ups, not the time the thread waited to run).
fn on_cpu_ns() -> Option<u64> {
    std::fs::read_to_string("/proc/thread-self/schedstat")
        .ok()?
        .split_whitespace()
        .next()?
        .parse()
        .ok()
}

#[allow(clippy::too_many_arguments)]
fn cost(
    name: &str,
    run: usize,
    k: &[(f64, f64)],
    scale: f64,
    p: &Panel,
    seconds: f64,
    factor: usize,
    swept: bool,
) -> Result<u64, String> {
    let o = Options::from_env()?;
    let rate = if factor == 0 {
        Rate::Hi
    } else {
        Rate::Fixed(factor)
    };
    // SIGNAL OUT on the calibration `MS20_CALIBRATION` names (unset, the default).
    let cal = ms20::calibration::from_env()?;
    let mut path = Path::on(cal, Read::SignalOut, RATE, rate, p, Controls::default(), o)?;
    let block = block_frames()?;
    let settle = (0.05 * RATE / block as f64).ceil() as usize * block;
    let eg2 = |i: usize| {
        let t = i.saturating_sub(settle) as f64 / RATE;
        4.0 * (1.0 - (2.0 * t / seconds - 1.0).abs()).max(0.0)
    };
    let mut at_sample = 0usize;
    let mut n = 0usize;
    let mut input = vec![0.0; block];
    let mut fill = |input: &mut [f64]| {
        for x in input.iter_mut() {
            *x = at(k, n as f64 / RATE, scale);
            n += 1;
        }
    };
    // 50 ms to settle, untimed.
    for _ in 0..(0.05 * RATE / block as f64).ceil() as usize {
        fill(&mut input);
        for &x in &input {
            black_box(path.process(x));
            at_sample += 1;
        }
    }
    let before = path.model.total();
    let cpu0 = on_cpu_ns();
    let blocks = (seconds * RATE / block as f64).ceil() as usize;
    let (mut total, mut worst) = (Duration::ZERO, Duration::ZERO);
    let mut worst_cpu = 0u64;
    let mut checksum = 0.0;
    let start = Instant::now();
    for b in 0..blocks {
        fill(&mut input);
        let t = Instant::now();
        let c0 = on_cpu_ns();
        for &x in &input {
            if swept && at_sample.is_multiple_of(16) {
                path.set_controls(Controls {
                    eg2_vcf: eg2(at_sample),
                    ..Controls::default()
                })?;
            }
            checksum += black_box(path.process(x));
            at_sample += 1;
        }
        let e = t.elapsed();
        if let (Some(a), Some(b)) = (c0, on_cpu_ns()) {
            worst_cpu = worst_cpu.max(b - a);
        }
        total += e;
        worst = worst.max(e);
        let deadline = start + Duration::from_secs_f64((b + 1) as f64 * block as f64 / RATE);
        if let Some(wait) = deadline.checked_duration_since(Instant::now()) {
            std::thread::sleep(wait);
        }
    }
    if !checksum.is_finite() {
        return Err("non-finite output".into());
    }
    let cpu = on_cpu_ns()
        .zip(cpu0)
        .map(|(b, a)| (b - a) as f64 / 1e3 / (blocks * block) as f64);
    let c = path.model.total();
    println!(
        "{name},{},{run},{blocks},{:.4},{:.1},{},{:.1},{},{},{},{},{}",
        if factor == 0 {
            "hi".to_string()
        } else {
            factor.to_string()
        },
        total.as_secs_f64() * 1e6 / (blocks * block) as f64,
        worst.as_secs_f64() * 1e6,
        cpu.map_or("n/a".into(), |v| format!("{v:.4}")),
        worst_cpu as f64 / 1e3,
        c.steps - before.steps,
        c.iterations - before.iterations,
        c.most,
        c.capped,
        path.switches()
    );
    Ok(c.capped)
}
