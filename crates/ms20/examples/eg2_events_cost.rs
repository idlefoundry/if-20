//! The complete EG2 (`hi::eg2_events`: contour and events), paced at 256 frames and 48 kHz.
//! Build release and run under the exclusive timing lock (`scripts/realtime/bench_eg2_timing.sh`
//! with `MS20_EG2_EXAMPLE=eg2_events_cost`). Preparation and output stay outside each lap.
//! Three 2.1 s runs per case; one caller thread; no audio device. `MS20_EG2_CASE` selects a
//! case; `MS20_EG2_RUNS` the number of runs. Every timed block's allocations are counted.
//! `MS20_CALIBRATION=2026-11-23` builds EG2 on the 2026-11-23 calibration instead of the drawing.

use ms20::calibration::Calibration;
use ms20::hi::eg2_events::{Detail, Envelope, Q22Edge};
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

fn main() -> Result<(), String> {
    let cal = match std::env::var("MS20_CALIBRATION").as_deref() {
        Ok("2026-11-23") => Calibration::REFERENCE_2026_11_23,
        Ok(other) => return Err(format!("unknown MS20_CALIBRATION {other}")),
        Err(_) => Calibration::DRAWING,
    };
    let runs: usize = std::env::var("MS20_EG2_RUNS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(3);
    println!(
        "case,run,mean_us_per_sample,worst_block_us,worst_block_cpu_us,worst_block_switches,worst_block,edge_worst_block_us,allocations,window_steps,max_window_steps,contour_restarts,capped,checksum"
    );
    for (name, values, fast) in [
        ("diagnostic-B", [0.0, 0.0, 0.175, 0.5, 0.215], false),
        ("minimum", [0.0; 5], false),
        ("middle", [0.5; 5], false),
        ("maximum", [1.0; 5], false),
        ("fast-retriggers", [0.0, 0.0, 0.175, 0.5, 0.215], true),
        ("idle", [0.0, 0.0, 0.175, 0.5, 0.215], false),
    ] {
        if std::env::var("MS20_EG2_CASE").is_ok_and(|v| v != name) {
            continue;
        }
        let mut p = Panel::default();
        (
            p.eg2.hold,
            p.eg2.attack,
            p.eg2.decay,
            p.eg2.sustain,
            p.eg2.release,
        ) = (values[0], values[1], values[2], values[3], values[4]);
        // As the earlier EG2 benches: a 0.1 s note every 0.5 s, or a 1 ms note every 4 ms.
        let period = if fast { 0.004 } else { 0.5 };
        let width = if fast { 0.001 } else { 0.1 };
        let mut knots = vec![(0.0, 5.0)];
        let mut t = 0.05;
        while name != "idle" && t < BLOCKS as f64 * FRAMES as f64 / RATE {
            knots.extend([
                (t, 5.0),
                (t + 10e-6, 0.0),
                (t + width, 0.0),
                (t + width + 10e-6, 5.0),
            ]);
            t += period;
        }
        let trigger = |at: f64| {
            let i = knots.partition_point(|k| k.0 <= at);
            if i >= knots.len() {
                knots.last().map_or(5.0, |k| k.1)
            } else {
                let (a, b) = (knots[i - 1], knots[i]);
                a.1 + (b.1 - a.1) * (at - a.0) / (b.0 - a.0)
            }
        };
        for run in 1..=runs {
            let mut detail = Detail::default();
            if std::env::var_os("MS20_EG2_STATIC_Q22").is_some() {
                detail.q22 = Q22Edge::Static;
            }
            let mut model = Envelope::with_detail(&p, &cal.trims, cal.build, RATE, detail)?;
            let mut sum = Duration::ZERO;
            let (mut worst, mut worst_cpu, mut worst_block) = (Duration::ZERO, 0u64, 0usize);
            let mut worst_switches = 0i64;
            let mut edge_worst = Duration::ZERO;
            let mut allocations = 0u64;
            let mut checksum = 0.0;
            let start = Instant::now();
            for block in 0..BLOCKS {
                let stamp = audit::stamp();
                let lap = Instant::now();
                for k in block * FRAMES + 1..=(block + 1) * FRAMES {
                    let end = k as f64 / RATE;
                    while model.time < end - 1e-15 {
                        let at = model.time;
                        let i = knots.partition_point(|k| k.0 <= at + 1e-15);
                        let to = end.min(knots.get(i).map_or(end, |k| k.0));
                        let y = model
                            .advance(black_box(trigger(at)), black_box(trigger(to)), to - at)
                            .map_err(|e| format!("{name}, run {run}, block {block}: {e}"))?;
                        checksum += black_box(y.vca + y.reverse);
                    }
                }
                let elapsed = lap.elapsed();
                let after = audit::stamp();
                allocations += after.allocations - stamp.allocations;
                let edge = knots.iter().any(|k| {
                    k.0 > block as f64 * FRAMES as f64 / RATE
                        && k.0 <= (block + 1) as f64 * FRAMES as f64 / RATE
                });
                sum += elapsed;
                if elapsed > worst {
                    worst = elapsed;
                    worst_cpu = after.ns - stamp.ns;
                    worst_switches = after.switches - stamp.switches;
                    worst_block = block;
                }
                if edge {
                    edge_worst = edge_worst.max(elapsed);
                }
                if let Some(wait) =
                    Duration::from_secs_f64((block + 1) as f64 * FRAMES as f64 / RATE)
                        .checked_sub(start.elapsed())
                {
                    std::thread::sleep(wait);
                }
            }
            let c = model.counters;
            if !checksum.is_finite() || c.capped + model.contour_counters().capped > 0 {
                return Err(format!("invalid EG2 cost run {name} {run}"));
            }
            println!(
                "{name},{run},{:.6},{:.3},{:.3},{worst_switches},{worst_block},{:.3},{allocations},{},{},{},{},{checksum:.9}",
                sum.as_secs_f64() * 1e6 / (BLOCKS * FRAMES) as f64,
                worst.as_secs_f64() * 1e6,
                worst_cpu as f64 / 1e3,
                edge_worst.as_secs_f64() * 1e6,
                c.window_steps,
                c.max_window_steps,
                c.contour_restarts,
                c.capped
            );
        }
    }
    Ok(())
}
