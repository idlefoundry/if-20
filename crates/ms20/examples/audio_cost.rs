//! The noise source, the ring modulator and the mixer at HI in real time (`hi::noise`,
//! `hi::ring`, `hi::mixer`), each alone, paced at 256 frames and 48 kHz: the cost a 48 kHz sample
//! against their slices (0.1, 0.2 and 0.1 us, `docs/work/rt-voice-audio.md`). Build release and
//! run under the exclusive timing lock (`scripts/realtime/bench_audio.sh`). Preparation is before
//! timing. Three 2.1 s runs a case; one caller thread; no audio device; every timed block's
//! allocations counted.
//!
//! Cases: the noise source with the playing source (and with the reference's, for the record);
//! the ring at a slow and at the fastest pair (both comparators' crossings given, as the shapers
//! report them); the shapers' crossing watch, VCO 2 at RING at the top C, with and without it
//! (the ring's share of the shapers); the mixer at four times the rate (four steps a sample, HI's
//! filter rate) and at 48 kHz.

use ms20::hi::{mixer::Mixer, noise, pitch::PitchPath, ring::Ring, shapers::Crossings};
use ms20_circuit::Panel;
use ms20_circuit::panel::{WaveformOne, WaveformTwo};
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

/// Both comparators' crossings for every sample of the run: two trapezoids at `f1` and `f2`.
fn crossings(ring: &Ring, f1: f64, f2: f64) -> Vec<[Crossings; 2]> {
    let c = ring.character;
    let n = BLOCKS * FRAMES;
    let h = 1.0 / RATE;
    let mut out = vec![[Crossings::default(); 2]; n];
    for (k, f) in [f1, f2].into_iter().enumerate() {
        let period = 1.0 / f;
        let mut start = 0.0;
        while start < n as f64 * h {
            for (j, level) in ring.thresholds(k).into_iter().enumerate() {
                let up = start + (level - c.rails[k][0]) / c.slew[k];
                let down = start + 0.5 * period + (c.rails[k][1] - level) / c.slew[k];
                for (t, rising) in [(up, true), (down, false)] {
                    let s = (t / h) as usize;
                    if s < n {
                        let x = &mut out[s][k];
                        if x.count < Crossings::CAPACITY {
                            let at = t / h - s as f64;
                            let mut i = x.count;
                            while i > 0 && x.at[i - 1] > at {
                                x.at[i] = x.at[i - 1];
                                x.level[i] = x.level[i - 1];
                                x.rising[i] = x.rising[i - 1];
                                i -= 1;
                            }
                            x.at[i] = at;
                            x.level[i] = j as u8;
                            x.rising[i] = rising;
                            x.count += 1;
                        }
                    }
                }
            }
            start += period;
        }
    }
    out
}

struct Stats {
    sum: Duration,
    cpu: u64,
    worst: Duration,
    worst_cpu: u64,
    worst_switches: i64,
    worst_block: usize,
    allocations: u64,
}

/// Runs `block` (one 256-frame block, given its index) paced, timing each.
fn paced(mut block: impl FnMut(usize) -> f64) -> (Stats, f64) {
    let mut s = Stats {
        sum: Duration::ZERO,
        cpu: 0,
        worst: Duration::ZERO,
        worst_cpu: 0,
        worst_switches: 0,
        worst_block: 0,
        allocations: 0,
    };
    let mut checksum = 0.0;
    let start = Instant::now();
    for b in 0..BLOCKS {
        let stamp = audit::stamp();
        let lap = Instant::now();
        checksum += block(b);
        let elapsed = lap.elapsed();
        let after = audit::stamp();
        s.allocations += after.allocations - stamp.allocations;
        s.sum += elapsed;
        s.cpu += after.ns - stamp.ns;
        if elapsed > s.worst {
            s.worst = elapsed;
            s.worst_cpu = after.ns - stamp.ns;
            s.worst_switches = after.switches - stamp.switches;
            s.worst_block = b;
        }
        if let Some(wait) = Duration::from_secs_f64((b + 1) as f64 * FRAMES as f64 / RATE)
            .checked_sub(start.elapsed())
        {
            std::thread::sleep(wait);
        }
    }
    (s, checksum)
}

