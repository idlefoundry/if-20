//! The filters and the VCA on plugin-kit's engine, driven as `ms20-lab`'s `filter_drive` drives
//! ngspice's: the same bench (`filters::deck_with` of the high-pass, low-pass and VCA, VOLUME 1,
//! the bench's fixtures at their values), its high-pass input the repeating period of PERIOD.txt
//! times SCALE, stepped at RATE Hz to STOP seconds, writing `time v(mixed) v(lp_out)
//! v(signal_output)` from STOP - 0.2 s as `filter_drive`'s transient writes them. Prints the
//! stepper's counters and the stepping's wall time.
//!
//!     cargo run -p ms20 --release --example filters_drive -- [--live] [--reference|--rev2-reference] HP_CUTOFF HP_PEAK LP_CUTOFF LP_PEAK PERIOD.txt SCALE STOP OUT.csv [RATE]
//!
//! Without a flag the drawing at factory trims; `--reference` D87's calibrated REV 1 filters,
//! `--rev2-reference` the KLM-307's (D95, D97). RATE defaults to 192 kHz. `--live`: the kit's live
//! engine instead of the full stepper (`MS20_LIVE_BLOCKS`: Newton by blocks); with the kit's
//! `prof` feature it prints the time in each of its parts. `MS20_LM13600=ota`: the LM13600
//! sections' amplifiers as the kit's transconductance device (D107). `MS20_STILL=A,B,...`: the
//! devices whose names (refdes and role) contain any of A, B, ... held at their operating point's
//! linearisation in the live engine (not moving). `MS20_ACTIVITY`: the full stepper's largest
//! nonlinear remainder of each device over the run, printed at its end.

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

