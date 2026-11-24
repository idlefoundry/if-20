//! The keyboard's CV path, hold logic and portamento solved offline at device level (the whole
//! keyboard section; both converters' ladders as resistors into their summing nodes): at rest
//! from zero for 1 s, key 12 from 1.000005 s for twelve time constants (50 ms at least), released,
//! key 24 half a millisecond later (`examples/portamento_deck.rs` writes ngspice's deck). Writes time,
//! `vco1_cv`, C6, J23's gate, IC13.a's output, Q13's base, the portamento feed and IC4.a's output
//! (diagnostic): `portamento_probe POSITION OUT`.
use ms20::hi::{
    keyboard_deck,
    vco_prep::{Net, Tolerance, Transient},
};
use ms20_circuit::{Panel, part::Section};
use std::io::Write;

fn main() -> Result<(), String> {
    let cal = ms20::calibration::from_env()?;
    let position: f64 = std::env::args()
        .nth(1)
        .ok_or("POSITION")?
        .parse()
        .map_err(|_| "POSITION")?;
    let out = std::env::args().nth(2).ok_or("OUT")?;
    let panel = Panel {
        portamento: position,
        ..Panel::default()
    };
    let (parts, ladders) = keyboard_deck::parts(&panel, &cal)?;
    let [on, off, on_b, stop] = keyboard_deck::times(&panel, &cal)?;
    let mut net = Net::of_parts(Section::Keyboard, &parts)?;
    for (k, (node, v, r)) in ladders.iter().enumerate() {
        let sum = format!("ladder_sum{k}");
        net.add_r(node, &sum, *r)?;
        net.fix(&sum, *v)?;
    }
    // The rails rising from zero over 10 ms, then at rest until key 12.
    let mut tr = Transient::powered_up(
        &net,
        Tolerance::DEFAULT,
        keyboard_deck::step(&panel, &cal)?,
        0.01,
    )?;
    tr.set_switch("KEY12", false)?;
    tr.set_switch("KEY24", false)?;
    let names = [
        "vco1_cv",
        "keyboard_key_storage",
        "keyboard_key_hold_gate",
        "keyboard_key_detect",
        "keyboard_key_hold_base",
        "keyboard_portamento_feed",
        "keyboard_key_buffer",
    ];
    let idx: Vec<usize> = names
        .iter()
        .map(|n| net.index(n).ok_or(*n))
        .collect::<Result<_, _>>()?;
    let mut f = std::io::BufWriter::new(std::fs::File::create(&out).map_err(|e| e.to_string())?);
    let mut rows: Vec<Vec<f64>> = Vec::new();
    for (until, key, closed) in [
        (on, "KEY12", true),
        (off, "KEY12", false),
        (on_b, "KEY24", true),
        (stop, "", false),
    ] {
        tr.step_until(until, |t| {
            let mut r = vec![t.time()];
            r.extend(idx.iter().map(|&k| t.at(k)));
            rows.push(r);
        })?;
        if !key.is_empty() {
            tr.set_switch(key, closed)?;
        }
    }
    for r in rows {
        writeln!(
            f,
            "{}",
            r.iter()
                .map(|v| format!("{v:.12e}"))
                .collect::<Vec<_>>()
                .join(" ")
        )
        .map_err(|e| e.to_string())?;
    }
    eprintln!("{:?}", tr.stats);
    Ok(())
}
