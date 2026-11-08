//! The event generator's reduced-rate cost before fine event work or coupling to C40.
use ms20::hi::eg2_logic::Logic;
use ms20_circuit::{Panel, Trims, circuit::Build};
use std::{
    hint::black_box,
    time::{Duration, Instant},
};
#[path = "support/eg2_audit.rs"]
mod audit;
#[global_allocator]
static ALLOCATOR: audit::Allocator = audit::Allocator;

fn main() -> Result<(), String> {
    let every: usize = std::env::var("MS20_EG2_STRIDE")
        .unwrap_or("16".into())
        .parse()
        .map_err(|_| "stride")?;
    println!("case,run,mean_us_per_host_sample,worst_block_us,checksum");
    for (name, values, fast) in [
        ("diagnostic-B", [0.0, 0.0, 0.175, 0.5, 0.215], false),
        ("hold-middle", [0.5, 0.0, 0.175, 0.5, 0.215], false),
        ("fast-retriggers", [0.0, 0.0, 0.175, 0.5, 0.215], true),
    ] {
        if std::env::var("MS20_EG2_CASE").is_ok_and(|selected| selected != name) {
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
        for run in 1..=5 {
            let mut logic = Logic::new(&p, &Trims::FACTORY, Build::DRAWING, 48_000.0, every)?;
            if run == 1 {
                eprintln!("{name}: {}", logic.description());
            }
            let start = Instant::now();
            let mut sum = Duration::ZERO;
            let mut worst = Duration::ZERO;
            let mut trace = Vec::with_capacity(394);
            let mut checksum = 0.0;
            for block in 0..394 {
                let before = logic.counters().clone();
                let stamp = audit::stamp();
                let lap = Instant::now();
                for k in (block * 256..(block + 1) * 256).step_by(every) {
                    let phase = k % if fast { 96 } else { 24_000 };
                    let gate = if phase < if fast { 48 } else { 12_000 } {
                        0.0
                    } else {
                        5.0
                    };
                    // Boundary supplied free for this lower-bound measurement. The ramp
                    // exercises Q21, not an invented replacement for C40's own model.
                    let env = if fast {
                        2.5
                    } else {
                        (phase as f64 / 2000.0).min(5.4)
                    };
                    let g = logic.step(black_box(gate), black_box(env)).map_err(|e| {
                        format!(
                            "{name}, run {run}, block {block}, sample {k}: {e}; {:?}",
                            logic.counters()
                        )
                    })?;
                    checksum += black_box(g.attack + g.decay + g.hold);
                }
                let elapsed = lap.elapsed();
                let end = audit::stamp();
                let after = logic.counters();
                trace.push((
                    block,
                    elapsed.as_nanos(),
                    end.ns - stamp.ns,
                    end.switches - stamp.switches,
                    end.allocations - stamp.allocations,
                    after.steps - before.steps,
                    after.iterations - before.iterations,
                    after.resteps - before.resteps,
                ));
                sum += elapsed;
                worst = worst.max(elapsed);
                if let Some(wait) = Duration::from_secs_f64((block + 1) as f64 * 256.0 / 48_000.0)
                    .checked_sub(start.elapsed())
                {
                    std::thread::sleep(wait);
                }
            }
            println!(
                "{name},{run},{:.6},{:.3},{checksum:.9}",
                sum.as_secs_f64() * 1e6 / (394.0 * 256.0),
                worst.as_secs_f64() * 1e6
            );
            for (b, w, c, s, a, n, i, r) in trace {
                eprintln!("block,{name},{run},{b},{w},{c},{s},{a},{n},{i},{r}");
            }
            eprintln!("{name},{run},counters {:?}", logic.counters());
        }
    }
    Ok(())
}
