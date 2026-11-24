//! Writes the ngspice deck of a key sequence on the keyboard (`hi::keyboard_deck::sequence_parts`),
//! the same sequence `keyboard_play` plays offline, for a run by hand: `sequence_deck PORTAMENTO
//! OUT.cir T1:KEY T2:KEY ... END` (a key -1 releases; each event replaces the held key; at rest
//! for 1 s first, times from then). The vectors written with `wrdata` beside it: `vco1_cv`, C6,
//! J23's gate, IC13.a's output, Q13's base and the trigger output.
use ms20::hi::keyboard_deck;
use ms20_circuit::{Panel, circuit};
use std::fmt::Write;

fn main() -> Result<(), String> {
    let cal = ms20::calibration::from_env()?;
    let a: Vec<String> = std::env::args().skip(1).collect();
    let position: f64 = a
        .first()
        .ok_or("PORTAMENTO")?
        .parse()
        .map_err(|_| "PORTAMENTO")?;
    let out = a.get(1).ok_or("OUT")?;
    let name = std::path::Path::new(out)
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or("name")?
        .to_string();
    let mut events: Vec<(f64, i64)> = Vec::new();
    for e in &a[2..a.len() - 1] {
        let (t, k) = e.split_once(':').ok_or("T:KEY")?;
        events.push((
            1.0 + t.parse::<f64>().map_err(|_| "time")?,
            k.parse().map_err(|_| "key")?,
        ));
    }
    let stop = 1.0 + a.last().ok_or("END")?.parse::<f64>().map_err(|_| "END")?;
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
    let h = keyboard_deck::step(&panel, &cal)?;
    let w = |e: std::fmt::Error| e.to_string();
    let mut deck = String::from(
        "MS-20 keyboard key sequence; by hand\n.temp 25\n.options method=gear maxord=2 reltol=1e-6 vntol=1e-9\n",
    );
    deck.push_str(&ms20_lab::models::library());
    for (rail, volts) in circuit::RAILS {
        writeln!(deck, "v_{rail} {rail} 0 {volts}").map_err(w)?;
    }
    deck.push_str(&ms20_lab::netlist::elements(&parts)?);
    for (k, (node, v, r)) in ladders.iter().enumerate() {
        writeln!(
            deck,
            "r_ladder{k} {node} ladder_sum{k} {r:e}\nv_ladder{k} ladder_sum{k} 0 {v:.15e}"
        )
        .map_err(w)?;
    }
    // Each contact switches where its control crosses 2.5 V: 10 us edges centred on the times.
    let e = 5e-6;
    for (i, &k) in keys.iter().enumerate() {
        let node = if i == 0 {
            "key_pressed".to_string()
        } else {
            format!("key_pressed_{k}")
        };
        let mut pwl = String::from("0 0");
        for (j, &(t, key)) in events.iter().enumerate() {
            if key == k as i64 {
                let off = events.get(j + 1).map(|n| n.0);
                write!(pwl, " {} 0 {} 5", t - e, t + e).map_err(w)?;
                if let Some(off) = off {
                    write!(pwl, " {} 5 {} 0", off - e, off + e).map_err(w)?;
                }
            }
        }
        writeln!(deck, "v_key_{k} {node} 0 PWL({pwl})").map_err(w)?;
    }
    deck.push_str("r_fixture_trigger keyboard_trigger 0 1e6\nr_fixture_normal keyboard_normal_trigger 0 1e6\n");
    let vectors = "v(vco1_cv) v(keyboard_key_storage) v(keyboard_key_hold_gate) v(keyboard_key_detect) v(keyboard_key_hold_base) v(keyboard_trigger)";
    writeln!(deck, ".control\nset noaskquit\nsave {vectors}\ntran {h:e} {stop:e} 0 {h:e}\nwrdata {name}.txt {vectors}\nquit\n.endc\n.end").map_err(w)?;
    std::fs::write(out, deck).map_err(|e| e.to_string())
}
