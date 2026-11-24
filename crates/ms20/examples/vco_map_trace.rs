//! Traces the offline reset solve (diagnostic).
use ms20::hi::vco_prep::{Net, Tolerance, Transient};
use ms20_circuit::{circuit::Build, part::Section};

fn main() -> Result<(), String> {
    let net = Net::new(Section::Vco1, Build::REFERENCE_2026_11_06)?;
    let i: f64 = std::env::args()
        .nth(1)
        .ok_or("current")?
        .parse()
        .map_err(|_| "current")?;
    let stop: f64 = std::env::args()
        .nth(2)
        .ok_or("stop")?
        .parse()
        .map_err(|_| "stop")?;
    let mut tr = Transient::new(&net, i, 12.5, Tolerance::DEFAULT)?;
    while tr.time() < stop {
        let r = tr.step();
        let crossed = matches!(r, Ok((_, v0, _, v1)) if [13.4, 13.0, 12.0, 10.5, 9.0, 7.7].iter().any(|l| v0 > *l && v1 <= *l));
        if crossed || r.is_err() {
            println!(
                "{:.9e} ramp {:.6} drive {:.6} div {:.6} coll {:.6} pull {:.6} {:?}",
                tr.time(),
                tr.ramp(),
                tr.voltage("vco1_reset_drive").unwrap_or(f64::NAN),
                tr.voltage("vco1_divider").unwrap_or(f64::NAN),
                tr.voltage("vco1_reset_collector").unwrap_or(f64::NAN),
                tr.voltage("vco1_pullup_base").unwrap_or(f64::NAN),
                tr.stats
            );
        }
        r?;
    }
    Ok(())
}
