//! Probe: HI waveform levels and periods (for LO oscillator calibration).
#![allow(
    clippy::unwrap_used,
    clippy::needless_range_loop,
    clippy::field_reassign_with_default,
    clippy::too_many_arguments
)]
use ms20::calibration::Calibration;
use ms20::hi::{eg1::Eg1, mg, pitch::PitchPath};
use ms20_circuit::{Panel, panel::WaveformTwo};

fn main() -> Result<(), String> {
    let cal = Calibration::REFERENCE_2026_11_23;
    let rate = 48_000.0;
    for (note, pw, w2) in [
        (36u8, 0.0, WaveformTwo::Saw),
        (60, 0.0, WaveformTwo::Pulse),
        (60, 0.5, WaveformTwo::Square),
        (84, 1.0, WaveformTwo::Saw),
    ] {
        let mut p = Panel::default();
        p.pulse_width = pw;
        p.waveform_two = w2;
        let mut eg1 = Eg1::new(&p, &cal, rate)?;
        eg1.rest()?;
        let r = eg1.output_nodes().vco.r;
        let mut pitch = PitchPath::for_voice(&p, &cal, rate, mg::TRIANGLE_SOURCE, r)?
            .with_shapers(&p, &cal, rate)?;
        let v = pitch.keys().midi_voltage(note);
        pitch.hold_at(v);
        let n = 48_000;
        let mut mm = [[f64::INFINITY, f64::NEG_INFINITY]; 6];
        let mut sums = [0.0; 6];
        let mut hi_frac = [0usize; 2];
        let mut first: Vec<(usize, f64)> = Vec::new();
        for k in 0..n {
            let (o, _) = pitch.tick_outputs_mod(0.0, 0.0);
            if k < 4000 {
                continue;
            }
            let v = [
                o[0].saw,
                o[0].triangle,
                o[0].pulse,
                o[1].saw,
                o[1].pulse,
                o[0].buffer,
            ];
            for j in 0..6 {
                mm[j][0] = mm[j][0].min(v[j]);
                mm[j][1] = mm[j][1].max(v[j]);
                sums[j] += v[j];
            }
            if o[0].pulse > 0.5 * (mm[2][0] + mm[2][1]) {
                hi_frac[0] += 1;
            }
            if o[1].pulse > 0.5 * (mm[4][0] + mm[4][1]) {
                hi_frac[1] += 1;
            }
            if k < 4000 + 200 {
                first.push((k, o[0].saw));
            }
        }
        let cur = pitch.currents();
        let per = [
            pitch.core(0).map().period(cur[0]),
            pitch.core(1).map().period(cur[1]),
        ];
        println!(
            "note {note} pw {pw} w2 {w2:?}: currents {:?} map freq {:.3} {:.3} Hz",
            cur,
            1.0 / per[0],
            1.0 / per[1]
        );
        let names = ["saw1", "tri1", "pulse1", "saw2", "pulse2", "buf1"];
        for j in 0..6 {
            println!(
                "  {:<7} min {:+.4} max {:+.4} mean {:+.4}",
                names[j],
                mm[j][0],
                mm[j][1],
                sums[j] / (n - 4000) as f64
            );
        }
        println!(
            "  pulse duty {:.4} {:.4}",
            hi_frac[0] as f64 / (n - 4000) as f64,
            hi_frac[1] as f64 / (n - 4000) as f64
        );
        let s: Vec<String> = first
            .iter()
            .step_by(8)
            .map(|(_, v)| format!("{v:+.2}"))
            .collect();
        println!("  saw1 trace {}", s.join(" "));
    }
    Ok(())
}
