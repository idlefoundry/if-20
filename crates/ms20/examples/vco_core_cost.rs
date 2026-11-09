//! VCO 1's real-time core (`hi::vco_core`), paced at 256 frames and 48 kHz. Build release and run
//! under the exclusive timing lock (`scripts/realtime/bench_vco_core.sh`). The map is prepared
//! before timing. Three 2.1 s runs per case; one caller thread; no audio device. Every timed
//! block's allocations are counted.
//!
//! Cases: steady currents at C-3 at 8' (261.6 Hz), at the keyboard's highest pitch (C-4 at 4',
//! 2093 Hz) and at the map's top (10.5 kHz); a sweep moving the current every sample across the
//! map in 0.1 s (each sample a new map lookup, the costliest case).

use ms20::hi::vco_core::{Core, CoreMap, I_MAX, I_MIN};
use ms20_circuit::{circuit::Build, part::Section};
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

fn main() -> Result<(), String> {
    let runs: usize = std::env::var("MS20_VCO_RUNS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(3);
    let map = CoreMap::shared(Section::Vco1, Build::REFERENCE_2026_11_06)?;
    println!(
        "case,run,mean_us_per_sample,worst_block_us,worst_block_cpu_us,worst_block_switches,worst_block,allocations,resets,checksum"
    );
    let steady = |hz: f64| current_for(&map, hz);
    type Case<'a> = (&'a str, Box<dyn Fn(usize) -> f64>);
    let cases: Vec<Case> = vec![
        (
            "c3-8ft",
            Box::new({
                let i = steady(261.625_565);
                move |_| i
            }),
        ),
        (
            "c4-4ft",
            Box::new({
                let i = steady(2_093.004_522);
                move |_| i
            }),
        ),
        ("top", Box::new(move |_| I_MAX)),
        (
            "sweep",
            Box::new(|k: usize| {
                let x = (k as f64 / (0.1 * RATE)).fract();
                let x = if x < 0.5 { 2.0 * x } else { 2.0 - 2.0 * x };
                I_MIN * libm::pow(I_MAX / I_MIN, x)
            }),
        ),
    ];
    for (name, current) in &cases {
        if std::env::var("MS20_VCO_CASE").is_ok_and(|v| v != *name) {
            continue;
        }
        let inputs: Vec<f64> = (0..BLOCKS * FRAMES).map(current).collect();
        for run in 1..=runs {
            let mut core = Core::new(map.clone(), RATE)?;
            let mut sum = Duration::ZERO;
            let (mut worst, mut worst_cpu, mut worst_block) = (Duration::ZERO, 0u64, 0usize);
            let mut worst_switches = 0i64;
            let mut allocations = 0u64;
            let mut checksum = 0.0;
            let start = Instant::now();
            for block in 0..BLOCKS {
                let stamp = audit::stamp();
                let lap = Instant::now();
                for &i in &inputs[block * FRAMES..(block + 1) * FRAMES] {
                    checksum += black_box(core.tick(black_box(i)));
                }
                let elapsed = lap.elapsed();
                let after = audit::stamp();
                allocations += after.allocations - stamp.allocations;
                sum += elapsed;
                if elapsed > worst {
                    worst = elapsed;
                    worst_cpu = after.ns - stamp.ns;
                    worst_switches = after.switches - stamp.switches;
                    worst_block = block;
                }
                if let Some(wait) =
                    Duration::from_secs_f64((block + 1) as f64 * FRAMES as f64 / RATE)
                        .checked_sub(start.elapsed())
                {
                    std::thread::sleep(wait);
                }
            }
            if !checksum.is_finite() {
                return Err(format!("invalid VCO core cost run {name} {run}"));
            }
            println!(
                "{name},{run},{:.6},{:.3},{:.3},{worst_switches},{worst_block},{allocations},{},{checksum:.9}",
                sum.as_secs_f64() * 1e6 / (BLOCKS * FRAMES) as f64,
                worst.as_secs_f64() * 1e6,
                worst_cpu as f64 / 1e3,
                core.resets,
            );
        }
    }
    Ok(())
}
