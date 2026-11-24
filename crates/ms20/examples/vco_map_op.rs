//! The offline reset network's operating point with the ramp held (diagnostic).
use ms20::hi::vco_prep::{Net, Tolerance, Transient};
use ms20_circuit::part::Section;

fn main() -> Result<(), String> {
    let net = Net::new(Section::Vco1, &ms20::calibration::from_env()?)?;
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
