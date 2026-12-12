//! Linux. Measure the ESP alone and as an audio-rate source in a resonant voice.
//! Pin to one CPU under the timing lock. A frame count of zero means continuous
//! rendering. The other rows pace callbacks against absolute deadlines.

use ms20::{
    Voice, VoiceQuality,
    calibration::DEFAULT,
    hi::{esp::Esp, patchbay::PatchMatrix},
};
use ms20_circuit::{
    Panel,
    panel::{WaveformOne, WaveformTwo},
};
use std::{
    f64::consts::TAU,
    hint::black_box,
    time::{Duration, Instant},
};

#[path = "support/eg2_audit.rs"]
mod audit;

#[global_allocator]
static ALLOCATOR: audit::Allocator = audit::Allocator;

const CONTINUOUS: usize = 65_536;
const PACED: usize = 16_384;
const WARM: usize = 4096;

fn measure(
    name: &str,
    rate: f64,
    run: usize,
    frames: usize,
    input: &[f64],
    mut step: impl FnMut(f64) -> f64,
) {
    let mut out = [0.0; CONTINUOUS];
    let (size, count) = if frames == 0 {
        (CONTINUOUS, CONTINUOUS)
    } else {
        (frames, PACED)
    };
    let (mut cpu, mut elapsed, mut worst, mut switches) = (0, 0, 0, 0);
    let start = Instant::now();
    for (block, samples) in input[..count].chunks_exact(size).enumerate() {
        let before = audit::stamp();
        let lap = Instant::now();
        for (y, &x) in out[block * size..].iter_mut().zip(samples) {
            *y = step(x);
        }
        let ns = lap.elapsed().as_nanos();
        let after = audit::stamp();
        assert_eq!(before.allocations, after.allocations, "{name}");
        elapsed += ns;
        worst = worst.max(ns);
        cpu += after.ns - before.ns;
        switches += after.switches - before.switches;
        if frames != 0 {
            let deadline = Duration::from_secs_f64(((block + 1) * size) as f64 / rate);
            if let Some(wait) = deadline.checked_sub(start.elapsed()) {
                std::thread::sleep(wait);
            }
        }
    }
    let energy = out[..count].iter().map(|v| v * v).sum::<f64>();
    assert!(energy.is_finite() && energy > 0.0, "{name}");
    let wall = elapsed as f64 / count as f64;
    let thread = cpu as f64 / count as f64;
    let worst_us = worst as f64 / 1000.0;
    println!(
        "{rate},{name},{frames},{run},{wall:.2},{thread:.2},{worst_us:.2},{switches},{energy:.9}"
    );
}

fn main() -> Result<(), String> {
    let mut p = Panel {
        waveform_one: WaveformOne::Pulse,
        waveform_two: WaveformTwo::Ring,
        mixer_one: 0.7,
        mixer_two: 0.75,
        volume: 0.75,
        pitch_mg_depth: 0.33,
        pitch_eg_depth: 0.4,
        esp_gain: 0.55,
        esp_low_cut: 0.83,
        esp_high_cut: 1.0,
        ..Panel::default()
    };
    p.eg2.sustain = 1.0;
    p.high_pass.cutoff = 0.47;
    p.low_pass.cutoff = 0.67;
    p.high_pass.peak = 1.0;
    p.low_pass.peak = 1.0;
    p.high_pass.eg_depth = 0.13;
    p.low_pass.eg_depth = 0.2;
    let mut patch = PatchMatrix::new();
    for (source, target) in [
        ("esp_bpf", "total"),
        ("esp_amp", "freq"),
        ("esp_env", "hp_cv"),
        ("esp_bpf", "lp_cv"),
        ("mg_tri", "pwm_in"),
    ] {
        assert!(patch.connect_ids(source, target));
    }
    println!("hz,case,frames,run,wall_ns_per_sample,cpu_ns_per_sample,worst_us,switches,energy");
    for rate in [44_100.0, 48_000.0] {
        let input: Vec<_> = (0..WARM + CONTINUOUS)
            .map(|i| {
                let t = TAU * i as f64 / rate;
                0.21 * (997.0 * t).sin() + 0.035 * (2411.0 * t).sin()
            })
            .collect();
        let mut template = Voice::new(&p, &DEFAULT, rate)?;
        template.enable_rev2()?;
        let mut esp = Esp::new(&p, &DEFAULT, rate)?;
        for &x in &input[..WARM] {
            esp.step(x);
        }
        for (name, quality, ultra, rev2, fm) in [
            ("ESP", VoiceQuality::Hi, false, false, true),
            ("LO", VoiceQuality::Lo, false, false, true),
            ("HI", VoiceQuality::Hi, false, false, true),
            ("ULTRA", VoiceQuality::Hi, true, false, true),
            ("OTA", VoiceQuality::Hi, false, true, true),
            ("SelfHI", VoiceQuality::Hi, false, false, false),
            ("SelfULTRA", VoiceQuality::Hi, true, false, false),
        ] {
            let mut voice = template.clone();
            voice.set_quality(quality);
            voice.set_ultra(ultra);
            voice.set_switches(fm, fm, rev2);
            if fm {
                voice.set_patch(patch);
            } else {
                let mut muted = p;
                muted.mixer_one = 0.0;
                muted.mixer_two = 0.0;
                voice.set_panel_realtime(&muted)?;
            }
            voice.note_on(55);
            for &x in &input[..WARM] {
                voice.step_with_ext(if fm { x } else { 0.0 })?;
            }
            for frames in [0, 64, 128, 256, 512] {
                for run in 1..=3 {
                    let signal = &input[WARM..];
                    if name == "ESP" {
                        let mut e = esp.clone();
                        measure(name, rate, run, frames, signal, |x| {
                            black_box(e.step(x)).bpf_out
                        });
                    } else {
                        let mut v = voice.clone();
                        measure(name, rate, run, frames, signal, |x| {
                            v.step_with_ext(if fm { x } else { 0.0 })
                                .expect("voice step")
                        });
                        assert_eq!(v.counters().total_caps(), 0, "{name}");
                    }
                }
            }
        }
    }
    Ok(())
}
