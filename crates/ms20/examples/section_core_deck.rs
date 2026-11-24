//! Writes a VCO section's deck with its converter removed and an ideal current at the cascode's
//! source (the shapers and the buffer's load kept), for a run by hand (diagnostic):
//! `section_core_deck vco1|vco2 SECTIONS CURRENT PERIOD OUT.cir`.
use ms20::hi::vco_expo;
use ms20_circuit::{
    Panel, Trims,
    circuit::{self, Build},
    part::Section,
};
use std::fmt::Write;

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let section = if a.first().map(String::as_str) == Some("vco2") {
        Section::Vco2
    } else {
        Section::Vco1
    };
    let sections: usize = a
        .get(1)
        .ok_or("SECTIONS")?
        .parse()
        .map_err(|_| "SECTIONS")?;
    let current: f64 = a.get(2).ok_or("CURRENT")?.parse().map_err(|_| "CURRENT")?;
    let period: f64 = a.get(3).ok_or("PERIOD")?.parse().map_err(|_| "PERIOD")?;
    let out = a.get(4).ok_or("OUT")?;
    let mut panel = Panel::default();
    if section == Section::Vco1 {
        panel.range_one = sections
    } else {
        panel.range_two = sections
    }
    let (trims, build) = (Trims::REFERENCE_2026_11_06, Build::REFERENCE_2026_11_06);
    let id = section.id();
    let converter: Vec<String> = vco_expo::parts(section, &panel, &trims, build)?
        .into_iter()
        .filter(|p| !p.nodes.contains(&format!("{id}_sink_drain")))
        .map(|p| p.refdes)
        .collect();
    let parts: Vec<_> = circuit::section_with(section, &panel, &trims, build)?
        .into_iter()
        .filter(|p| !converter.contains(&p.refdes))
        .collect();
    let mut deck = format!(
        "MS-20 {id} section without its converter, ideal current; by hand\n.temp 25\n.options method=gear maxord=2 reltol=1e-6 abstol=1e-14 vntol=1e-9 chgtol=1e-18 trtol=1\n"
    );
    deck.push_str(&ms20_lab::models::library());
    for (rail, volts) in circuit::RAILS {
        writeln!(deck, "v_{rail} {rail} 0 {volts}").map_err(|e| e.to_string())?;
    }
    deck.push_str(&ms20_lab::netlist::elements(&parts)?);
    let r = |v: f64| format!("{v:.6e}");
    writeln!(
        deck,
        "v_exp exp_control 0 0\ni_sink {id}_sink_source 0 {current:.12e}\ni_kick 0 {id}_ramp PWL(0 0 1u 0 1.01u 1u 1.02u 1u 1.03u 0)\n.control\nset noaskquit\ntran {} {} 0 {}\nwrdata {out}.txt v({id}_ramp)\nquit\n.endc\n.end",
        r(period / 2000.0),
        r(period * 12.0 + 1e-4),
        r(period / 2000.0)
    )
    .map_err(|e| e.to_string())?;
    std::fs::write(out, deck).map_err(|e| e.to_string())
}
