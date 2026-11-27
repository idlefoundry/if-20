//! Times `Voice::new` + `enable_rev2` + 19 clones (the plug-in's 20-voice pool), cold then warm.
#![allow(
    clippy::unwrap_used,
    clippy::needless_range_loop,
    clippy::field_reassign_with_default,
    clippy::too_many_arguments
)]
use ms20::calibration::Calibration;
use ms20::hi::voice::Voice;
use ms20_circuit::Panel;
use std::time::Instant;

fn main() -> Result<(), String> {
    let cal = Calibration::REFERENCE_2026_11_23;
    let mut p = Panel::default();
    p.high_pass.cutoff = 0.0;
    p.low_pass.cutoff = 1.0;
    p.volume = 0.5;
    let rounds: usize = std::env::var("ROUNDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(3);
    for round in 0..rounds {
        let t0 = Instant::now();
        let mut v = Voice::new(&p, &cal, 48_000.0)?;
        let t1 = Instant::now();
        v.enable_rev2()?;
        let t2 = Instant::now();
        let mut pool = Vec::with_capacity(20);
        for i in 0..19u64 {
            let mut c = v.clone();
            c.reseed_noise(i + 1);
            pool.push(c);
        }
        pool.push(v);
        let t3 = Instant::now();
        println!(
            "round {round}: new {:.2} ms, enable_rev2 {:.2} ms, 19 clones {:.2} ms, total {:.2} ms",
            (t1 - t0).as_secs_f64() * 1e3,
            (t2 - t1).as_secs_f64() * 1e3,
            (t3 - t2).as_secs_f64() * 1e3,
            (t3 - t0).as_secs_f64() * 1e3
        );
    }
    Ok(())
}
