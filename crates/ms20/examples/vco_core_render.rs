//! Renders a VCO's real-time core (VCO 1, or VCO 2 with `MS20_SECTION=vco2`) at a steady current
//! to a text file of samples: 50 ms, then `SECONDS` (one by default).
//!
//!     vco_core_render CURRENT PATH [SECONDS]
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
    let seconds: f64 = std::env::args()
        .nth(3)
        .map_or(Ok(1.0), |s| s.parse())
        .map_err(|_| "seconds")?;
    let section = if std::env::var("MS20_SECTION").is_ok_and(|v| v == "vco2") {
        Section::Vco2
    } else {
        Section::Vco1
    };
    let map = CoreMap::shared(section, Build::REFERENCE_2026_11_06)?;
    eprintln!("{} Hz", 1.0 / map.period(current));
    let mut core = Core::new(map, 48_000.0)?;
    let mut f = std::io::BufWriter::new(std::fs::File::create(path).map_err(|e| e.to_string())?);
    for _ in 0..((seconds * 48_000.0) as usize + 2400) {
        writeln!(f, "{:.17e}", core.tick(current)).map_err(|e| e.to_string())?;
    }
    Ok(())
}
