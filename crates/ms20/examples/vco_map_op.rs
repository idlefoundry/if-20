//! The offline reset network's operating point with the ramp held (diagnostic).
use ms20::hi::vco_prep::{Net, Tolerance, Transient};
use ms20_circuit::{circuit::Build, part::Section};

fn main() -> Result<(), String> {
    let net = Net::new(Section::Vco1, Build::REFERENCE_2026_11_06)?;
    let v: f64 = std::env::args()
        .nth(1)
        .ok_or("ramp")?
        .parse()
        .map_err(|_| "ramp")?;
    let tr = Transient::new(&net, 1e-6, v, Tolerance::DEFAULT)?;
    for n in [
        "vco1_reset_drive",
        "vco1_divider",
        "vco1_reset_collector",
        "vco1_pullup_base",
    ] {
        println!("{n} {:.9}", tr.voltage(n).ok_or("node")?);
    }
    Ok(())
}
