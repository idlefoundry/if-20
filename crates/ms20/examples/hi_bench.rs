//! Reproducible HI sound-quality & performance benchmark harness.
//!
//! Usage:
//!   cargo run --release -p ms20 --example hi_bench -- --save-golden /tmp/if20-hi-golden
//!   cargo run --release -p ms20 --example hi_bench -- --check-golden /tmp/if20-hi-golden
#![allow(
    clippy::unwrap_used,
    clippy::needless_range_loop,
    clippy::field_reassign_with_default,
    clippy::too_many_arguments
)]

use ms20::calibration::Calibration;
use ms20::hi::patchbay::{InJack, OutJack, PatchMatrix};
use ms20::hi::voice::{Voice, VoiceQuality};
use ms20_circuit::{
    Panel,
    panel::{WaveformOne, WaveformTwo},
};
use std::fs;
use std::hint::black_box;
use std::path::Path;
use std::time::Instant;

const RATE: f64 = 48_000.0;
const WARMUP: usize = 2_400;
const GOLDEN_N: usize = 24_000; // 0.5 s per scenario
const BENCH_N: usize = 48_000; // 1.0 s per run
const BENCH_RUNS: usize = 5;

#[cfg(target_os = "macos")]
fn promote_pcore_qos() {}

#[cfg(not(target_os = "macos"))]
fn promote_pcore_qos() {}

struct Scenario {
    name: &'static str,
    build: fn() -> Voice,
    sweep: bool,
}

fn base_panel() -> Panel {
    let mut p = Panel::default();
    p.waveform_one = WaveformOne::Saw;
    p.waveform_two = WaveformTwo::Saw;
    p.range_one = 2;
    p.range_two = 1;
    p.mixer_one = 0.7;
    p.mixer_two = 0.3;
    p.high_pass.cutoff = 0.10;
    p.high_pass.peak = 0.20;
    p.low_pass.cutoff = 0.68;
    p.low_pass.peak = 0.50;
    p.low_pass.eg_depth = 0.35;
    p.eg2.attack = 0.05;
    p.eg2.decay = 0.35;
    p.eg2.sustain = 0.65;
    p.eg2.release = 0.25;
    p.mg_rate = 0.45;
    p.pitch_mg_depth = 0.15;
    p.volume = 0.70;
    p
}

fn make_voice(p: &Panel, rev2: bool, sync: bool, fm: bool, drive_db: f64, patched: bool) -> Voice {
    let cal = Calibration::REFERENCE_2026_11_23;
    let rate = std::env::var("IF20_GOLDEN_RATE")
        .map(|value| value.parse::<f64>().expect("IF20_GOLDEN_RATE in hertz"))
        .unwrap_or(RATE);
    let mut v = Voice::new_poly(p, &cal, rate).unwrap();
    v.set_quality(VoiceQuality::Hi);
    v.set_switches(sync, fm, rev2);
    v.set_drive_db(drive_db);
    if patched {
        let mut pm = PatchMatrix::new();
        pm.connect(OutJack::MgTri, InJack::LpCv);
        pm.connect(OutJack::Eg1Out, InJack::HpCv);
        v.set_patch(pm);
    }
    v.note_on(57); // A3
    for _ in 0..WARMUP {
        black_box(v.step().unwrap());
    }
    v
}

fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "hi_rev1_saw_lpf",
            build: || make_voice(&base_panel(), false, false, false, 0.0, false),
            sweep: false,
        },
        Scenario {
            name: "hi_rev1_self_osc",
            build: || {
                let mut p = base_panel();
                p.high_pass.cutoff = 0.35;
                p.high_pass.peak = 0.85;
                p.low_pass.cutoff = 0.60;
                p.low_pass.peak = 0.96;
                make_voice(&p, false, false, false, 0.0, false)
            },
            sweep: false,
        },
        Scenario {
            name: "hi_rev1_sync_fm_patch_drive",
            build: || {
                let mut p = base_panel();
                p.waveform_one = WaveformOne::Pulse;
                p.pulse_width = 0.35;
                p.low_pass.peak = 0.65;
                make_voice(&p, false, true, true, 12.0, true)
            },
            sweep: true,
        },
        Scenario {
            name: "hi_rev2_saw_lpf",
            build: || make_voice(&base_panel(), true, false, false, 0.0, false),
            sweep: false,
        },
        Scenario {
            name: "hi_rev2_peak_drive_sweep",
            build: || {
                let mut p = base_panel();
                p.high_pass.cutoff = 0.25;
                p.high_pass.peak = 0.70;
                p.low_pass.cutoff = 0.55;
                p.low_pass.peak = 0.90;
                make_voice(&p, true, false, false, 12.0, false)
            },
            sweep: true,
        },
    ]
}

fn run_capture(sc: &Scenario) -> (Vec<f64>, u64, u64) {
    let mut v = (sc.build)();
    let mut p = *v.panel();
    let mut out = Vec::with_capacity(GOLDEN_N);
    for i in 0..GOLDEN_N {
        if sc.sweep && (i % 64 == 0) {
            let t = i as f64 / GOLDEN_N as f64;
            p.low_pass.cutoff = 0.35 + 0.45 * (t * std::f64::consts::TAU).sin().abs();
            v.set_panel_realtime(&p).unwrap();
        }
        out.push(v.step().unwrap());
    }
    let c = v.counters();
    let iters = c.rev1.iterations + c.rev2.iterations;
    (out, c.total_caps(), iters)
}

