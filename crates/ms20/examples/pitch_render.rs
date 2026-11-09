//! Renders a VCO's ramp from an ideal CV through its converter's table and its full core
//! (`Boundary::Core` for VCO 1, `Boundary::Loaded` for VCO 2, as `hi::pitch` has them) to a text
//! file of 48 kHz samples: 50 ms, then `SECONDS`.
//!
//!     pitch_render vco1|vco2 SECTIONS CV PATH SECONDS
use ms20::hi::{
    vco_core::{Core, CoreMap},
    vco_expo::Table,
    vco_prep::Boundary,
};
use ms20_circuit::{Panel, Trims, circuit::Build, part::Section};
use std::io::Write;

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
    let path = a.get(3).ok_or("PATH")?;
    let seconds: f64 = a.get(4).ok_or("SECONDS")?.parse().map_err(|_| "SECONDS")?;
    let mut panel = Panel::default();
    if section == Section::Vco1 {
        panel.range_one = sections
    } else {
        panel.range_two = sections
    }
    let (trims, build) = (Trims::REFERENCE_2026_11_06, Build::REFERENCE_2026_11_06);
    let i = Table::new(section, &panel, &trims, build)?.current(cv, 0.0);
    let boundary = if section == Section::Vco2 {
        Boundary::Loaded
    } else {
        Boundary::Core
    };
    let map = CoreMap::shared_at(section, build, boundary)?;
    eprintln!("{i:.12e} A, {:.12e} s", map.period(i));
    let mut core = Core::new(map, 48_000.0)?;
    let mut f = std::io::BufWriter::new(std::fs::File::create(path).map_err(|e| e.to_string())?);
    for _ in 0..((seconds * 48_000.0) as usize + 2400) {
        writeln!(f, "{:.17e}", core.tick(i)).map_err(|e| e.to_string())?;
    }
    Ok(())
}
