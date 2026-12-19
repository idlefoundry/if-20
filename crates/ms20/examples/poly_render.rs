//! Serial DSP cost and exact output for independent voices (no device or worker pool).
//! Build this example in both trees and feed each process the same sequence of
//! "rate voices mode blocks" lines (0 HI, 1 HI patched, 2 LO, 3 HI REV 2).
//! Use "matrix FILE" for little-endian sample bits. Run at the workspace root.
use ms20::calibration::Calibration;
use ms20::hi::patchbay::{InJack, OutJack, PatchMatrix};
use ms20::hi::rev1::{Controls, Rev1};
use ms20::{Voice, VoiceQuality};
use ms20_circuit::Panel;
use std::{
    hint::black_box,
    io::{self, BufRead, Write},
    time::Instant,
};

const NOTES: [u8; 8] = [40, 47, 52, 55, 59, 62, 67, 71];

fn panel() -> Panel {
    let mut p = Panel::default();
    p.eg2.attack = 0.02;
    p.eg2.decay = 0.15;
    p.eg2.sustain = 0.65;
    p.eg2.release = 0.1;
    p.eg1.attack = 0.05;
    p.mg_rate = 0.6;
    p.pitch_mg_depth = 0.3;
    p.pitch_eg_depth = 0.25;
    p.portamento = 0.2;
    p.high_pass.cutoff = 0.37;
    p.low_pass.cutoff = 0.68;
    for f in [&mut p.high_pass, &mut p.low_pass] {
        f.peak = 0.9;
        f.modulation_depth = 0.4;
        f.eg_depth = 0.5;
    }
    p
}

fn patch() -> PatchMatrix {
    let mut cables = PatchMatrix::new();
    cables.connect(OutJack::MgTri, InJack::LpCv);
    cables.connect(OutJack::Eg1Out, InJack::HpCv);
    cables.connect(OutJack::Wheel, InJack::Total);
    cables
}

fn bank(rate: usize, count: usize) -> Result<Vec<Voice>, String> {
    let cal = Calibration::REFERENCE_2026_11_23;
    (0..count)
        .map(|i| {
            let mut v = Voice::new_poly(&panel(), &cal, rate as f64)?;
            v.reseed_noise(100 + i as u64);
            Ok(v)
        })
        .collect()
}

fn bench([rate, count, route, blocks]: [usize; 4]) -> Result<(), String> {
    assert!((1..=NOTES.len()).contains(&count) && route <= 3 && blocks > 0);
    let mut voices = bank(rate, count)?;
    for (v, note) in voices.iter_mut().zip(NOTES) {
        if route == 1 {
            v.set_patch(patch());
        }
        if route == 2 {
            v.set_quality(VoiceQuality::Lo);
        }
        if route == 3 {
            v.set_filter_type(true);
        }
        v.note_on(note);
    }
    let mut buf = [0.0; 128];
    let mut render = || -> Result<(), String> {
        for v in &mut voices {
            v.process_block(&mut buf)?;
            black_box(&buf);
        }
        Ok(())
    };
    for _ in 0..16 {
        render()?;
    }
    let start = Instant::now();
    for _ in 0..blocks {
        render()?;
    }
    let ns = start.elapsed().as_nanos();
    assert!(buf.iter().any(|x| x.abs() > 0.0));
    assert!(voices.iter().all(|v| v.counters().total_caps() == 0));
    println!("{ns} {}", buf.last().expect("nonempty").to_bits());
    Ok(())
}

