//! Writes the ngspice deck of the portamento bench (`hi::keyboard_deck`) at a position, for a run
//! by hand: `portamento_deck POSITION OUT.cir` (the vectors written with `wrdata` beside it).
use ms20::hi::keyboard_deck;
use ms20_circuit::{Panel, circuit};
use std::fmt::Write;

fn main() -> Result<(), String> {
    let cal = ms20::calibration::from_env()?;
    let position: f64 = std::env::args()
        .nth(1)
        .ok_or("POSITION")?
        .parse()
        .map_err(|_| "POSITION")?;
    let out = std::env::args().nth(2).ok_or("OUT")?;
    let name = std::path::Path::new(&out)
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or("name")?
        .to_string();
    let panel = Panel {
        portamento: position,
        ..Panel::default()
    };
    let (parts, ladders) = keyboard_deck::parts(&panel, &cal)?;
    let [on, off, on_b, stop] = keyboard_deck::times(&panel, &cal)?;
    let h = keyboard_deck::step(&panel, &cal)?;
    let w = |e: std::fmt::Error| e.to_string();
    let mut deck = String::from(
        "MS-20 keyboard portamento bench; by hand\n.temp 25\n.options method=gear maxord=2 reltol=1e-6 vntol=1e-9\n",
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
    writeln!(
        deck,
        "v_key key_pressed 0 PWL(0 0 {} 0 {} 5 {} 5 {} 0)",
        on - e,
        on + e,
        off - e,
        off + e
    )
    .map_err(w)?;
    writeln!(
        deck,
        "v_key_b key_pressed_b 0 PWL(0 0 {} 0 {} 5)",
        on_b - e,
        on_b + e
    )
    .map_err(w)?;
    deck.push_str("r_fixture_trigger keyboard_trigger 0 1e6\nr_fixture_normal keyboard_normal_trigger 0 1e6\n");
    // Only the written vectors are kept (portamento 0 takes a million steps).
    let vectors = "v(vco1_cv) v(keyboard_key_storage) v(keyboard_key_hold_gate) v(keyboard_key_detect) v(keyboard_key_hold_base) v(keyboard_portamento_feed)";
    writeln!(deck, ".control\nset noaskquit\nsave {vectors}\ntran {h:e} {stop:e} 0 {h:e}\nwrdata {name}.txt {vectors}\nquit\n.endc\n.end").map_err(w)?;
    std::fs::write(&out, deck).map_err(|e| e.to_string())
}
