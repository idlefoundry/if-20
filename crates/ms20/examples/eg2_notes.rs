//! EG2 on plugin-kit's engine under a pattern of notes, as `ms20-lab`'s `eg2_times` plays
//! ngspice's: the isolated EG2 bench (`filters::deck` of EG2, drawing and factory trims), its
//! trigger low while a key is held with 10 us edges, stepped at RATE Hz (a sample with an edge in
//! sub-steps) to STOP seconds, writing `time v(eg2_vca) v(eg2_reverse) v(trigger)` every sample.
//! Prints the stepper's counters and the stepping's wall time.
//!
//!     cargo run -p ms20 --release --example eg2_notes -- [--live] HOLD ATTACK DECAY SUSTAIN RELEASE NOTES STOP OUT.csv [RATE]
//!
//! HOLD to RELEASE are the pots' electrical fractions; NOTES "on:off,on:off,..." in seconds. RATE
//! defaults to 48 kHz. `--live`: the kit's live engine instead of the full stepper, with
//! `MS20_LIVE_BLOCKS` Newton by blocks and `MS20_LIVE_RETRY` a failed sample taken again in
//! `MS20_RETRY_SUB` sub-steps (16). `MS20_CAPPED` prints each capped sample's time,
//! `MS20_BLOCKS` each 256-sample block slower than 20 ms. `MS20_STILL=pads`: the CMOS chips' pad and
//! input-protection diodes held at their operating point's linearisation in the live engine (not
//! moving, out of Newton; D107). `MS20_ACTIVITY`: the full stepper's largest nonlinear remainder
//! of each device over the run, printed at its end.

use ms20::adapt;
use ms20_circuit::circuit::{self, Build};
use ms20_circuit::part::Section;
use ms20_circuit::{Panel, Trims};
use plugin_kit_circuit::dc::{Init, operating_point_with};
use plugin_kit_circuit::live::Live;
use plugin_kit_circuit::net::Net;
use plugin_kit_circuit::run::Stepper;
use plugin_kit_circuit::ss::{Modal, System};
use std::io::Write;

/// The trigger's edges, s, as `eg2_times` writes them.
const EDGE: f64 = 10e-6;
/// Sub-steps in a sample with an edge.
const SUB: usize = 16;

