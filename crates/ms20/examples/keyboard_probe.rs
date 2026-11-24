//! The keyboard's steady CV and both VCOs' currents at the four Cs: the joint offline solve
//! against the real-time closed form (diagnostic).
use ms20::hi::{
    keyboard::{Keys, steady},
    vco_expo::Table,
};
use ms20_circuit::{Panel, Trims, circuit::Build, part::Section};

fn main() -> Result<(), String> {
    let (panel, trims, build) = (
        Panel::default(),
        Trims::REFERENCE_2026_11_06,
        Build::REFERENCE_2026_11_06,
    );
    let t1 = Table::new(Section::Vco1, &panel, &trims, build)?;
    let t2 = Table::new(Section::Vco2, &panel, &trims, build)?;
    let t0 = std::time::Instant::now();
    let keys = Keys::new(&panel, &trims, build, [&t1, &t2])?;
    eprintln!("keys in {:.3} s", t0.elapsed().as_secs_f64());
    for key in [0, 12, 24, 36] {
        let (cv, i1, i2) = steady(&panel, &trims, build, key, 0.0)?;
        let (c1, c2) = keys.cvs(keys.buffered[key]);
        let (m1, m2) = (t1.current(c1, 0.0), t2.current(c2, 0.0));
        println!(
            "key {key}: IC5 {:.6} V; vco1_cv joint {cv:.7} closed {c1:.7} ({:+.2e} V); I1 {:+.5} cents, I2 {:+.5} cents",
            keys.buffered[key],
            c1 - cv,
            1200.0 * (m1 / i1).log2(),
            1200.0 * (m2 / i2).log2()
        );
    }
    Ok(())
}
