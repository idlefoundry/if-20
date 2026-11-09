//! Renders a VCO's shapers from an ideal CV (the converter's table, the core at `hi::pitch`'s
//! boundary, `hi::shapers`) at 48 kHz: after `PREROLL` s (the coupling capacitor settling, as the
//! references are measured after 0.5 s), `SECONDS` of samples, a line each of time, band-limited
//! ramp, buffer, saw, triangle and pulse: `shaper_render vco1|vco2 SECTIONS CV PW PREROLL SECONDS
//! OUT` (diagnostic and listening).
use ms20::hi::{
    shapers::Shapers,
    vco_core::{Core, CoreMap},
    vco_expo::Table,
    vco_prep::Boundary,
};
use ms20_circuit::{Panel, Trims, circuit::Build, part::Section};
use std::io::Write;

const RATE: f64 = 48_000.0;

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let arg = |k: usize, name: &str| -> Result<f64, String> {
        a.get(k).ok_or(name)?.parse().map_err(|_| name.to_string())
    };
    let section = if a.first().map(String::as_str) == Some("vco2") {
        Section::Vco2
    } else {
        Section::Vco1
    };
    let sections = arg(1, "SECTIONS")? as usize;
    let cv = arg(2, "CV")?;
    let pw = arg(3, "PW")?;
    let preroll = arg(4, "PREROLL")?;
    let seconds = arg(5, "SECONDS")?;
    let out = a.get(6).ok_or("OUT")?;
    let mut panel = Panel {
        pulse_width: pw,
        ..Panel::default()
    };
    if section == Section::Vco1 {
        panel.range_one = sections;
    } else {
        panel.range_two = sections;
    }
    let (trims, build) = (Trims::REFERENCE_2026_11_06, Build::REFERENCE_2026_11_06);
    let i = Table::new(section, &panel, &trims, build)?.current(cv, 0.0);
    let boundary = if section == Section::Vco2 {
        Boundary::Loaded
    } else {
        Boundary::Core
    };
    let map = CoreMap::shared_at(section, build, boundary)?;
    let mut core = Core::new(map.clone(), RATE)?;
    let mut sh = Shapers::new(section, &panel, &trims, build, RATE)?;
    sh.prepare_glitch(&panel, &trims, build, &map)?;
    let e = map.at(i);
    sh.start_between(e.threshold, map.end + i / e.capacitance * e.event);
    eprintln!("{i:.12e} A, period {:.12e} s", map.period(i));
    let mut f = std::io::BufWriter::new(std::fs::File::create(out).map_err(|e| e.to_string())?);
    let pre = (preroll * RATE) as usize;
    for n in 0..pre + (seconds * RATE) as usize {
        let r = core.tick(i);
        let o = sh.tick(&core);
        if n >= pre {
            writeln!(
                f,
                "{:.9e} {r:.9e} {:.9e} {:.9e} {:.9e} {:.9e}",
                (n + 1) as f64 / RATE,
                o.buffer,
                o.saw,
                o.triangle,
                o.pulse
            )
            .map_err(|e| e.to_string())?;
        }
    }
    eprintln!(
        "newton caps {}, comparator {:?}",
        sh.newton_caps,
        sh.comparator_levels()
    );
    if std::env::var_os("MS20_SHOW_SHAPE").is_some() {
        eprintln!(
            "event {:.4e} s, shape {:?}",
            core.segment().event,
            core.shape()
        );
    }
    Ok(())
}
