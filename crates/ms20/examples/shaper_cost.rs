//! The cost of one VCO's core and shapers a 48 kHz sample (`hi::shapers`), unpaced and outside the
//! timing lock (diagnostic): `shaper_cost` prints, per case, the core alone and the core with its
//! shapers.
use ms20::hi::{
    shapers::Shapers,
    vco_core::{Core, CoreMap},
    vco_expo::Table,
    vco_prep::Boundary,
};
use ms20_circuit::{Panel, Trims, circuit::Build, part::Section};
use std::time::Instant;

fn main() -> Result<(), String> {
    let (trims, build) = (Trims::REFERENCE_2026_11_06, Build::REFERENCE_2026_11_06);
    let n = 480_000usize;
    for (section, sections, cv) in [
        (Section::Vco1, 8, 1.046_053_959_761_812_4),
        (Section::Vco1, 2, 4.191_404_469_946_772_5),
        (Section::Vco1, 1, 8.379_586_329_380_327),
        (Section::Vco2, 1, 8.379_586_329_380_327),
    ] {
        let mut panel = Panel::default();
        if section == Section::Vco1 {
            panel.range_one = sections;
        } else {
            panel.range_two = sections;
        }
        let i = Table::new(section, &panel, &trims, build)?.current(cv, 0.0);
        let boundary = if section == Section::Vco2 {
            Boundary::Loaded
        } else {
            Boundary::Core
        };
        let map = CoreMap::shared_at(section, build, boundary)?;
        let mut core = Core::new(map.clone(), 48_000.0)?;
        let start = Instant::now();
        let mut sink = 0.0;
        for _ in 0..n {
            sink += core.tick(i);
        }
        let alone = start.elapsed().as_secs_f64() * 1e6 / n as f64;
        let mut core = Core::new(map.clone(), 48_000.0)?;
        let mut sh = Shapers::new(section, &panel, &trims, build, 48_000.0)?;
        sh.prepare_glitch(&panel, &trims, build, &map)?;
        let e = map.at(i);
        sh.start_between(e.threshold, map.end + i / e.capacitance * e.event);
        let start = Instant::now();
        for _ in 0..n {
            core.tick(i);
            let o = sh.tick(&core);
            sink += o.saw + o.triangle + o.pulse;
        }
        let both = start.elapsed().as_secs_f64() * 1e6 / n as f64;
        println!(
            "{} {sections} sections, {cv:.4} V ({:.1} Hz): core {alone:.3} us, core and shapers {both:.3} us a sample (sum {sink:.1})",
            section.id(),
            1.0 / map.period(i)
        );
    }
    Ok(())
}
