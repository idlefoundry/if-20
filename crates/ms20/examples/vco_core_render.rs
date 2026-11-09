//! Renders VCO 1's real-time core at a steady current to a text file of samples (diagnostic).
use ms20::hi::vco_core::{Core, CoreMap};
use ms20_circuit::{circuit::Build, part::Section};
use std::io::Write;

fn main() -> Result<(), String> {
    let current: f64 = std::env::args()
        .nth(1)
        .ok_or("current")?
        .parse()
        .map_err(|_| "current")?;
    let path = std::env::args().nth(2).ok_or("path")?;
    let map = CoreMap::shared(Section::Vco1, Build::REFERENCE_2026_11_06)?;
    eprintln!("{} Hz", 1.0 / map.period(current));
    let mut core = Core::new(map, 48_000.0)?;
    let mut f = std::io::BufWriter::new(std::fs::File::create(path).map_err(|e| e.to_string())?);
    for _ in 0..(48_000 + 2400) {
        writeln!(f, "{:.17e}", core.tick(current)).map_err(|e| e.to_string())?;
    }
    Ok(())
}
