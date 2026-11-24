//! Plays a key sequence on the keyboard offline at device level (`hi::keyboard_deck::
//! sequence_parts`): `keyboard_play PORTAMENTO OUT T1:KEY T2:KEY ... END` (a key -1 releases; each
//! event replaces the held key). At rest for 1 s first (times are from then). Writes time,
//! vco1_cv, C6, J23's gate, IC13.a's output, Q13's base, the trigger output (diagnostic).
use ms20::hi::{
    keyboard_deck,
    vco_prep::{Net, Tolerance, Transient},
};
use ms20_circuit::{Panel, part::Section};
use std::io::Write;

fn main() -> Result<(), String> {
    let cal = ms20::calibration::from_env()?;
    let a: Vec<String> = std::env::args().skip(1).collect();
    let position: f64 = a
        .first()
        .ok_or("PORTAMENTO")?
        .parse()
        .map_err(|_| "PORTAMENTO")?;
    let out = a.get(1).ok_or("OUT")?;
    let mut events: Vec<(f64, i64)> = Vec::new();
    for e in &a[2..a.len() - 1] {
        let (t, k) = e.split_once(':').ok_or("T:KEY")?;
        events.push((
            t.parse().map_err(|_| "time")?,
            k.parse().map_err(|_| "key")?,
        ));
    }
    let end: f64 = a.last().ok_or("END")?.parse().map_err(|_| "END")?;
    let mut keys: Vec<usize> = events
        .iter()
        .filter(|e| e.1 >= 0)
        .map(|e| e.1 as usize)
        .collect();
    keys.sort();
    keys.dedup();
    let panel = Panel {
        portamento: position,
        ..Panel::default()
    };
    let (parts, ladders) = keyboard_deck::sequence_parts(&panel, &cal, &keys)?;
    let mut net = Net::of_parts(Section::Keyboard, &parts)?;
    for (k, (node, v, r)) in ladders.iter().enumerate() {
        let sum = format!("ladder_sum{k}");
        net.add_r(node, &sum, *r)?;
        net.fix(&sum, *v)?;
    }
    // The decks' fixtures: 1 Mohm on each trigger output.
    for node in ["keyboard_trigger", "keyboard_normal_trigger"] {
        if net.index(node).is_some() {
            net.add_r(node, "0", 1e6)?;
        }
    }
    let mut tr = Transient::powered_up(
        &net,
        Tolerance::DEFAULT,
        keyboard_deck::step(&panel, &cal)?.min(2e-5),
        0.01,
    )?;
    for k in &keys {
        tr.set_switch(&format!("KEY{k}"), false)?;
    }
    // MS20_FIXED_STEP: after the power-up and rest, an audio-rate grid (a feasibility study).
    let fixed: Option<f64> = std::env::var("MS20_FIXED_STEP")
        .ok()
        .and_then(|v| v.parse().ok());
    if let Some(h) = fixed {
        tr.step_until(0.9, |_| {})?;
        tr.fixed_step(h);
    }
    let names = [
        "vco1_cv",
        "keyboard_key_storage",
        "keyboard_key_hold_gate",
        "keyboard_key_detect",
        "keyboard_key_hold_base",
        "keyboard_trigger",
    ];
    let idx: Vec<usize> = names
        .iter()
        .map(|n| net.index(n).ok_or(*n))
        .collect::<Result<_, _>>()?;
    let mut f = std::io::BufWriter::new(std::fs::File::create(out).map_err(|e| e.to_string())?);
    let mut held: Option<usize> = None;
    let mut rows: Vec<Vec<f64>> = Vec::new();
    let mut schedule: Vec<(f64, i64)> = events.iter().map(|&(t, k)| (1.0 + t, k)).collect();
    schedule.push((1.0 + end, -2));
    for (t, k) in schedule {
        tr.step_until(t, |s| {
            if s.time() >= 1.0 {
                let mut r = vec![s.time() - 1.0];
                r.extend(idx.iter().map(|&i| s.at(i)));
                rows.push(r);
            }
        })?;
        if k == -2 {
            break;
        }
        if let Some(h) = held.take() {
            tr.set_switch(&format!("KEY{h}"), false)?;
        }
        if k >= 0 {
            tr.set_switch(&format!("KEY{k}"), true)?;
            held = Some(k as usize);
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
