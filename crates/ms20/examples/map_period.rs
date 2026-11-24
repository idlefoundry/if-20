//! A core map's period at a current: `map_period vco1|vco2 reset|core|loaded AMPS` (diagnostic).
use ms20::hi::{vco_core::CoreMap, vco_prep::Boundary};
use ms20_circuit::{circuit::Build, part::Section};

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let section = match a.first().map(String::as_str) {
        Some("vco1") => Section::Vco1,
        Some("vco2") => Section::Vco2,
        _ => return Err("vco1 or vco2".into()),
    };
    let boundary = match a.get(1).map(String::as_str) {
        Some("reset") => Boundary::Reset,
        Some("core") => Boundary::Core,
        Some("loaded") => Boundary::Loaded,
        _ => return Err("reset, core or loaded".into()),
    };
    let current: f64 = a.get(2).ok_or("AMPS")?.parse().map_err(|_| "AMPS")?;
    let map = CoreMap::shared_at(section, Build::REFERENCE_2026_11_06, boundary)?;
    println!("{:.12e}", map.period(current));
    Ok(())
}