fn main() -> Result<(), String> {
    let mut a: Vec<String> = std::env::args().skip(1).collect();
    // `--live`: the live engine (`plugin_kit_circuit::live`) instead of the full stepper.
    let live = a.first().is_some_and(|x| x == "--live");
    if live {
        a.remove(0);
    }
    if a.len() != 8 && a.len() != 9 {
        return Err(
            "usage: eg2_notes HOLD ATTACK DECAY SUSTAIN RELEASE NOTES STOP OUT.csv [RATE]".into(),
        );
    }
    let num = |s: &str| -> Result<f64, String> {
        s.parse::<f64>()
            .ok()
            .filter(|v| v.is_finite())
            .ok_or_else(|| format!("not a number: {s}"))
    };
    let mut panel = Panel::default();
    panel.eg2.hold = num(&a[0])?;
    panel.eg2.attack = num(&a[1])?;
    panel.eg2.decay = num(&a[2])?;
    panel.eg2.sustain = num(&a[3])?;
    panel.eg2.release = num(&a[4])?;
    let mut notes = Vec::new();
    for pair in a[5].split(',') {
        let (on, off) = pair
            .split_once(':')
            .ok_or_else(|| format!("not on:off: {pair}"))?;
        notes.push((num(on)?, num(off)?));
    }
    let stop = num(&a[6])?;
    let rate = if a.len() == 9 { num(&a[8])? } else { 48_000.0 };
    // The trigger's PWL, as `eg2_times` writes it: 5 V, down at each on, up at each off.
    let mut knots = vec![(0.0, 5.0)];
    for &(on, off) in &notes {
        knots.extend([(on, 5.0), (on + EDGE, 0.0), (off, 0.0), (off + EDGE, 5.0)]);
    }
    let trigger = |t: f64| -> f64 {
        let k = knots.partition_point(|k| k.0 <= t);
        if k >= knots.len() {
            return knots[knots.len() - 1].1;
        }
        let ((t0, v0), (t1, v1)) = (knots[k - 1], knots[k]);
        v0 + (v1 - v0) * (t - t0) / (t1 - t0)
    };

    let sections = [Section::Eg2];
    let trims = Trims::default();
    let deck = ms20_lab::filters::deck(&sections, false, &panel, &trims)?;
    let typed = circuit::parts_with(&sections, &panel, &trims, Build::DRAWING)?;
    let mut parts = adapt::parts(&typed)?;
    let mut inputs = Vec::new();
    for line in deck.lines().filter(|l| l.contains("_fixture_")) {
        let w: Vec<&str> = line.splitn(4, ' ').collect();
        if w[0] != "v_fixture_gate" {
            return Err(format!("a fixture this bench does not model: {line}"));
        }
        inputs.push(adapt::drive(&mut parts, w[1]));
    }
    if inputs.len() != 1 {
        return Err("the bench's trigger is missing".into());
    }
    let names: Vec<&str> = inputs.iter().map(String::as_str).collect();
    let net = Net::build(&parts, &adapt::opts(&names), &adapt::circuit());
    let u0 = [1.0, trigger(0.0)];
    let op = operating_point_with(&net, &u0, Init::Junctions)?;
    let probes = ["eg2_vca", "eg2_reverse"];
    let sys = System::new(&net, &op, &u0, &probes);
    let h = 1.0 / rate;
    let modal = Modal::new(&sys);
    // (A sample taken again, `Live::set_retry`, in the edge rate's sub-steps.)
    let retry_sub: usize = std::env::var("MS20_RETRY_SUB")
        .ok()
        .and_then(|x| x.parse().ok())
        .unwrap_or(SUB);
    // A CMOS chip's pad or protection diode: `D<port>hi` or `D<port>lo` of its expansion.
    let pad = |r: &str| {
        r.rsplit_once('.')
            .is_some_and(|(_, d)| d.starts_with('D') && (d.ends_with("hi") || d.ends_with("lo")))
    };
    let still_pads = std::env::var("MS20_STILL").is_ok_and(|v| v == "pads");
    let moving: Vec<bool> = sys
        .slots
        .iter()
        .map(|s| !(still_pads && pad(&s.refdes)))
        .collect();
    if still_pads {
        eprintln!(
            "held still: {} pad and protection diodes of {} devices",
            moving.iter().filter(|m| !**m).count(),
            moving.len()
        );
    }
    let mut l = live.then(|| {
        let none = vec![false; sys.slots.len()];
        Live::with_levels(
            &sys,
            &modal,
            h,
            (SUB, SUB, SUB, retry_sub),
            &moving,
            &none,
            &none,
            &[1],
        )
    });
    if let Some(l) = l.as_mut()
        && std::env::var_os("MS20_LIVE_BLOCKS").is_some()
    {
        l.set_blocks(true);
    }
    if let Some(l) = l.as_mut()
        && std::env::var_os("MS20_LIVE_RETRY").is_some()
    {
        l.set_retry(true);
    }

    let mut s = Stepper::with_sub(&sys, modal, h, SUB);
    if std::env::var_os("MS20_ACTIVITY").is_some() {
        s.activity = Some(vec![0.0; sys.slots.len()]);
    }
    let ny = s.y.len();

    let n = (stop * rate).round() as usize;
    let mut out = String::with_capacity(n * 64);
    let started = std::time::Instant::now();
    let mut worst_block = 0.0f64;
    let mut block = std::time::Instant::now();
    for k in 1..=n {
        let (t0, t) = ((k - 1) as f64 * h, k as f64 * h);
        let edge = knots.iter().any(|kn| kn.0 > t0 && kn.0 <= t);
        let capped_before = l.as_ref().map_or(s.counters.capped, |l| l.counters.capped);
        let y = if let Some(l) = l.as_mut() {
            if edge {
                for j in 1..=SUB {
                    l.step_sub(&[1.0, trigger(t0 + j as f64 / SUB as f64 * h)]);
                }
            } else {
                l.step(&[1.0, trigger(t)]);
            }
            l.end_sample();
            [l.y[l.probe_at(0)], l.y[l.probe_at(1)]]
        } else {
            if edge {
                s.step_fine(|f, u| {
                    u[0] = 1.0;
                    u[1] = trigger(t0 + f * h);
                });
            } else {
                s.step(&[1.0, trigger(t)]);
            }
            [s.y[ny - 2], s.y[ny - 1]]
        };
        let capped_now = l.as_ref().map_or(s.counters.capped, |l| l.counters.capped);
        if capped_now > capped_before && std::env::var_os("MS20_CAPPED").is_some() {
            eprintln!(
                "capped at {t:.6} s (edge {edge}): {}",
                capped_now - capped_before
            );
        }
        out.push_str(&format!(
            "{t:.12e} {:.9e} {:.9e} {:.9e}\n",
            y[0],
            y[1],
            trigger(t)
        ));
        if k % 256 == 0 {
            let b = block.elapsed().as_secs_f64();
            if std::env::var_os("MS20_BLOCKS").is_some() && b > 0.02 {
                eprintln!("block ending {t:.4} s: {:.1} ms", b * 1e3);
            }
            worst_block = worst_block.max(b);
            block = std::time::Instant::now();
        }
    }
    let wall = started.elapsed().as_secs_f64();
    if let Some(act) = &s.activity {
        let names = s.device_names();
        let mut order: Vec<usize> = (0..act.len()).collect();
        order.sort_by(|&i, &j| act[j].total_cmp(&act[i]));
        for i in order {
            eprintln!(
                "activity {:.3e} A {}{}",
                act[i],
                names[i],
                if pad(&sys.slots[i].refdes) {
                    " (pad)"
                } else {
                    ""
                }
            );
        }
    }
    if let Some(l) = &l {
        s.counters = l.counters.clone();
        s.y.clone_from(&l.y);
        eprintln!(
            "live: {}, {} factorisations, blocks {:?}",
            l.shape(),
            l.factorisations,
            l.block_sizes()
        );
        eprintln!("live parts, s: {:.3?}", plugin_kit_circuit::live::prof());
    }
    if s.y.iter().any(|v| !v.is_finite()) {
        return Err("a non-finite output".into());
    }
    std::fs::File::create(&a[7])
        .and_then(|mut f| f.write_all(out.as_bytes()))
        .map_err(|e| format!("{}: {e}", a[7]))?;
    let c = &s.counters;
    eprintln!(
        "{} nodes, {} devices; {} steps at {rate} Hz, {:.3} Newton iterations a step, {} capped, {} resteps; {wall:.3} s of stepping, {:.3} us a sample, worst 256-sample block {:.3} ms",
        net.n(),
        net.elems.len(),
        c.steps,
        c.iterations as f64 / c.steps.max(1) as f64,
        c.capped,
        c.resteps,
        wall / n as f64 * 1e6,
        worst_block * 1e3
    );
    if c.capped > 0 {
        return Err(format!("{} steps stopped at their iteration cap", c.capped));
    }
    Ok(())
}