// Walk one continuous history per case. Changes are deliberately made with
// filters ringing and with the oscillators still running behind a closed VCA.
fn change(v: &mut Voice, key: u8, i: usize, stage: usize) -> Result<(), String> {
    let mut p = *v.panel();
    match stage {
        0 => return Ok(()), // unstruck
        1 => v.note_on(key),
        2 => {
            v.set_voice_detune_cents(i as f64 * 1.5);
            v.note_on(60); // legato glide into unison
        }
        3 => {
            v.set_midi_controllers(-1.25, 0.7);
            v.set_patch(patch());
            v.set_drive_db(12.0);
        }
        4 => {
            p.high_pass.peak = 1.0;
            p.low_pass.peak = 0.0;
            p.mixer_one = 0.0;
            p.mixer_two = 0.0;
        }
        5 => {
            p.high_pass.peak = 0.0;
            p.low_pass.peak = 1.0;
        }
        6 => {
            p.high_pass.peak = 1.0;
            p.high_pass.cutoff = 1.0;
            p.low_pass.cutoff = 0.0;
            v.set_ultra(true);
        }
        7 => {
            p = panel();
            let mut cables = patch();
            cables.connect(OutJack::EspBpf, InJack::ExtIn);
            cables.connect(OutJack::EspEnv, InJack::LpCv);
            v.set_patch(cables);
        }
        8 => {
            v.set_patch(PatchMatrix::new());
            let mut inputs = [0.0; InJack::COUNT];
            inputs[InJack::ExtIn as usize] = -0.35;
            v.set_external_inputs(1 << InJack::ExtIn as u8, inputs);
            v.set_ultra(false);
            v.set_switches(true, true, true);
        }
        9 => {
            v.set_external_inputs(0, [0.0; InJack::COUNT]);
            v.set_quality(VoiceQuality::Lo);
            p.volume = 0.0;
        }
        10 => {
            v.set_switches(false, false, false);
            p.volume = 0.8;
            v.note_off();
        }
        11 => {
            v.reset_for_note(true);
            v.note_on(key);
            v.set_quality(VoiceQuality::Hi);
        }
        _ => unreachable!(),
    }
    v.set_panel_realtime(&p)
}

fn matrix(out: &mut impl Write) -> Result<(), Box<dyn std::error::Error>> {
    let mut emit = |x: f64| {
        assert!(x.is_finite());
        out.write_all(&x.to_bits().to_le_bytes())
    };
    for rate in [44100, 48000, 96000] {
        // Excite one resonant section, then verify the last tenth of a second
        // is still oscillating without input. Emit both filters and the VCA.
        for hp in [true, false] {
            let mut p = Panel::default();
            p.high_pass.cutoff = if hp { 0.6 } else { 0.0 };
            p.low_pass.cutoff = if hp { 1.0 } else { 0.6 };
            if hp {
                p.high_pass.peak = 1.0;
            } else {
                p.low_pass.peak = 1.0;
            }
            let mut filter = Rev1::new(rate as f64, &p, Controls::default())?;
            let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
            for n in 0..rate / 2 {
                let y = filter.step(if n == rate / 1000 { 0.01 } else { 0.0 });
                for x in y {
                    emit(x)?;
                }
                if n >= rate * 2 / 5 {
                    let x = y[usize::from(!hp)];
                    lo = lo.min(x);
                    hi = hi.max(x);
                }
            }
            assert!(hi - lo > 1e-3, "no oscillation at {rate} Hz, HP={hp}");
        }
        let mut cold = Voice::new(&panel(), &Calibration::REFERENCE_2026_11_23, rate as f64)?;
        for _ in 0..513 {
            emit(cold.step()?)?;
        }
        for count in [1, 4, 8] {
            for len in [1, 7, 64, 128, 129, 513] {
                let mut voices = bank(rate, count)?;
                let mut buf = vec![0.0; len];
                let mut mix = vec![0.0; len];
                for stage in 0..12 {
                    for (i, v) in voices.iter_mut().enumerate() {
                        change(v, NOTES[i], i, stage)?;
                    }
                    for block in 0..1024_usize.div_ceil(len) {
                        mix.fill(0.0);
                        for v in &mut voices {
                            if stage == 7 {
                                for (j, x) in buf.iter_mut().enumerate() {
                                    *x =
                                        v.step_with_ext(((block * len + j) as f64 * 0.037).sin())?;
                                }
                            } else {
                                v.process_block(&mut buf)?;
                            }
                            for (&x, m) in buf.iter().zip(&mut mix) {
                                emit(x)?;
                                *m += x;
                            }
                        }
                        for &x in &mix {
                            emit(x)?;
                        }
                    }
                }
            }
        }
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let tables = std::fs::read("crates/if20-plugin/assets/ref_2026_11_23.bin")?;
    ms20::hi::precomputed::install(&tables)?;
    for line in io::stdin().lock().lines() {
        let line = line?;
        if let Some(path) = line.strip_prefix("matrix ") {
            let mut out = io::BufWriter::new(std::fs::File::create(path)?);
            matrix(&mut out)?;
            out.flush()?;
            continue;
        }
        let args: Vec<usize> = line
            .split_whitespace()
            .map(|n| n.parse().expect("number"))
            .collect();
        bench(args.try_into().expect("rate voices mode blocks"))?;
        io::stdout().flush()?;
    }
    Ok(())
}
