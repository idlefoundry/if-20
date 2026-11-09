//! Dedicated EG2 hybrid candidate, paced at 256 frames/48 kHz. Build release and
//! run under the exclusive timing lock; prepare and output are outside each lap.
use ms20::hi::eg2_hybrid::Envelope;
use ms20_circuit::{Panel, Trims, circuit::Build};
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
    println!("case,run,mean_us_per_sample,worst_block_us,edge_worst_block_us,checksum");
    for (name, values, fast) in [
        ("diagnostic-B", [0.0, 0.0, 0.175, 0.5, 0.215], false),
        ("minimum", [0.0; 5], false),
        ("middle", [0.5; 5], false),
        ("maximum", [1.0; 5], false),
        ("fast-retriggers", [0.0, 0.0, 0.175, 0.5, 0.215], true),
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
        let period = if fast { 0.004 } else { 0.5 };
        let width = if fast { 0.001 } else { 0.1 };
        let mut knots = vec![(0.0, 5.0)];
        let mut t = 0.05;
        while t < BLOCKS as f64 * FRAMES as f64 / RATE {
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
                knots.last().expect("knots").1
            } else {
                let (a, b) = (knots[i - 1], knots[i]);
                a.1 + (b.1 - a.1) * (at - a.0) / (b.0 - a.0)
            }
        };
        for run in 1..=3 {
            let mut model = Envelope::new(&p, &Trims::FACTORY, Build::DRAWING, RATE)?;
            let mut trace = Vec::with_capacity(BLOCKS);
            let mut sum = Duration::ZERO;
            let mut worst = Duration::ZERO;
            let mut edge_worst = Duration::ZERO;
            let mut checksum = 0.0;
            let start = Instant::now();
            for block in 0..BLOCKS {
                let before = model.counters();
                let stamp = audit::stamp();
                let lap = Instant::now();
                for k in block * FRAMES + 1..=(block + 1) * FRAMES {
                    let end = k as f64 / RATE;
                    while model.time < end {
                        let at = model.time;
                        let i = knots.partition_point(|k| k.0 <= at);
                        let to = end.min(knots.get(i).map_or(end, |k| k.0));
                        let y = model
                            .advance(black_box(trigger(at)), black_box(trigger(to)), to - at)
                            .map_err(|e| {
                                format!(
                                    "{name}, run {run}, block {block}, sample {k}: {e}; {:?}",
                                    model.counters()
                                )
                            })?;
                        checksum += black_box(y.vca + y.reverse);
                    }
                }
                let elapsed = lap.elapsed();
                let after_stamp = audit::stamp();
                let after = model.counters();
                let events = after.0.events - before.0.events + after.1.events - before.1.events;
                let roots = after.0.roots - before.0.roots + after.1.roots - before.1.roots;
                let iterations = after.0.iterations - before.0.iterations + after.1.iterations
                    - before.1.iterations;
                let edge = knots.iter().any(|k| {
                    k.0 > block as f64 * FRAMES as f64 / RATE
                        && k.0 <= (block + 1) as f64 * FRAMES as f64 / RATE
                });
                trace.push((
                    block,
                    edge,
                    elapsed.as_nanos(),
                    after_stamp.ns - stamp.ns,
                    after_stamp.switches - stamp.switches,
                    after_stamp.allocations - stamp.allocations,
                    events,
                    roots,
                    iterations,
                    after.2.solves - before.2.solves,
                ));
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
            let counters = model.counters();
            if !checksum.is_finite()
                || counters.0.capped + counters.1.capped + counters.2.capped > 0
            {
                return Err("invalid hybrid cost run".into());
            }
            println!(
                "{name},{run},{:.6},{:.3},{:.3},{checksum:.9}",
                sum.as_secs_f64() * 1e6 / (BLOCKS * FRAMES) as f64,
                worst.as_secs_f64() * 1e6,
                edge_worst.as_secs_f64() * 1e6
            );
            for (b, e, w, c, s, a, n, r, i, f) in trace {
                eprintln!("block,{name},{run},{b},{e},{w},{c},{s},{a},{n},{r},{i},{f}");
            }
            eprintln!("{name},{run},counters {counters:?}");
        }
    }
    Ok(())
}
