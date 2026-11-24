//! EG1 (`hi::eg1`) and the MG (`hi::mg`), paced at 256 frames and 48 kHz, against their slices
//! (0.15 us a sample for EG1, 0.2 acceptable; 0.1 us for the MG). Build release and run under
//! the exclusive timing lock (`scripts/realtime/bench_eg1_mg.sh`). Preparation stays outside
//! the laps; three 2.1 s runs per case; one caller thread; no audio device. `MS20_COST_CASE`
//! selects a case, `MS20_COST_RUNS` the number of runs; every timed block's allocations are
//! counted. The calibration is `MS20_CALIBRATION` (default 2026-11-23).

use ms20::hi::eg1::Eg1;
use ms20::hi::mg::Mg;
use ms20_circuit::Panel;
use std::{
    hint::black_box,
    time::{Duration, Instant},
};
#[path = "support/eg2_audit.rs"]
mod audit;
#[global_allocator]
static ALLOCATOR: audit::Allocator = audit::Allocator;
const RATE: f64 = 48_000.0;
const FRAMES: usize = 256;
const BLOCKS: usize = 394;

enum Spec {
    Eg1(Panel, Vec<(f64, f64)>),
    Mg(Panel),
}

enum Model {
    Eg1(Box<Eg1>, Vec<(f64, f64)>),
    Mg(Box<Mg>),
}

fn knots(period: f64, width: f64) -> Vec<(f64, f64)> {
    let mut k = vec![(0.0, 5.0)];
    let mut t = 0.05;
    while t < BLOCKS as f64 * FRAMES as f64 / RATE {
        k.extend([
            (t, 5.0),
            (t + 10e-6, 0.0),
            (t + width, 0.0),
            (t + width + 10e-6, 5.0),
        ]);
        t += period;
    }
    k
}

fn level(knots: &[(f64, f64)], at: f64) -> f64 {
    let i = knots.partition_point(|k| k.0 <= at);
    if i >= knots.len() {
        knots.last().map_or(5.0, |k| k.1)
    } else {
        let (a, b) = (knots[i - 1], knots[i]);
        a.1 + (b.1 - a.1) * (at - a.0) / (b.0 - a.0)
    }
}

fn main() -> Result<(), String> {
    let cal = ms20::calibration::from_env()?;
    let runs: usize = std::env::var("MS20_COST_RUNS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(3);
    println!(
        "case,run,mean_us_per_sample,worst_block_us,worst_block_cpu_us,worst_block_switches,worst_block,allocations,capped,checksum"
    );
    type Case = (&'static str, [f64; 3], f64, f64);
    // Electrical fractions: the extremes, short and typical times with every phase inside a
    // 2.1 s lap, 1 ms keys every 4 ms, and no key.
    let eg1_cases: [Case; 7] = [
        ("eg1-minimum", [0.0; 3], 0.5, 0.1),
        ("eg1-short", [0.02, 0.02, 0.02], 0.5, 0.25),
        ("eg1-typical", [0.0, 0.05, 0.05], 1.0, 0.6),
        ("eg1-middle", [0.5; 3], 0.5, 0.25),
        ("eg1-maximum", [1.0; 3], 0.5, 0.25),
        ("eg1-fast-retriggers", [0.0; 3], 0.004, 0.001),
        ("eg1-idle", [0.0; 3], 1e9, 0.1),
    ];

    let mut cases: Vec<(&str, Spec)> = Vec::new();
    for (name, c, period, width) in eg1_cases {
        let mut p = Panel::default();
        (p.eg1.delay, p.eg1.attack, p.eg1.release) = (c[0], c[1], c[2]);
        let k = if period > 1e6 {
            vec![(0.0, 5.0)]
        } else {
            knots(period, width)
        };
        cases.push((name, Spec::Eg1(p, k)));
    }
    for (name, rate, shape) in [
        ("mg-slowest", 0.0, 0.5),
        ("mg-middle", 0.5, 0.5),
        ("mg-fastest-triangle", 1.0, 0.5),
        ("mg-fastest-saw", 1.0, 0.0),
        ("mg-fastest-ramp", 1.0, 1.0),
    ] {
        let mut p = Panel::default();
        (p.mg_rate, p.mg_shape) = (rate, shape);
        cases.push((name, Spec::Mg(p)));
    }
    for (name, spec) in cases.iter() {
        if std::env::var("MS20_COST_CASE").is_ok_and(|v| !name.starts_with(v.as_str())) {
            continue;
        }
        for run in 1..=runs {
            let mut model = match spec {
                Spec::Eg1(p, k) => Model::Eg1(Box::new(Eg1::new(p, &cal, RATE)?), k.clone()),
                Spec::Mg(p) => Model::Mg(Box::new(Mg::new(p, &cal, RATE)?)),
            };
            let mut sum = Duration::ZERO;
            let (mut worst, mut worst_block) = (Duration::ZERO, 0usize);
            let (mut worst_cpu, mut worst_switches) = (0u64, 0i64);
            let mut allocations = 0u64;
            let mut checksum = 0.0;
            let start = Instant::now();
            for block in 0..BLOCKS {
                let stamp = audit::stamp();
                let lap = Instant::now();
                match &mut model {
                    Model::Eg1(m, k) => {
                        for n in block * FRAMES + 1..=(block + 1) * FRAMES {
                            let end = n as f64 / RATE;
                            while m.time < end - 1e-15 {
                                let at = m.time;
                                let i = k.partition_point(|x| x.0 <= at + 1e-15);
                                let to = end.min(k.get(i).map_or(end, |x| x.0));
                                let y = m
                                    .advance(
                                        black_box(level(k, at)),
                                        black_box(level(k, to)),
                                        to - at,
                                    )
                                    .map_err(|e| format!("{name} {run} {block}: {e}"))?;
                                checksum += black_box(y.j12 + y.reverse);
                            }
                        }
                    }
                    Model::Mg(m) => {
                        for _ in 0..FRAMES {
                            let y = m.step();
                            checksum += black_box(y.triangle + y.pulse);
                        }
                    }
                }
                let elapsed = lap.elapsed();
                let after = audit::stamp();
                allocations += after.allocations - stamp.allocations;
                sum += elapsed;
                if elapsed > worst {
                    worst = elapsed;
                    worst_block = block;
                    worst_cpu = after.ns - stamp.ns;
                    worst_switches = after.switches - stamp.switches;
                }
                if let Some(wait) =
                    Duration::from_secs_f64((block + 1) as f64 * FRAMES as f64 / RATE)
                        .checked_sub(start.elapsed())
                {
                    std::thread::sleep(wait);
                }
            }
            let capped = match &model {
                Model::Eg1(m, _) => m.counters.capped,
                Model::Mg(m) => m.counters.capped,
            };
            if !checksum.is_finite() || capped > 0 {
                return Err(format!("invalid cost run {name} {run}"));
            }
            println!(
                "{name},{run},{:.6},{:.3},{:.3},{worst_switches},{worst_block},{allocations},{capped},{checksum:.9}",
                sum.as_secs_f64() * 1e6 / (BLOCKS * FRAMES) as f64,
                worst.as_secs_f64() * 1e6,
                worst_cpu as f64 / 1e3,
            );
        }
    }
    Ok(())
}
