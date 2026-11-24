//! Each VCO's pitch from its CV against the whole-section ngspice runs `tests/vco_pitch.rs`
//! already made (its cache, `target/rt-vco-hi-2/pitch`; cases not run are listed), the core's map
//! at a chosen boundary: `pitch_cached vco1|vco2 core|loaded [DIR]` (diagnostic; the decks are
//! the test's, character for character). With `DIR`, each case not in the cache is written there
//! as a deck for a run by hand (`wrdata` of the ramp beside it), and read from there once run
//! (marked "by hand").
use ms20::hi::{
    vco_core::CoreMap,
    vco_expo::Table,
    vco_prep::{self, Boundary},
};
use ms20_circuit::{Panel, Trims, circuit::Build, part::Section};
use std::{fmt::Write, path::PathBuf};

const BUILD: Build = Build::REFERENCE_2026_11_06;
const TRIMS: Trims = Trims::REFERENCE_2026_11_06;
const KEYS: [f64; 4] = [
    1.046_053_959_761_812_4,
    2.094_121_552_509_382,
    4.191_404_469_946_772_5,
    8.379_586_329_380_327,
];
const PERIODS: usize = 8;
const SETTLE: usize = 3;
const SETTLED: f64 = 0.5;

fn rounded(v: f64) -> f64 {
    format!("{v:.6e}").parse().expect("a number")
}

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let section = match a.first().map(String::as_str) {
        Some("vco1") => Section::Vco1,
        Some("vco2") => Section::Vco2,
        _ => return Err("vco1 or vco2".into()),
    };
    let boundary = match a.get(1).map(String::as_str) {
        Some("core") => Boundary::Core,
        Some("loaded") => Boundary::Loaded,
        _ => return Err("core or loaded".into()),
    };
    let id = section.id();
    let hand = a.get(2).map(PathBuf::from);
    // The test's map is at the core boundary: its periods name the decks.
    let named = CoreMap::shared_at(section, BUILD, Boundary::Core)?;
    let map = CoreMap::shared_at(section, BUILD, boundary)?;
    let cache = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/rt-vco-hi-2/pitch");
    let dirs: Vec<(PathBuf, String)> = std::fs::read_dir(&cache)
        .map_err(|e| e.to_string())?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|d| d.join("complete").is_file())
        .filter_map(|d| {
            std::fs::read_to_string(d.join("circuit.cir"))
                .ok()
                .map(|c| (d, c))
        })
        .collect();
    let mut worst: f64 = 0.0;
    for sections in [1usize, 2, 4, 8] {
        let mut panel = Panel::default();
        if section == Section::Vco1 {
            panel.range_one = sections;
        } else {
            panel.range_two = sections;
        }
        let table = Table::new(section, &panel, &TRIMS, BUILD)?;
        for cv in KEYS {
            let current = table.current(cv, 0.0);
            let period = named.period(current);
            let typed = ms20_circuit::circuit::section_with(section, &panel, &TRIMS, BUILD)?;
            let mut deck = format!(
                "MS-20 {id} section, ideal CV; omarchy\n.temp 25\n.options method=gear maxord=2 reltol=1e-6 abstol=1e-14 vntol=1e-9 chgtol=1e-18 trtol=1\n"
            );
            deck.push_str(&ms20_lab::models::library());
            for (rail, volts) in ms20_circuit::circuit::RAILS {
                writeln!(deck, "v_{rail} {rail} 0 {volts}").map_err(|e| e.to_string())?;
            }
            deck.push_str(&ms20_lab::netlist::elements(&typed)?);
            writeln!(
                deck,
                "v_cv {id}_cv 0 {cv:.15e}\nv_exp exp_control 0 0\ni_kick 0 {id}_ramp PWL(0 0 1u 0 1.01u 1u 1.02u 1u 1.03u 0)\n.save v({id}_ramp)"
            )
            .map_err(|e| e.to_string())?;
            let stop = rounded(SETTLED + period * (SETTLE + PERIODS + 1) as f64);
            let step = rounded(period / 2000.0);
            let tran = format!("tran {step:.6e} {stop:.6e} {SETTLED:.6e} {step:.6e}");
            let name = format!("{id}-{sections}-{:.0}mv", cv * 1e3);
            let (t, y, by_hand): (Vec<f64>, Vec<f64>, bool) = match dirs
                .iter()
                .find(|(_, c)| c.starts_with(&deck) && c.contains(&tran))
            {
                Some((dir, _)) => {
                    let bytes = std::fs::read(dir.join("plot0.raw")).map_err(|e| e.to_string())?;
                    let plot = plugin_kit_spice::parse_raw(&bytes)
                        .map_err(|e| e.to_string())?
                        .remove(0);
                    (
                        plot.get("time").ok_or("time")?.to_vec(),
                        plot.get(&format!("{id}_ramp")).ok_or("ramp")?.to_vec(),
                        false,
                    )
                }
                None => {
                    let Some(hand) = &hand else {
                        println!("{id} {sections} sections, {cv:.4} V: not run");
                        continue;
                    };
                    let out = hand.join(format!("{name}.txt"));
                    if !out.is_file() {
                        let control = format!(
                            ".control\nset noaskquit\n{tran}\nwrdata {name}.txt v({id}_ramp)\nquit\n.endc\n.end\n"
                        );
                        std::fs::write(
                            hand.join(format!("{name}.cir")),
                            format!("{deck}{control}"),
                        )
                        .map_err(|e| e.to_string())?;
                        println!("{id} {sections} sections, {cv:.4} V: not run, deck {name}.cir");
                        continue;
                    }
                    let (mut t, mut y) = (Vec::new(), Vec::new());
                    for l in std::fs::read_to_string(&out)
                        .map_err(|e| e.to_string())?
                        .lines()
                    {
                        let v: Vec<f64> = l
                            .split_whitespace()
                            .map(|x| x.parse().map_err(|_| "a number"))
                            .collect::<Result<_, _>>()?;
                        if v.len() >= 2 && t.last().is_none_or(|&l| v[0] > l) {
                            t.push(v[0]);
                            y.push(v[1]);
                        }
                    }
                    (t, y, true)
                }
            };
            if y.iter().any(|v| !v.is_finite()) || t.len() < 2 {
                return Err(format!("{name}: short or not finite"));
            }
            let c = plugin_kit_spice::crossings(&t, &y, vco_prep::MID, false);
            if c.len() <= PERIODS + SETTLE {
                return Err(format!("{} crossings", c.len()));
            }
            let reference = (c[c.len() - 1] - c[c.len() - 1 - PERIODS]) / PERIODS as f64;
            let cents = 1200.0 * libm::log2(reference / map.period(current));
            println!(
                "{id} {sections} sections, {cv:.4} V: {:.4} Hz, ngspice {:.4} Hz, {cents:+.5} cents{}",
                1.0 / map.period(current),
                1.0 / reference,
                if by_hand { " (by hand)" } else { "" }
            );
            worst = worst.max(cents.abs());
        }
    }
    println!("{id} at {boundary:?}: within {worst:.5} cent of the cases run");
    Ok(())
}
