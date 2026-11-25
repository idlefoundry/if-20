#![allow(clippy::field_reassign_with_default)]
//! Complete real-time MS-20 REV 1 voice (`hi::voice::Voice`), paced at 48 kHz (256 or 128
//! frames via `MS20_BLOCK_FRAMES`), counting allocations per block and solver caps.
//! Build release and run under the exclusive timing lock (`scripts/realtime/bench_voice.sh`).
//! Preparation stays outside the laps; three 2.1 s runs per case; one caller thread; no audio
//! device. `MS20_COST_CASE` selects cases by prefix; `MS20_COST_RUNS` the runs; `MS20_CALIBRATION`
//! the calibration (default `2026-11-23`).

use ms20::hi::voice::{Voice, warm_shared_tables};
use ms20_circuit::{
    Panel,
    panel::{WaveformOne, WaveformTwo},
};
use std::{
    hint::black_box,
    time::{Duration, Instant},
};

#[path = "support/eg2_audit.rs"]
mod audit;

#[global_allocator]
static ALLOCATOR: audit::Allocator = audit::Allocator;

const RATE: f64 = 48_000.0;
const TOTAL_SAMPLES: usize = 100_864; // ~2.101 s, exact multiple of 256 and 128

fn default_panel() -> Panel {
    let mut p = Panel::default();
    p.high_pass.cutoff = 0.0;
    p.low_pass.cutoff = 1.0;
    p.eg2.sustain = 1.0;
    p.eg2.release = 0.05;
    p.volume = 0.5;
    p
}

fn resonant_mod_panel() -> Panel {
    let mut p = default_panel();
    p.low_pass.cutoff = 0.7;
    p.low_pass.peak = 0.7;
    p.low_pass.eg_depth = 0.6;
    p.low_pass.modulation_depth = 0.4;
    p.pitch_mg_depth = 0.3;
    p.pitch_eg_depth = 0.3;
    p.mg_rate = 0.6;
    p.eg1.delay = 0.0;
    p.eg1.attack = 0.05;
    p.eg1.release = 0.08;
    p.eg2.attack = 0.02;
    p.eg2.decay = 0.15;
    p.eg2.sustain = 0.35;
    p.eg2.release = 0.1;
    p.volume = 0.7;
    p
}

fn heavy_panel() -> Panel {
    let mut p = resonant_mod_panel();
    p.waveform_one = WaveformOne::Noise;
    p.waveform_two = WaveformTwo::Ring;
    p.high_pass.cutoff = 0.6;
    p.high_pass.peak = 0.9;
    p.high_pass.modulation_depth = 0.4;
    p.low_pass.cutoff = 0.65;
    p.low_pass.peak = 0.95;
    p.portamento = 0.25;
    p.volume = 0.8;
    p
}

fn main() -> Result<(), String> {
    let cal = ms20::calibration::from_env()?;
    let frames: usize = std::env::var("MS20_BLOCK_FRAMES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(256);
    if frames == 0 || !TOTAL_SAMPLES.is_multiple_of(frames) {
        return Err(format!(
            "MS20_BLOCK_FRAMES={frames} must divide {TOTAL_SAMPLES}"
        ));
    }
    let blocks = TOTAL_SAMPLES / frames;
    let runs: usize = std::env::var("MS20_COST_RUNS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(3);

    let warm_t0 = Instant::now();
    warm_shared_tables(&cal)?;
    eprintln!(
        "# warm_shared_tables({:?}): {:.3} s",
        cal.build,
        warm_t0.elapsed().as_secs_f64()
    );

    let cases: [(&str, Panel, bool); 4] = [
        ("default", default_panel(), true),
        ("resonant_mod", resonant_mod_panel(), true),
        ("heavy", heavy_panel(), true),
        ("idle", default_panel(), false),
    ];

    println!(
        "case,frames,run,mean_us_per_sample,worst_block_us,worst_block_cpu_us,worst_block_switches,worst_block,allocations,capped,switches,checksum"
    );

    let mut buf = vec![0.0; frames];
    let notes = [48u8, 55, 60, 67, 64, 72];
    for (name, panel, play_notes) in cases {
        if std::env::var("MS20_COST_CASE").is_ok_and(|v| !name.starts_with(v.as_str())) {
            continue;
        }
        for run in 1..=runs {
            let mut voice = Voice::new(&panel, &cal, RATE)?;
            let mut sum = Duration::ZERO;
            let (mut worst, mut worst_block) = (Duration::ZERO, 0usize);
            let (mut worst_cpu, mut worst_switches) = (0u64, 0i64);
            let mut allocations = 0u64;
            let mut checksum = 0.0_f64;
            let start = Instant::now();

            for block in 0..blocks {
                let t = block as f64 * frames as f64 / RATE;
                if play_notes {
                    let slot = (t / 0.35) as usize;
                    let phase = t - slot as f64 * 0.35;
                    if phase < 0.25 {
                        voice.note_on(notes[slot % notes.len()]);
                    } else {
                        voice.note_off();
                    }
                }
                let stamp = audit::stamp();
                let lap = Instant::now();
                voice.process_block(&mut buf)?;
                let mut acc = 0.0;
                for &x in &buf {
                    acc += x;
                }
                checksum += black_box(acc);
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
                    Duration::from_secs_f64((block + 1) as f64 * frames as f64 / RATE)
                        .checked_sub(start.elapsed())
                {
                    std::thread::sleep(wait);
                }
            }
            let c = voice.counters();
            let capped = c.total_caps();
            if !checksum.is_finite() || capped > 0 {
                return Err(format!("invalid cost run {name} {run}: capped={capped}"));
            }
            println!(
                "{name},{frames},{run},{:.6},{:.3},{:.3},{worst_switches},{worst_block},{allocations},{capped},{},{checksum:.9}",
                sum.as_secs_f64() * 1e6 / TOTAL_SAMPLES as f64,
                worst.as_secs_f64() * 1e6,
                worst_cpu as f64 / 1e3,
                c.filter_rate_switches,
            );
        }
    }

    // Measure set_panel cost (pitch/EG/mixer only vs filter knob turn) outside paced laps.
    let mut panel = resonant_mod_panel();
    let mut voice = Voice::new(&panel, &cal, RATE)?;
    let s0 = audit::stamp();
    let t0 = Instant::now();
    for k in 0..100 {
        panel.master_tune = 0.2 + 0.005 * k as f64;
        panel.interval = 0.2 + 0.005 * k as f64;
        panel.pulse_width = 0.01 * k as f64;
        panel.eg2.decay = 0.1 + 0.005 * k as f64;
        voice.set_panel(&panel)?;
    }
    let dt_fast = t0.elapsed().as_secs_f64() * 1e6 / 100.0;
    let alloc_fast = audit::stamp().allocations - s0.allocations;

    let t1 = Instant::now();
    for k in 0..5 {
        panel.low_pass.cutoff = 0.5 + 0.05 * k as f64;
        voice.set_panel(&panel)?;
    }
    let dt_filter = t1.elapsed().as_secs_f64() * 1e3 / 5.0;
    eprintln!(
        "# set_panel: pitch/eg/mixer={dt_fast:.2} us (allocs={alloc_fast}), filter_turn={dt_filter:.2} ms"
    );
    Ok(())
}