fn main() -> Result<(), String> {
    let runs: usize = std::env::var("MS20_AUDIO_RUNS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(3);
    let cal = ms20::calibration::from_env()?;
    println!(
        "case,run,mean_us_per_sample,mean_cpu_us_per_sample,worst_block_us,worst_block_cpu_us,worst_block_switches,worst_block,allocations,checksum"
    );
    let cases = [
        "noise-white",
        "noise-reference",
        "ring-slow",
        "ring-fast",
        "shapers-ring-top-c",
        "shapers-ring-top-c-watch",
        "mixer-four",
        "mixer-host",
    ];
    // Prepared once, outside timing.
    let noise_white = noise::Noise::new(&cal, RATE, noise::Source::White)?;
    let noise_reference = noise::Noise::new(&cal, RATE, noise::Source::Reference)?;
    let ring = Ring::new(&cal, RATE)?;
    let slow = crossings(&ring, 330.0, 220.0);
    // The fastest pair: both VCOs near their top at 4' and 2' (about 4 and 8 kHz).
    let fast = crossings(&ring, 4186.0, 8372.0);
    let ring_panel = Panel {
        waveform_two: WaveformTwo::Ring,
        range_one: 1,
        range_two: 1,
        ..Panel::default()
    };
    let path = PitchPath::new(&ring_panel, &cal, RATE)?.with_shapers(&ring_panel, &cal, RATE)?;
    let mixer_panel = cal.panel(&Panel {
        waveform_one: WaveformOne::Saw,
        waveform_two: WaveformTwo::Ring,
        mixer_one: 7.0,
        mixer_two: 5.0,
        master_tune: 0.0,
        interval: 0.0,
        ..Panel::default()
    })?;
    let inputs: Vec<[f64; 2]> = (0..FRAMES * 4)
        .map(|k| {
            let t = k as f64 / (4.0 * RATE);
            [
                (std::f64::consts::TAU * 220.0 * t).sin() * 4.0,
                if (t * 330.0).fract() < 0.5 {
                    0.69
                } else {
                    -0.61
                },
            ]
        })
        .collect();
    for name in cases {
        if std::env::var("MS20_AUDIO_CASE").is_ok_and(|v| v != name) {
            continue;
        }
        for run in 1..=runs {
            let (stats, checksum) = match name {
                "noise-white" | "noise-reference" => {
                    let mut n = if name == "noise-white" {
                        noise_white.clone()
                    } else {
                        noise_reference.clone()
                    };
                    n.start();
                    paced(|_| {
                        let mut s = 0.0;
                        for _ in 0..FRAMES {
                            let [w, p] = n.step();
                            s += black_box(w + p);
                        }
                        s
                    })
                }
                "ring-slow" | "ring-fast" => {
                    let mut r = ring.clone();
                    let list = if name == "ring-slow" { &slow } else { &fast };
                    r.start(ring.character.rails[0][0], ring.character.rails[1][0]);
                    paced(|b| {
                        let mut s = 0.0;
                        for k in 0..FRAMES {
                            let c = &list[b * FRAMES + k];
                            s += black_box(r.step(&c[0], &c[1]));
                        }
                        s
                    })
                }
                "shapers-ring-top-c" | "shapers-ring-top-c-watch" => {
                    let mut p = path.clone();
                    if name.ends_with("-watch") {
                        let sh = p.shapers_mut().ok_or("shapers")?;
                        sh[0].watch(ring.thresholds(0));
                        sh[1].watch(ring.thresholds(1));
                    }
                    p.key(36);
                    paced(|_| {
                        let mut s = 0.0;
                        for _ in 0..FRAMES {
                            let [a, b] = p.tick_outputs();
                            s += black_box(a.pulse + b.pulse);
                        }
                        s
                    })
                }
                "mixer-four" | "mixer-host" => {
                    let steps = if name == "mixer-four" { 4 } else { 1 };
                    let mut m = Mixer::new(&cal, &mixer_panel, RATE * steps as f64)?;
                    paced(|_| {
                        let mut s = 0.0;
                        for k in 0..FRAMES * steps {
                            let u = inputs[k % inputs.len()];
                            s += black_box(m.step(u[0], u[1]));
                        }
                        s
                    })
                }
                _ => unreachable!(),
            };
            if !checksum.is_finite() {
                return Err(format!("invalid audio cost run {name} {run}"));
            }
            println!(
                "{name},{run},{:.6},{:.6},{:.3},{:.3},{},{},{},{checksum:.9}",
                stats.sum.as_secs_f64() * 1e6 / (BLOCKS * FRAMES) as f64,
                stats.cpu as f64 / 1e3 / (BLOCKS * FRAMES) as f64,
                stats.worst.as_secs_f64() * 1e6,
                stats.worst_cpu as f64 / 1e3,
                stats.worst_switches,
                stats.worst_block,
                stats.allocations,
            );
        }
    }
    Ok(())
}