fn main() -> Result<(), String> {
    let mut a: Vec<String> = std::env::args().skip(1).collect();
    // `--live`: the live engine (`plugin_kit_circuit::live`) instead of the full stepper.
    let live = a.first().is_some_and(|x| x == "--live");
    if live {
        a.remove(0);
    }
    let (build, trims) = match a.first().map(String::as_str) {
        Some("--reference") => (Build::REFERENCE_2026_11_06, Trims::REFERENCE_2026_11_06),
        Some("--rev2-reference") => (
            Build::REFERENCE_2026_11_06_REV2,
            Trims::REFERENCE_2026_11_06,
        ),
        _ => (Build::DRAWING, Trims::FACTORY),
    };
    if a.first().is_some_and(|x| x.starts_with("--")) {
        a.remove(0);
    }
    if a.len() != 8 && a.len() != 9 {
        return Err("usage: filters_drive [--reference|--rev2-reference] HP_CUTOFF HP_PEAK LP_CUTOFF LP_PEAK PERIOD.txt SCALE STOP OUT.csv [RATE]".into());
    }
    let num = |i: usize| -> Result<f64, String> {
        a[i].parse::<f64>()
            .ok()
            .filter(|v| v.is_finite())
            .ok_or_else(|| format!("not a number: {}", a[i]))
    };
    let mut panel = Panel::default();
    panel.high_pass.cutoff = num(0)?;
    panel.high_pass.peak = num(1)?;
    panel.low_pass.cutoff = num(2)?;
    panel.low_pass.peak = num(3)?;
    panel.volume = 1.0;
    let scale = num(5)?;
    let stop = num(6)?;
    let rate = if a.len() == 9 { num(8)? } else { 192_000.0 };
    if stop <= 0.25 || rate < 8_000.0 {
        return Err("STOP above 0.25 s and RATE from 8 kHz".into());
    }
    let text = std::fs::read_to_string(&a[4]).map_err(|e| format!("{}: {e}", a[4]))?;
    let mut knots: Vec<(f64, f64)> = Vec::new();
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let w: Vec<f64> = line
            .split_whitespace()
            .map(|x| {
                x.parse::<f64>()
                    .map_err(|_| format!("not a number: {line}"))
            })
            .collect::<Result<_, _>>()?;
        if w.len() != 2 {
            return Err(format!("not a time and a voltage: {line}"));
        }
        knots.push((w[0], w[1] * scale));
    }
    if knots.len() < 3 || knots[0].0 != 0.0 || knots.windows(2).any(|k| k[1].0 <= k[0].0) {
        return Err("the period needs three or more knots, the first at 0, times rising".into());
    }
    let period = knots[knots.len() - 1].0;
    // The PWL repeated (`r=0`): its value at t.
    let drive = |t: f64| -> f64 {
        let tp = t % period;
        let k = knots
            .partition_point(|k| k.0 <= tp)
            .clamp(1, knots.len() - 1);
        let ((t0, v0), (t1, v1)) = (knots[k - 1], knots[k]);
        v0 + (v1 - v0) * (tp - t0) / (t1 - t0)
    };

    let sections = [Section::HighPass, Section::LowPass, Section::VcaOutput];
    let deck = ms20_lab::filters::deck_with(&sections, false, &panel, &trims, build)?;
    // The bench's fixtures, each a source at its value; the high-pass input's is the drive.
    let typed = circuit::parts_with(&sections, &panel, &trims, build)?;
    // `MS20_LM13600=ota`: each LM13600 section's amplifier as the kit's transconductance device
    // (`adapt::LM13600_OTA`, D107) instead of its transistors.
    let lm13600 = match std::env::var("MS20_LM13600").as_deref() {
        Ok("ota") => adapt::Lm13600::Ota,
        _ => adapt::Lm13600::Transistors,
    };
    let mut parts = adapt::parts_with(&typed, lm13600)?;
    let mut inputs = Vec::new();
    let mut held = vec![1.0];
    let mut drive_input = None;
    for line in deck.lines().filter(|l| l.contains("_fixture_")) {
        let w: Vec<&str> = line.splitn(4, ' ').collect();
        if !w[0].starts_with("v_fixture_") || w[2] != "0" {
            return Err(format!("a fixture this bench does not model: {line}"));
        }
        if w[1] == "mixed" {
            drive_input = Some(held.len());
            held.push(drive(0.0));
        } else {
            held.push(
                w[3].parse()
                    .map_err(|_| format!("a fixture's value: {line}"))?,
            );
        }
        inputs.push(adapt::drive(&mut parts, w[1]));
    }
    let k_drive = drive_input.ok_or("the bench's high-pass input is missing")?;
    let names: Vec<&str> = inputs.iter().map(String::as_str).collect();
    let net = Net::build(&parts, &adapt::opts(&names), &adapt::circuit());
    let op = operating_point_with(&net, &held, Init::Junctions)?;
    // The drive's node is an input (or behind its link): written from the drive itself.
    let probes = ["lp_out", "signal_output"];
    let sys = System::new(&net, &op, &held, &probes);
    let modal = Modal::new(&sys);
    let h = 1.0 / rate;
    let still: Vec<String> = std::env::var("MS20_STILL")
        .map(|v| v.split(',').map(str::to_string).collect())
        .unwrap_or_default();
    let moving: Vec<bool> = sys
        .slots
        .iter()
        .map(|s| {
            let name = format!("{} {}", s.refdes, s.role);
            !still
                .iter()
                .any(|p| !p.is_empty() && name.contains(p.as_str()))
        })
        .collect();
    if !still.is_empty() {
        let names: Vec<String> = sys
            .slots
            .iter()
            .zip(&moving)
            .filter(|(_, m)| !**m)
            .map(|(s, _)| format!("{} {}", s.refdes, s.role).trim().to_string())
            .collect();
        eprintln!("held still: {}", names.join(", "));
    }
    let mut l = live.then(|| {
        Live::new(
            &sys,
            &modal,
            h,
            1,
            &moving,
            &(1..held.len()).collect::<Vec<_>>(),
        )
    });
    if let Some(l) = l.as_mut()
        && std::env::var_os("MS20_LIVE_BLOCKS").is_some()
    {
        l.set_blocks(true);
    }
    let mut s = Stepper::new(&sys, modal, h);
    if std::env::var_os("MS20_ACTIVITY").is_some() {
        s.activity = Some(vec![0.0; sys.slots.len()]);
    }
    let ny = s.y.len();

    let n = (stop * rate).round() as usize;
    let first = ((stop - 0.2) * rate).round() as usize;
    let mut out = String::with_capacity((n - first) * 64);
    let mut u = held.clone();
    let started = std::time::Instant::now();
    for k in 1..=n {
        let t = k as f64 * h;
        u[k_drive] = drive(t);
        let y = if let Some(l) = l.as_mut() {
            l.step(&u);
            [l.y[l.probe_at(0)], l.y[l.probe_at(1)]]
        } else {
            s.step(&u);
            [s.y[ny - 2], s.y[ny - 1]]
        };
        if k >= first {
            out.push_str(&format!(
                "{t:.12e} {:.9e} {:.9e} {:.9e}\n",
                u[k_drive], y[0], y[1]
            ));
        }
    }
    let wall = started.elapsed().as_secs_f64();
    if let Some(act) = &s.activity {
        let names = s.device_names();
        let mut order: Vec<usize> = (0..act.len()).collect();
        order.sort_by(|&i, &j| act[j].total_cmp(&act[i]));
        for i in order {
            eprintln!("activity {:.3e} A {}", act[i], names[i]);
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
        // The parts' seconds (zeros without the kit's `prof` feature): the free state, the
        // outputs' free part, the devices, Newton's solves, the pots, the state's end, the
        // probes, new Jacobians.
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
        "{} nodes, {} devices, {} inputs and ports; {} steps at {rate} Hz, {:.3} Newton iterations a step, {} capped; {wall:.3} s of stepping, {:.3} us a step",
        net.n(),
        net.elems.len(),
        sys.nw(),
        c.steps,
        c.iterations as f64 / c.steps.max(1) as f64,
        c.capped,
        wall / n as f64 * 1e6
    );
    if c.capped > 0 {
        return Err(format!("{} steps stopped at their iteration cap", c.capped));
    }
    Ok(())
}
