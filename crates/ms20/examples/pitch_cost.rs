//! The whole pitch path in real time (`hi::pitch::PitchPath`: keyboard CV and portamento, the
//! output network, MASTER TUNE's bus, both converters and both cores), paced at 256 frames and
//! 48 kHz. Build release and run under the exclusive timing lock
//! (`scripts/realtime/bench_pitch.sh`). Preparation is before timing. Three 2.1 s runs a case;
//! one caller thread; no audio device; every timed block's allocations counted.
//!
//! Cases: a held C-3 at the default panel; the keyboard's highest C at 4' on both VCOs; a fast
//! legato line with portamento (a new key every 50 ms, portamento 0.3, so the CV moves every
//! sample); each again with both VCOs' waveshapers (`-shapers`).

use ms20::hi::pitch::PitchPath;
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
    let runs: usize = std::env::var("MS20_PITCH_RUNS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(3);
    let (trims, build) = (Trims::REFERENCE_2026_11_06, Build::REFERENCE_2026_11_06);
    println!(
        "case,run,mean_us_per_sample,worst_block_us,worst_block_cpu_us,worst_block_switches,worst_block,allocations,checksum"
    );
    let home = Panel::default();
    let mut top = home;
    (top.range_one, top.range_two) = (1, 1);
    let mut legato = home;
    legato.portamento = 0.3;
    for (name, panel, line) in [
        ("held-c3", home, false),
        ("top-c-4ft", top, false),
        ("legato-portamento", legato, true),
        ("held-c3-shapers", home, false),
        ("top-c-4ft-shapers", top, false),
        ("legato-portamento-shapers", legato, true),
    ] {
        if std::env::var("MS20_PITCH_CASE").is_ok_and(|v| v != name) {
            continue;
        }
        for run in 1..=runs {
            let shapers = name.ends_with("-shapers");
            let mut path = PitchPath::new(&panel, &trims, build, RATE)?;
            path.key(if name.starts_with("top-c-4ft") {
                36
            } else {
                24
            });
            if shapers {
                path = path.with_shapers(&panel, &trims, build, RATE)?;
            }
            let mut sum = Duration::ZERO;
            let (mut worst, mut worst_cpu, mut worst_block) = (Duration::ZERO, 0u64, 0usize);
            let mut worst_switches = 0i64;
            let mut allocations = 0u64;
            let mut checksum = 0.0;
            let start = Instant::now();
            for block in 0..BLOCKS {
                if line && block % 9 == 0 {
                    path.key([12, 19, 24, 16, 31, 7][(block / 9) % 6]);
                }
                let stamp = audit::stamp();
                let lap = Instant::now();
                for _ in 0..FRAMES {
                    if shapers {
                        let [a, b] = path.tick_outputs();
                        checksum += black_box(a.saw + a.triangle + a.pulse + b.saw + b.pulse);
                    } else {
                        let [a, b] = path.tick();
                        checksum += black_box(a + b);
                    }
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
                return Err(format!("invalid pitch cost run {name} {run}"));
            }
            println!(
                "{name},{run},{:.6},{:.3},{:.3},{worst_switches},{worst_block},{allocations},{checksum:.9}",
                sum.as_secs_f64() * 1e6 / (BLOCKS * FRAMES) as f64,
                worst.as_secs_f64() * 1e6,
                worst_cpu as f64 / 1e3,
            );
        }
    }
    Ok(())
}
