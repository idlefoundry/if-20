//! Linux. Pin this release example to one CPU under the exclusive timing lock.
//! Interleave revisions outside the executable. Each run clones the same warm
//! voice. Report thread CPU time, including the audio-rate voltage updates.

use ms20::{
    Voice, VoiceQuality,
    calibration::DEFAULT,
    hi::{patchbay::InJack, precomputed},
};
use ms20_circuit::Panel;
use std::hint::black_box;

#[path = "support/eg2_audit.rs"]
mod audit;

#[global_allocator]
static ALLOCATOR: audit::Allocator = audit::Allocator;

fn main() -> Result<(), String> {
    let tables = include_bytes!("../../if20-plugin/assets/ref_2026_11_23.bin");
    assert_eq!(precomputed::install(tables)?, DEFAULT);
    let mut p = Panel {
        mixer_one: 0.7,
        mixer_two: 0.5,
        volume: 0.6,
        ..Panel::default()
    };
    p.low_pass.cutoff = 0.72;
    p.low_pass.peak = 0.67;
    p.eg2.sustain = 1.0;
    let mut volts = [0.0; InJack::COUNT];
    println!("rate,quality,patched,run,ns_per_sample,energy,switches");
    for rate in [44100., 48000., 96000., 192000.] {
        let src: Vec<_> = (0..32768)
            .map(|i| 0.1 * (std::f64::consts::TAU * 997. * f64::from(i) / rate).sin())
            .collect();
        let template = Voice::new_poly(&p, &DEFAULT, rate)?;
        for quality in [VoiceQuality::Hi, VoiceQuality::Lo] {
            for patched in [false, true] {
                let mut warm = template.clone();
                warm.set_quality(quality);
                warm.note_on(57);
                let mut render = |v: &mut Voice, xs: &[f64]| -> Result<f64, String> {
                    let mut energy = 0.0;
                    for &x in xs {
                        if patched {
                            volts[InJack::ExtIn as usize] = x;
                            v.set_external_inputs(1 << InJack::ExtIn as u8, volts);
                        }
                        let y = v.step()?;
                        energy += y * y;
                    }
                    Ok(black_box(energy))
                };
                render(&mut warm, &src[..4096])?;
                for run in 0..7 {
                    let mut v = warm.clone();
                    let a = audit::stamp();
                    let e = render(&mut v, &src)?;
                    let b = audit::stamp();
                    assert!(e.is_finite() && e > 0.0);
                    assert_eq!(a.allocations, b.allocations);
                    assert_eq!(v.counters().total_caps(), 0);
                    let ns = (b.ns - a.ns) as f64 / src.len() as f64;
                    println!(
                        "{rate},{quality:?},{patched},{run},{ns:.3},{e:.9},{}",
                        b.switches - a.switches
                    );
                }
            }
        }
    }
    Ok(())
}
