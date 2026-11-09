//! The VCOs' exponential converters with their cascodes (`hi::vco_expo`) against ngspice's DC
//! sweeps of the same parts: the current drawn from the ramp (held at 10.5 V) at every scale, the
//! CV from 0.5 to 9 V (the keyboard's C-1 to C-4 are 1.05 to 8.38 V) and `exp_control` at -10, 0
//! and +10 mV, at the hardware reference's calibration.

use ms20::hi::vco_expo::{Converter, parts};
use ms20_circuit::{Panel, Trims, circuit::Build, part::Section};
use std::{fmt::Write, path::PathBuf};

const BUILD: Build = Build::REFERENCE_2026_11_06;
const TRIMS: Trims = Trims::REFERENCE_2026_11_06;
/// The sweep: 0.5 to 9 V in 0.25 V.
const CV: (f64, f64, f64) = (0.5, 9.0, 0.25);
/// A ceiling a little above the first figure (2026-11-09, omarchy: within 0.00002 cent for both).
const CEILING_CENTS: f64 = 1e-4;

fn panel(section: Section, sections: usize) -> Panel {
    let mut p = Panel::default();
    if section == Section::Vco1 {
        p.range_one = sections;
    } else {
        p.range_two = sections;
    }
    p
}

fn deck(section: Section, panel: &Panel, exp: f64) -> String {
    let id = section.id();
    let typed = parts(section, panel, &TRIMS, BUILD).expect("converter parts");
    let mut deck = format!(
        "MS-20 {id} converter and cascode, DC; omarchy\n.temp 25\n.options reltol=1e-6 abstol=1e-15 vntol=1e-9\n"
    );
    deck.push_str(&ms20_lab::models::library());
    for (rail, volts) in ms20_circuit::circuit::RAILS {
        writeln!(deck, "v_{rail} {rail} 0 {volts}").expect("string");
    }
    deck.push_str(&ms20_lab::netlist::elements(&typed).expect("netlist"));
    writeln!(
        deck,
        "v_cv {id}_cv 0 0\nv_exp exp_control 0 {exp:e}\nv_ramp {id}_ramp 0 10.5\n.save v({id}_ramp) v({id}_sink_drain)"
    )
    .expect("string");
    deck
}

fn check(section: Section) {
    let Some(ng) = plugin_kit_spice::for_test("VCO converter against ngspice") else {
        return;
    };
    let id = section.id();
    let cache = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/rt-vco-hi-2/expo");
    let mut worst: f64 = 0.0;
    for sections in [1usize, 2, 4, 8] {
        let panel = panel(section, sections);
        let mut model = Converter::new(section, &panel, &TRIMS, BUILD).expect("converter");
        for exp in [-0.01, 0.0, 0.01] {
            let plot = ms20_lab::power::run_cached(
                &ng,
                &deck(section, &panel, exp),
                &[&format!("dc v_cv {} {} {}", CV.0, CV.1, CV.2)],
                &cache,
            )
            .expect("ngspice converter")
            .remove(0);
            let ramp = plot.get(&format!("{id}_ramp")).expect("ramp");
            let drain = plot.get(&format!("{id}_sink_drain")).expect("drain");
            let n = ((CV.1 - CV.0) / CV.2).round() as usize + 1;
            assert_eq!(ramp.len(), n, "a complete sweep");
            let mut line = format!("{id} {sections} sections, exp {exp:+.3} V:");
            for k in 0..n {
                let cv = CV.0 + k as f64 * CV.2;
                let reference = (ramp[k] - drain[k]) / 1e4;
                let i = model.current(cv, exp, 10.5).expect("converter solve");
                let cents = 1200.0 * libm::log2(i / reference);
                assert!(cents.is_finite());
                worst = worst.max(cents.abs());
                if k % 8 == 0 {
                    write!(line, " {cv:.2} V {i:.4e} A {cents:+.5}").expect("string");
                }
            }
            eprintln!("{line}");
        }
    }
    eprintln!("{id}: the converter's current within {worst:.5} cent of ngspice");
    assert!(worst <= CEILING_CENTS);
}

#[test]
fn vco1_converter_matches_ngspice_at_every_scale() {
    check(Section::Vco1);
}

#[test]
fn vco2_converter_matches_ngspice_at_every_scale() {
    check(Section::Vco2);
}
