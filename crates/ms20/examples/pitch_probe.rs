//! A VCO's period from an ideal CV through its converter's table and its full core's map
//! (diagnostic): `pitch_probe vco1|vco2 SECTIONS CV`.
use ms20::hi::{vco_core::CoreMap, vco_expo::Table, vco_prep::Boundary};
use ms20_circuit::{Panel, Trims, circuit::Build, part::Section};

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
    let cv: f64 = a.get(2).ok_or("CV")?.parse().map_err(|_| "CV")?;
    let mut panel = Panel::default();
    if section == Section::Vco1 {
        panel.range_one = sections
    } else {
        panel.range_two = sections
    }
    let (trims, build) = (Trims::REFERENCE_2026_11_06, Build::REFERENCE_2026_11_06);
    let t = Table::new(section, &panel, &trims, build)?;
    let i = t.current(cv, 0.0);
    let map = CoreMap::shared_at(section, build, Boundary::Core)?;
    println!("{i:.12e} A {:.12e} s", map.period(i));
    Ok(())
}
