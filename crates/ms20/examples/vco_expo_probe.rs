//! Prints a converter's parts and its current at keyboard CVs (diagnostic).
use ms20::hi::vco_expo::{Converter, parts};
use ms20_circuit::{Panel, part::Section};

fn main() -> Result<(), String> {
    let section = if std::env::var("MS20_SECTION").is_ok_and(|v| v == "vco2") {
        Section::Vco2
    } else {
        Section::Vco1
    };
    let (panel, cal) = (Panel::default(), ms20::calibration::from_env()?);
    let ps = parts(section, &panel, &cal)?;
    println!(
        "{} parts: {}",
        ps.len(),
        ps.iter()
            .map(|p| p.refdes.as_str())
            .collect::<Vec<_>>()
            .join(" ")
    );
    let mut c = Converter::new(section, &panel, &cal)?;
    for cv in [
        1.0460539597618124,
        2.094121552509382,
        4.1914044699467725,
        8.379586329380327,
    ] {
        let i = c.current(cv, 0.0, 10.5)?;
        println!(
            "cv {cv:.6} V: {i:.9e} A (sum {:.6e} V, common {:.6} V)",
            c.voltage(&format!("{}_sum", section.id()))
                .unwrap_or(f64::NAN),
            c.voltage(&format!("{}_common", section.id()))
                .unwrap_or(f64::NAN)
        );
    }
    Ok(())
}
