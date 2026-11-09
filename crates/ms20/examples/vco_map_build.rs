//! Builds a core's prepared map, times it, and checks its interpolation halfway between
//! entries against the offline solve there.
use ms20::hi::{
    vco_core::{CoreMap, MAP_TOLERANCE},
    vco_prep::{Boundary, Net, cycle},
};
use ms20_circuit::{circuit::Build, part::Section};

fn main() -> Result<(), String> {
    let section = match std::env::args().nth(1).as_deref() {
        Some("vco2") => Section::Vco2,
        _ => Section::Vco1,
    };
    let boundary = if std::env::args().nth(2).as_deref() == Some("core") {
        Boundary::Core
    } else {
        Boundary::Reset
    };
    let t = std::time::Instant::now();
    let map = CoreMap::prepare_at(section, Build::REFERENCE_2026_11_06, boundary)?;
    eprintln!(
        "prepared {} entries in {:.2} s",
        map.entries.len(),
        t.elapsed().as_secs_f64()
    );
    for (i, e) in CoreMap::currents().iter().zip(&map.entries) {
        println!(
            "{i:.6e} {:.9} {:.6e} {:.9e} {:.9e}",
            e.threshold,
            e.event,
            e.capacitance,
            map.period(*i)
        );
    }
    let net = Net::at(section, Build::REFERENCE_2026_11_06, boundary)?;
    let c = CoreMap::currents();
    let mut worst: f64 = 0.0;
    for k in [10usize, 20] {
        let direct = cycle(&net, c[k], MAP_TOLERANCE, 1e-9, 16)?;
        println!(
            "entry {:.6e}: direct {:.12e} map {:.12e} settled {:e} cycles {}",
            c[k],
            direct.period,
            map.period(c[k]),
            direct.settled,
            direct.cycles
        );
    }
    for k in (0..c.len() - 1).step_by(3) {
        let i = (c[k] * c[k + 1]).sqrt();
        let direct = cycle(&net, i, MAP_TOLERANCE, 1e-9, 16)?.period;
        let cents = 1200.0 * (direct / map.period(i)).log2();
        worst = worst.max(cents.abs());
        println!(
            "midpoint {i:.6e}: direct {direct:.9e}, map {:.9e}, {cents:+.5} cents",
            map.period(i)
        );
    }
    println!("worst midpoint {worst:.5} cents");
    Ok(())
}
