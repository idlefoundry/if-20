//! A paced subtotal: only both regenerative reset loops, with their sink currents free.
//! This does not time the keyboard, converters, buffers, shapers or band-limiting.
//! Run the release binary under the exclusive timing lock with bench_vco_reset.sh.

use ms20::hi::vco_reset::Reset;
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
const BLOCKS: usize = 100;
const FACTOR: usize = 4;

fn main() -> Result<(), String> {
    println!(
        "case,run,mean_us_per_sample,mean_cpu_us_per_sample,worst_block_us,worst_block_cpu_us,worst_block,worst_block_switches,allocations,steps,iterations,capped,checksum"
    );
    for (name, sink, moving) in [("20-uA", 20e-6, false)] {
        // Supplying arbitrary currents makes this a cost stimulus rather than a claim
        // about any key or scale. A later converter must supply the real boundary.
        let inputs: Vec<[f64; 2]> = (0..BLOCKS * FRAMES * FACTOR)
            .map(|i| {
                let t = i as f64 / (RATE * FACTOR as f64);
                let current = if moving {
                    let x = (t / 0.002).fract();
                    5e-6 + (sink - 5e-6) * if x < 0.5 { 2.0 * x } else { 2.0 * (1.0 - x) }
                } else {
                    sink
                };
                // C11/C2 only holds the two approximate rates together. It is not tuning.
                [current, current * (3.0 / 6.2)]
            })
            .collect();
        for run in 1..=3 {
            let mut cores = [
                Reset::new(
                    Section::Vco1,
                    Build::REFERENCE_2026_11_06,
                    RATE * FACTOR as f64,
                    sink,
                )?
                .with_event_windows(),
                Reset::new(
                    Section::Vco2,
                    Build::REFERENCE_2026_11_06,
                    RATE * FACTOR as f64,
                    sink * (3.0 / 6.2),
                )?
                .with_event_windows(),
            ];
            // Kick the unstable operating point, then warm the exact code path. The
            // initial condition and all preparation are outside the measured blocks.
            for (i, &pair) in inputs.iter().enumerate().take(4096) {
                let k = if i < 4 { 1e-6 } else { 0.0 };
                for (core, current) in cores.iter_mut().zip(pair) {
                    black_box(core.step(current + k).map_err(|e| format!("{name}, run {run}, warm-up native call {i}, counters {:?}: {e}; no paced cost was measured", core.counters()))?);
                }
            }
            let before = cores.each_ref().map(|c| c.counters());
            let start = Instant::now();
            let mut wall = Duration::ZERO;
            let mut cpu_ns = 0;
            let mut worst = (Duration::ZERO, 0u64, 0, 0);
            let mut allocations = 0;
            let mut checksum = 0.0;
            for block in 0..BLOCKS {
                let a = audit::stamp();
                let lap = Instant::now();
                let at = block * FRAMES * FACTOR;
                for &pair in &inputs[at..at + FRAMES * FACTOR] {
                    for (core, current) in cores.iter_mut().zip(pair) {
                        checksum += black_box(core.step(black_box(current))?);
                    }
                }
                let elapsed = lap.elapsed();
                let b = audit::stamp();
                let cpu = b.ns - a.ns;
                allocations += b.allocations - a.allocations;
                wall += elapsed;
                cpu_ns += cpu;
                if elapsed > worst.0 {
                    worst = (elapsed, cpu, block, b.switches - a.switches);
                }
                let deadline =
                    start + Duration::from_secs_f64((block + 1) as f64 * FRAMES as f64 / RATE);
                if let Some(remaining) = deadline.checked_duration_since(Instant::now()) {
                    std::thread::sleep(remaining);
                }
            }
            let after = cores.each_ref().map(|c| c.counters());
            let delta = |get: fn(ms20::hi::rev1::Counters) -> u64| {
                (0..2).map(|i| get(after[i]) - get(before[i])).sum::<u64>()
            };
            if allocations != 0 || !checksum.is_finite() || delta(|c| c.capped) != 0 {
                return Err("invalid reset cost run".into());
            }
            let samples = (BLOCKS * FRAMES) as f64;
            println!(
                "{name},{run},{:.9},{:.9},{:.3},{:.3},{},{},{},{},{},{},{:.12e}",
                wall.as_secs_f64() * 1e6 / samples,
                cpu_ns as f64 / 1000.0 / samples,
                worst.0.as_secs_f64() * 1e6,
                worst.1 as f64 / 1000.0,
                worst.2,
                worst.3,
                allocations,
                delta(|c| c.steps),
                delta(|c| c.iterations),
                delta(|c| c.capped),
                checksum
            );
        }
    }
    Ok(())
}
