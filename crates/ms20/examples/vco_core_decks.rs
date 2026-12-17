//! Writes the decks `tests/vco_core.rs` runs (both cores, C-1 to C-4 at every scale) as stand-alone
//! ngspice decks with their analysis and a `wrdata` of the ramp, for a run by hand on another
//! machine when the Linux workstation's slots are taken (AGENTS.md). Prints each case's current and the map's
//! period.
//!
//!     vco_core_decks OUT_DIR
use ms20::hi::vco_core::{CoreMap, I_MAX, I_MIN};
use ms20_circuit::part::Section;
use std::fmt::Write as _;

fn current_for(map: &CoreMap, hz: f64) -> f64 {
    let (mut lo, mut hi) = (libm::log(I_MIN), libm::log(I_MAX));
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        if 1.0 / map.period(libm::exp(mid)) > hz {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    libm::exp(0.5 * (lo + hi))
}

fn main() -> Result<(), String> {
    let out = std::path::PathBuf::from(std::env::args().nth(1).ok_or("OUT_DIR")?);
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let low_c = 130.812_782_650_299_3;
    for section in [Section::Vco1, Section::Vco2] {
        let map = CoreMap::shared(section, &ms20::calibration::from_env()?)?;
        let low = if section == Section::Vco1 {
            low_c / 4.0
        } else {
            low_c / 2.0
        };
        let ramp = format!("{}_ramp", section.id());
        let name = if section == Section::Vco1 {
            "VCO 1"
        } else {
            "VCO 2"
        };
        let typed = ms20::hi::vco_reset::parts(section, &ms20::calibration::from_env()?)?;
        for k in 0..7 {
            let hz = low * f64::from(1u32 << k);
            let current = current_for(&map, hz);
            let period = 1.0 / hz;
            let rounded = |v: f64| format!("{v:.6e}");
            let (stop, step) = (rounded(period * 12.0 + 1e-4), rounded(period / 2000.0));
            let mut deck = format!(
                "MS-20 {name} core subtotal, ideal current; by hand\n.temp 25\n.options method=gear maxord=2 reltol=1e-6 abstol=1e-15 vntol=1e-9\n"
            );
            deck.push_str(&ms20_lab::models::library());
            for (rail, volts) in ms20_circuit::circuit::RAILS {
                writeln!(deck, "v_{rail} {rail} 0 {volts}").map_err(|e| e.to_string())?;
            }
            deck.push_str(&ms20_lab::netlist::elements(&typed)?);
            let file = format!("{}-{k}", section.id());
            writeln!(
                deck,
                "i_sink {ramp} 0 {current:.12e}\ni_kick 0 {ramp} PWL(0 0 1u 0 1.01u 1u 1.02u 1u 1.03u 0)\n.control\nset noaskquit\ntran {step} {stop} 0 {step}\nwrdata {file}.txt v({ramp})\nquit\n.endc\n.end"
            )
            .map_err(|e| e.to_string())?;
            std::fs::write(out.join(format!("{file}.cir")), deck).map_err(|e| e.to_string())?;
            println!("{file} {hz:.6} {current:.12e} {:.12e}", map.period(current));
        }
    }
    Ok(())
}
