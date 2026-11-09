//! Prints the offline reset solve's steady cycle at given currents (A).
use ms20::hi::vco_prep::{Boundary, Net, Tolerance, cycle};
use ms20_circuit::{circuit::Build, part::Section};

fn main() -> Result<(), String> {
    let section = if std::env::var("MS20_SECTION").is_ok_and(|v| v == "vco2") {
        Section::Vco2
    } else {
        Section::Vco1
    };
    let net = if std::env::var_os("MS20_NO_DEVICE_CHARGES").is_some() {
        Net::without_device_charges(section, Build::REFERENCE_2026_11_06)?
    } else if std::env::var("MS20_BOUNDARY").is_ok_and(|v| v == "core") {
        Net::at(section, Build::REFERENCE_2026_11_06, Boundary::Core)?
    } else {
        Net::new(section, Build::REFERENCE_2026_11_06)?
    };
    let mut tol = Tolerance::DEFAULT;
    let args: Vec<f64> = std::env::args()
        .skip(1)
        .map(|a| a.parse::<f64>().map_err(|e| e.to_string()))
        .collect::<Result<_, _>>()?;
    let (scale, currents) = args.split_first().ok_or("tolerance scale, then currents")?;
    tol.abs *= scale;
    tol.rel *= scale;
    for &i in currents {
        let t = std::time::Instant::now();
        let c = cycle(&net, i, tol, 1e-9, 12)?;
        println!(
            "{i:.12e} A: {:.12e} s ({:.6} Hz), bottom {:.7} top {:.7} rise {:.6} us, C {:.6e}, threshold {:.6}, event {:.4} us, {} cycles settled {:.1e}, {:?}, {:.3} s",
            c.period,
            1.0 / c.period,
            c.bottom,
            c.top,
            c.rise * 1e6,
            c.capacitance,
            c.threshold,
            c.event * 1e6,
            c.cycles,
            c.settled,
            c.stats,
            t.elapsed().as_secs_f64()
        );
    }
    Ok(())
}
