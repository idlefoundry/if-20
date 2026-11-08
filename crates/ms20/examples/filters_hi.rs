//! Cost-first REV 1 candidate. This opens no audio device.
//!
//! filters_hi drive PERIOD SCALE HP_CUTOFF HP_PEAK LP_CUTOFF LP_PEAK STOP OUT.csv
//! filters_hi cost PERIOD SECONDS
//!
//! Fractions are electrical. `drive` writes the native 192 kHz outputs in the existing
//! compare_drive.py format. `cost` includes the kit's 4x decimation, at 256 frames, paced;
//! invoke it through scripts/realtime/bench_filter_hi.sh for the exclusive timing lock.
use ms20::hi::filter::{Controls, Prototype};
use ms20_circuit::Panel;
use std::{
    hint::black_box,
    io::Write,
    path::Path,
    time::{Duration, Instant},
};

#[derive(Debug)]
struct Drive(Vec<(f64, f64)>);

impl Drive {
    fn read(path: &str) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
        let mut knots = Vec::new();
        for line in text.lines().filter(|s| !s.trim().is_empty()) {
            let w = line
                .split_whitespace()
                .map(number)
                .collect::<Result<Vec<_>, _>>()?;
            if w.len() != 2 {
                return Err("drive rows need a time and a voltage".into());
            }
            knots.push((w[0], w[1]));
        }
        if knots.len() < 3 || knots[0].0 != 0.0 || knots.windows(2).any(|k| k[1].0 <= k[0].0) {
            return Err("drive needs three knots, starting at zero, with increasing times".into());
        }
        Ok(Self(knots))
    }

    fn at(&self, t: f64, scale: f64) -> f64 {
        let tp = t % self.0[self.0.len() - 1].0;
        let k = self
            .0
            .partition_point(|k| k.0 <= tp)
            .clamp(1, self.0.len() - 1);
        let ((t0, v0), (t1, v1)) = (self.0[k - 1], self.0[k]);
        scale * (v0 + (v1 - v0) * (tp - t0) / (t1 - t0))
    }
}

fn number(s: &str) -> Result<f64, String> {
    s.parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
        .ok_or_else(|| format!("not a finite number: {s}"))
}

fn panel(values: &[f64; 4], volume: f64) -> Panel {
    let mut p = Panel::default();
    p.high_pass.cutoff = values[0];
    p.high_pass.peak = values[1];
    p.low_pass.cutoff = values[2];
    p.low_pass.peak = values[3];
    p.volume = volume;
    p
}

fn main() -> Result<(), String> {
    let a: Vec<_> = std::env::args().skip(1).collect();
    match a.first().map(String::as_str) {
        Some("drive") if a.len() == 9 => {
            let drive = Drive::read(&a[1])?;
            let scale = number(&a[2])?;
            let values = [number(&a[3])?, number(&a[4])?, number(&a[5])?, number(&a[6])?];
            let stop = number(&a[7])?;
            if values.iter().any(|v| !(0.0..=1.0).contains(v)) || scale <= 0.0 || !(0.25..=10.0).contains(&stop) {
                return Err("fractions 0 to 1, positive drive scale, duration 0.25 to 10 s required".into());
            }
            render(&drive, scale, &panel(&values, 1.0), stop, Path::new(&a[8]))
        }
        Some("cost") if a.len() == 3 => {
            let drive = Drive::read(&a[1])?;
            let seconds = number(&a[2])?;
            if !(2.0..=60.0).contains(&seconds) {
                return Err("cost duration must be 2 to 60 seconds".into());
            }
            println!("case,run,blocks,mean_us_a_sample,worst_block_us,iterations,capped,checksum");
            let mut within_slice = true;
            for (name, p, scale) in [
                ("default", Panel::default(), 1.0),
                ("lp7_peak7_drive1", panel(&[0.0, 0.0, 0.7, 0.7], 1.0), 1.0),
                ("high_peak10_drive2", panel(&[1.0; 4], 1.0), 2.0),
            ] {
                for run in 1..=5 {
                    within_slice &= cost(name, run, &drive, scale, &p, seconds)?;
                }
            }
            if within_slice {
                Ok(())
            } else {
                Err("the filter candidate exceeds its 1.2 us a sample slice".into())
            }
        }
        _ => Err("usage: filters_hi drive PERIOD SCALE HP_CUTOFF HP_PEAK LP_CUTOFF LP_PEAK STOP OUT.csv | cost PERIOD SECONDS".into()),
    }
}

fn render(drive: &Drive, scale: f64, p: &Panel, stop: f64, path: &Path) -> Result<(), String> {
    let mut f = Prototype::new(48_000.0, p, Controls::default())?;
    let rate = f.native_rate();
    let mut out = std::io::BufWriter::new(std::fs::File::create(path).map_err(|e| e.to_string())?);
    for k in 1..=(stop * rate).round() as usize {
        let t = k as f64 / rate;
        let x = drive.at(t, scale);
        let y = f.step_native(x)?;
        if t >= stop - 0.2 {
            writeln!(out, "{t:.12e} {x:.9e} {:.9e} {:.9e}", y[1], y[2])
                .map_err(|e| e.to_string())?;
        }
    }
    out.flush().map_err(|e| e.to_string())?;
    eprintln!(
        "{}; {:?}; latency {} samples",
        f.shape(),
        f.counters(),
        f.latency()
    );
    Ok(())
}

fn cost(
    name: &str,
    run: usize,
    drive: &Drive,
    scale: f64,
    p: &Panel,
    seconds: f64,
) -> Result<bool, String> {
    const BLOCK: usize = 256;
    const RATE: f64 = 48_000.0;
    let mut f = Prototype::new(RATE, p, Controls::default())?;
    let mut k = 0;
    let mut tick = |f: &mut Prototype| -> Result<f64, String> {
        let input = std::array::from_fn(|_| {
            k += 1;
            drive.at(k as f64 / (4.0 * RATE), scale)
        });
        Ok(f.process(input)?[2])
    };
    for _ in 0..2400 {
        black_box(tick(&mut f)?);
    }
    let blocks = (seconds * RATE / BLOCK as f64).ceil() as usize;
    let mut total = Duration::ZERO;
    let mut worst = Duration::ZERO;
    let mut checksum = 0.0;
    let iterations = f.counters().iterations;
    let start = Instant::now();
    for b in 0..blocks {
        let at = Instant::now();
        for _ in 0..BLOCK {
            checksum += black_box(tick(&mut f)?);
        }
        let elapsed = at.elapsed();
        total += elapsed;
        worst = worst.max(elapsed);
        let deadline = start + Duration::from_secs_f64((b + 1) as f64 * BLOCK as f64 / RATE);
        if let Some(wait) = deadline.checked_duration_since(Instant::now()) {
            std::thread::sleep(wait);
        }
    }
    if !checksum.is_finite() {
        return Err("non-finite benchmark checksum".into());
    }
    println!(
        "{name},{run},{blocks},{:.6},{:.3},{},{},{checksum:.9e}",
        total.as_secs_f64() * 1e6 / (blocks * BLOCK) as f64,
        worst.as_secs_f64() * 1e6,
        f.counters().iterations - iterations,
        f.counters().capped
    );
    Ok(total.as_secs_f64() * 1e6 / (blocks * BLOCK) as f64 <= 1.2)
}
