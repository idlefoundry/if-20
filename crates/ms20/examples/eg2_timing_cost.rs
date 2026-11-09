//! Paced lower-bound cost: C40/IC22 with gate logic supplied for free, never a whole-EG2 cost.
//! Build --release (workspace debug = 1), then run under the exclusive daw-timing.lock.
//! Five 2.1 s runs per setting; 256 frames, 48 kHz, one caller thread, no audio device.

use ms20::hi::eg2::{Gates, RateTiming, Timing};
use ms20_circuit::{Panel, Trims, circuit::Build};
use std::{
    hint::black_box,
    time::{Duration, Instant},
};

const RATE: f64 = 48_000.0;
const FRAMES: usize = 256;
const BLOCKS: usize = 394;

#[path = "support/eg2_audit.rs"]
mod audit;
#[global_allocator]
static ALLOCATOR: audit::Allocator = audit::Allocator;

fn main() -> Result<(), String> {
    let audit = std::env::var_os("MS20_EG2_AUDIT").is_some();
    let stride: usize = std::env::var("MS20_EG2_STRIDE")
        .unwrap_or("0".into())
        .parse()
        .map_err(|_| "invalid stride")?;
    let settings = [
        ("minimum", [0.0; 5], false),
        ("diagnostic-B", [0.0, 0.0, 0.175, 0.5, 0.215], false),
        ("middle", [0.5; 5], false),
        ("maximum", [1.0; 5], false),
        ("fast-retriggers", [0.0, 0.0, 0.175, 0.5, 0.215], true),
    ];
    println!(
        "setting,run,mean_us_per_sample,worst_block_us,edge_worst_block_us,iterations_per_solve,capped,checksum"
    );
    for (name, controls, fast) in settings {
        let mut panel = Panel::default();
        (
            panel.eg2.hold,
            panel.eg2.attack,
            panel.eg2.decay,
            panel.eg2.sustain,
            panel.eg2.release,
        ) = (
            controls[0],
            controls[1],
            controls[2],
            controls[3],
            controls[4],
        );
        // These are deliberately synthetic gate controls, with both edge polarities and
        // a 1 ms retrigger stress case. The hold/pulse/comparator logic costs zero here.
        let gates: Vec<_> = (0..BLOCKS * FRAMES)
            .map(|k| {
                let phase = k % if fast { 48 } else { 24_000 };
                if phase < if fast { 8 } else { 240 } {
                    Gates {
                        attack: 15.0,
                        decay: 0.0,
                        hold: 15.0,
                    }
                } else if phase < if fast { 24 } else { 960 } {
                    Gates {
                        attack: 0.0,
                        decay: 15.0,
                        hold: 0.0,
                    }
                } else if phase < if fast { 40 } else { 12_000 } {
                    Gates {
                        attack: 15.0,
                        decay: 15.0,
                        hold: 0.0,
                    }
                } else {
                    Gates {
                        attack: 15.0,
                        decay: 0.0,
                        hold: 15.0,
                    }
                }
            })
            .collect();
        for run in 1..=5 {
            let mut model = Timing::new(&panel, &Trims::FACTORY, Build::DRAWING)?;
            let mut reduced =
                RateTiming::new(&panel, &Trims::FACTORY, Build::DRAWING, RATE, stride.max(1))?;
            // Warm code/data without carrying a different starting state into the measurement.
            for &g in gates.iter().take(4096) {
                black_box(model.step(g, 1.0 / RATE)?);
            }
            let mut model = Timing::new(&panel, &Trims::FACTORY, Build::DRAWING)?;
            let start = Instant::now();
            let mut sum = Duration::ZERO;
            let mut worst = Duration::ZERO;
            let mut edge_worst = Duration::ZERO;
            let mut checksum = 0.0;
            let mut previous = gates[0];
            let mut trace = Vec::with_capacity(BLOCKS);
            for block in 0..BLOCKS {
                let at = block * FRAMES;
                let edge = (at..at + FRAMES).any(|i| {
                    i > 0 && {
                        let (a, b) = (gates[i - 1], gates[i]);
                        a.attack != b.attack || a.decay != b.decay || a.hold != b.hold
                    }
                });
                let before = if stride == 0 {
                    model.counters()
                } else {
                    reduced.counters()
                };
                let stamp = if audit {
                    audit::stamp()
                } else {
                    audit::Stamp::default()
                };
                let lap = Instant::now();
                for &g in &gates[at..at + FRAMES] {
                    let event = g.attack != previous.attack
                        || g.decay != previous.decay
                        || g.hold != previous.hold;
                    let y = if stride == 0 {
                        model.step(black_box(g), black_box(1.0 / RATE))
                    } else {
                        reduced.step(black_box(g), black_box(1.0 / RATE), event)
                    }?;
                    previous = g;
                    checksum += black_box(y.vca + y.reverse);
                }
                let elapsed = lap.elapsed();
                if audit {
                    let end = audit::stamp();
                    let after = if stride == 0 {
                        model.counters()
                    } else {
                        reduced.counters()
                    };
                    trace.push((
                        block,
                        edge,
                        elapsed.as_nanos(),
                        end.ns - stamp.ns,
                        end.switches - stamp.switches,
                        end.allocations - stamp.allocations,
                        after.solves - before.solves,
                        after.iterations - before.iterations,
                    ));
                }
                sum += elapsed;
                worst = worst.max(elapsed);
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
            let c = if stride == 0 {
                model.counters()
            } else {
                reduced.counters()
            };
            if c.capped != 0 || !checksum.is_finite() {
                return Err("invalid timing run".into());
            }
            println!(
                "{name},{run},{:.6},{:.3},{:.3},{:.4},{},{checksum:.9}",
                sum.as_secs_f64() * 1e6 / (BLOCKS * FRAMES) as f64,
                worst.as_secs_f64() * 1e6,
                edge_worst.as_secs_f64() * 1e6,
                c.iterations as f64 / c.solves as f64,
                c.capped
            );
            for (block, edge, wall, cpu, switches, allocations, solves, iterations) in trace {
                eprintln!(
                    "block,{name},{run},{block},{},{edge},{wall},{cpu},{switches},{allocations},{solves},{iterations}",
                    block * FRAMES
                );
            }
        }
    }
    Ok(())
}