fn run_bench(sc: &Scenario) -> f64 {
    let mut v = (sc.build)();
    let mut p = *v.panel();
    let mut samples = Vec::with_capacity(BENCH_RUNS);
    for _ in 0..BENCH_RUNS {
        let t0 = Instant::now();
        let mut acc = 0.0f64;
        for i in 0..BENCH_N {
            if sc.sweep && (i % 64 == 0) {
                let t = i as f64 / BENCH_N as f64;
                p.low_pass.cutoff = 0.35 + 0.45 * (t * std::f64::consts::TAU).sin().abs();
                v.set_panel_realtime(&p).unwrap();
            }
            acc += v.step().unwrap();
        }
        black_box(acc);
        samples.push(t0.elapsed().as_secs_f64() * 1e6 / BENCH_N as f64);
    }
    samples.sort_by(|a, b| a.total_cmp(b));
    samples[BENCH_RUNS / 2]
}

fn write_f64s(path: &Path, data: &[f64]) {
    let mut bytes = Vec::with_capacity(data.len() * 8);
    for &x in data {
        bytes.extend_from_slice(&x.to_le_bytes());
    }
    fs::write(path, bytes).unwrap();
}

fn read_f64s(path: &Path) -> Vec<f64> {
    let bytes = fs::read(path).unwrap();
    bytes
        .chunks_exact(8)
        .map(|c| f64::from_le_bytes(c.try_into().unwrap()))
        .collect()
}

fn main() {
    promote_pcore_qos();
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|arg| arg == "--probe-rates") {
        let cal = Calibration::REFERENCE_2026_11_23;
        for rate in [
            1_234.567_8,
            8_000.0,
            11_025.0,
            22_050.0,
            192_000.0,
            384_000.0,
            1_234_567.8,
        ] {
            for rev2 in [false, true] {
                let revision = if rev2 { 2 } else { 1 };
                let result = Voice::new_poly(&base_panel(), &cal, rate).and_then(|mut voice| {
                    voice.set_switches(false, false, rev2);
                    voice.note_on(57);
                    let mut peak = 0.0_f64;
                    for _ in 0..((0.05 * rate) as usize).max(256) {
                        let y = voice.step()?;
                        assert!(y.is_finite(), "rate {rate}, REV {revision}");
                        peak = peak.max(y.abs());
                    }
                    Ok(peak)
                });
                println!("{rate} Hz REV {revision}: {result:?}");
            }
        }
        return;
    }
    let save_dir = args
        .iter()
        .position(|a| a == "--save-golden")
        .and_then(|i| args.get(i + 1))
        .cloned();
    let check_dir = args
        .iter()
        .position(|a| a == "--check-golden")
        .and_then(|i| args.get(i + 1))
        .cloned();

    if let Some(ref d) = save_dir {
        fs::create_dir_all(d).unwrap();
    }

    let mut failed = false;
    println!(
        "{:<29} {:>10} {:>10} {:>10} {:>12} {:>10}",
        "SCENARIO", "MED us/smp", "ITERS", "CAPS", "MAX DIFF", "RMS DIFF"
    );
    for sc in scenarios() {
        let (buf, caps, iters) = run_capture(&sc);
        let mut max_diff = 0.0f64;
        let mut rms_db = f64::NEG_INFINITY;

        if let Some(ref d) = save_dir {
            write_f64s(&Path::new(d).join(format!("{}.bin", sc.name)), &buf);
        }
        if let Some(ref d) = check_dir {
            let gold = read_f64s(&Path::new(d).join(format!("{}.bin", sc.name)));
            assert_eq!(gold.len(), buf.len(), "length mismatch on {}", sc.name);
            let mut sum_sq = 0.0f64;
            let mut ref_sq = 0.0f64;
            for (&a, &b) in buf.iter().zip(gold.iter()) {
                let e = (a - b).abs();
                if e > max_diff {
                    max_diff = e;
                }
                sum_sq += e * e;
                ref_sq += b * b;
            }
            let rel_rms = (sum_sq / ref_sq.max(1e-30)).sqrt();
            rms_db = if rel_rms > 0.0 {
                20.0 * rel_rms.log10()
            } else {
                f64::NEG_INFINITY
            };
            if caps > 0 || rms_db > -110.0 || !max_diff.is_finite() {
                failed = true;
            }
        }
        let med_us = run_bench(&sc);
        let rms_str = if rms_db.is_infinite() {
            "exact".to_string()
        } else {
            format!("{rms_db:+.1} dB")
        };
        println!(
            "{:<29} {:>10.3} {:>10} {:>10} {:>12.3e} {:>10}",
            sc.name, med_us, iters, caps, max_diff, rms_str
        );
    }
    if failed {
        eprintln!("GOLDEN ACCURACY OR CAP CHECK FAILED!");
        std::process::exit(1);
    }
}
