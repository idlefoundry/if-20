//! Per-block HI step cost (µs/sample at 48 kHz) of the parts `hi::voice::Voice` steps, with a
//! note held, so the LO path's budget can be spent where it matters.
#![allow(
    clippy::unwrap_used,
    clippy::needless_range_loop,
    clippy::field_reassign_with_default,
    clippy::too_many_arguments
)]
use ms20::calibration::Calibration;
use ms20::hi::{
    eg1::Eg1,
    eg2_events::Envelope,
    mg::{self, Mg},
    mixer::Mixer,
    noise::{self, Noise},
    pitch::PitchPath,
    rev1,
    trigger::Trigger,
};
use ms20_circuit::Panel;
use std::{hint::black_box, time::Instant};

const N: usize = 96_000;

fn time(label: &str, mut f: impl FnMut(usize)) {
    for i in 0..2_000 {
        f(i);
    }
    let t = Instant::now();
    for i in 0..N {
        f(i);
    }
    println!(
        "{label:<28} {:.3} us/sample",
        t.elapsed().as_secs_f64() * 1e6 / N as f64
    );
}

fn main() -> Result<(), String> {
    let cal = Calibration::REFERENCE_2026_11_23;
    let rate = 48_000.0;
    let dt = 1.0 / rate;
    let mut p = Panel::default();
    p.high_pass.cutoff = 0.1;
    p.low_pass.cutoff = 0.7;
    p.low_pass.peak = 0.5;
    p.eg2.sustain = 0.6;
    p.volume = 0.7;
    p.pitch_mg_depth = 0.2;
    let mut trig = Trigger::new(&p, &cal, rate, 1e6)?;
    let mut trig_v = vec![0.0; N + 2000];
    for v in trig_v.iter_mut() {
        *v = trig.tick(true);
    }
    let mut trig2 = Trigger::new(&p, &cal, rate, 1e6)?;
    time("trigger.tick", |_| {
        black_box(trig2.tick(true));
    });
    let mut eg1 = Eg1::new(&p, &cal, rate)?;
    eg1.rest()?;
    let mut prev = 5.09;
    time("eg1.advance", |i| {
        let t = trig_v[i % trig_v.len()];
        black_box(eg1.advance(prev, t, dt).ok());
        prev = t;
    });
    let mut eg2 = Envelope::new(&p, &cal.trims, cal.build, rate)?;
    let mut prev = 5.09;
    time("eg2.advance", |i| {
        let t = trig_v[i % trig_v.len()];
        black_box(eg2.advance(prev, t, dt).ok());
        prev = t;
    });
    let mut mgb = Mg::new(&p, &cal, rate)?;
    time("mg.step", |_| {
        black_box(mgb.step());
    });
    let mut eg1b = Eg1::new(&p, &cal, rate)?;
    eg1b.rest()?;
    let r = eg1b.output_nodes().vco.r;
    let mut pitch = PitchPath::for_voice(&p, &cal, rate, mg::TRIANGLE_SOURCE, r)?
        .with_shapers(&p, &cal, rate)?;
    pitch.midi_note(60);
    let mut mgc = Mg::new(&p, &cal, rate)?;
    time("pitch.tick_outputs_mod", |_| {
        let m = mgc.step();
        black_box(pitch.tick_outputs_mod(m.triangle, 0.0));
    });
    let mut nz = Noise::new(&cal, rate, noise::Source::White)?;
    nz.start();
    time("noise.step", |_| {
        black_box(nz.step());
    });
    let mut mx = Mixer::new(&cal, &p, rate)?;
    time("mixer.step", |i| {
        black_box(mx.step((i as f64 * 0.01).sin(), 0.0));
    });
    let controls = rev1::Controls {
        eg2_vcf: 0.0,
        to_vcf: 0.0,
        eg2_vca: 5.0,
    };
    let mut f1 = rev1::Path::on(
        cal,
        rev1::Read::SignalOut,
        rate,
        rev1::Rate::Hi,
        &p,
        controls,
        rev1::Options::DEFAULT,
    )?;
    f1.enable_realtime_pots(&p)?;
    time("rev1.process", |i| {
        let _ = f1.set_controls(controls);
        black_box(f1.process(((i % 200) as f64 / 100.0 - 1.0) * 2.0));
    });
    let mut sh = ms20::hi::aux::SampleHold::new(&cal, rate)?;
    let mut ph = 0.0f64;
    time("sh.step", |i| {
        ph += 5.0 / rate;
        black_box(sh.step(
            (i as f64 * 0.37).sin(),
            if ph.fract() < 0.5 { 5.0 } else { -5.0 },
        ));
    });
    let mut mv = ms20::hi::aux::ModulationVca::new(&cal, rate)?;
    time("mvca.step", |i| {
        black_box(mv.step(0.0, 2.0 + (i as f64 * 0.001).sin()));
    });
    let mut esp = ms20::hi::esp::Esp::new(&p, &cal, rate)?;
    time("esp.step (0 in)", |_| {
        black_box(esp.step(0.0));
    });
    Ok(())
}
