//! The cost of the gate network on the audio grid (`hi::rt_net`, as `glide_check` builds it), a
//! sample, at 48 kHz: J23 held off, then a glide from key 12's to key 24's buffer voltage with Q13
//! released (its base at -6.13 V, as after the hold), at `glide_cost POSITION` (diagnostic,
//! unpaced and outside the timing lock).
use ms20::hi::{rt_net::RtNet, vco_prep::Net};
use ms20_circuit::{Panel, circuit, devices as md, part::Section};
use std::time::Instant;

const PARTS: &[&str] = &[
    "R30", "VR10", "R31", "C7", "J23", "C6", "Q13", "R133", "R134", "R132",
];

fn main() -> Result<(), String> {
    let cal = ms20::calibration::from_env()?;
    let position: f64 = std::env::args()
        .nth(1)
        .ok_or("POSITION")?
        .parse()
        .map_err(|_| "POSITION")?;
    let panel = Panel {
        portamento: position,
        ..Panel::default()
    };
    let parts: Vec<_> = circuit::section_with(Section::Keyboard, &panel, &cal.trims, cal.build)?
        .into_iter()
        .filter(|p| PARTS.contains(&p.refdes.as_str()))
        .collect();
    let mut net = Net::of_parts(Section::Keyboard, &parts)?;
    net.fix("keyboard_key_buffer", 2.0957)?;
    net.fix("keyboard_key_hold_base", -5.30)?;
    net.inject("keyboard_key_storage", md::CA3140_NULL.opamp.ib)?;
    let kb = net.index("keyboard_key_buffer").ok_or("buffer")?;
    let kh = net.index("keyboard_key_hold_base").ok_or("base")?;
    let ks = net.index("keyboard_key_storage").ok_or("storage")?;
    println!("{} nodes", net.nodes());
    let mut rt = RtNet::new(net, 48_000.0)?;
    let n = 48_000usize;
    for (label, buffer, base) in [("held", 2.0957, -5.30), ("gliding", 4.1945, -6.1311)] {
        rt.set(kb, buffer);
        rt.set(kh, base);
        let before = rt.stats;
        let start = Instant::now();
        for _ in 0..n {
            rt.step();
        }
        let us = start.elapsed().as_secs_f64() * 1e6 / n as f64;
        let s = rt.stats;
        println!(
            "{label}: {us:.3} us a sample, {:.2} Newton iterations a sample, {} split, {} failed, C6 {:.4} V",
            (s.newton - before.newton) as f64 / n as f64,
            s.split - before.split,
            s.failed - before.failed,
            rt.v(ks)
        );
    }
    Ok(())
}
