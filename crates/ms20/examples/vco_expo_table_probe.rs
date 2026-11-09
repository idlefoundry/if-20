//! The converter's table against its offline solve at and between grid points (diagnostic).
use ms20::hi::vco_expo::{CV_GRID, Converter, EXP_GRID, Table};
use ms20_circuit::{Panel, Trims, circuit::Build, part::Section};

fn main() -> Result<(), String> {
    let (panel, trims, build) = (
        Panel::default(),
        Trims::REFERENCE_2026_11_06,
        Build::REFERENCE_2026_11_06,
    );
    let t = Table::new(Section::Vco1, &panel, &trims, build)?;
    let mut c = Converter::new(Section::Vco1, &panel, &trims, build)?;
    for (fx, fy) in [
        (10.0, 28.0),
        (10.5, 28.0),
        (10.0, 28.5),
        (3.0, 0.0),
        (3.0, 56.0),
        (40.0, 10.0),
    ] {
        let cv = CV_GRID.0 + fx * CV_GRID.1;
        let exp = EXP_GRID.0 + fy * EXP_GRID.1;
        let d = c.current(cv, exp, 10.5)?;
        let m = t.current(cv, exp);
        println!(
            "cv {cv:.3} exp {exp:+.3}: direct {d:.6e} table {m:.6e} {:+.4} cents",
            1200.0 * (m / d).log2()
        );
    }
    Ok(())
}
