//! The VCOs' exponential converters with their cascodes (`hi::vco_expo`) against ngspice's DC
//! sweeps of the same parts: the current drawn from the ramp (held at 10.5 V) at every scale, the
//! CV from 0.5 to 9 V (the keyboard's C-1 to C-4 are 1.05 to 8.38 V) and `exp_control` at -10, 0
//! and +10 mV, on both hardware references' calibrations (2026-11-23's R55, 36 kohm, is in VCO 2's).

mod common;

use common::{NEW, OLD};
use ms20::calibration::Calibration;
use ms20::hi::vco_expo::{Converter, parts};
use ms20_circuit::{Panel, part::Section};
use std::fmt::Write;
/// The sweep: 0.5 to 9 V in 0.25 V.
const CV: (f64, f64, f64) = (0.5, 9.0, 0.25);
/// A ceiling a little above the first figure (2026-11-09, Linux workstation: within 0.00002 cent for both).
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

fn deck(cal: &Calibration, section: Section, panel: &Panel, exp: f64) -> String {
    let id = section.id();
    let typed = parts(section, panel, cal).expect("converter parts");
    let mut deck = format!(
        "MS-20 {id} converter and cascode, DC; Linux workstation\n.temp 25\n.options reltol=1e-6 abstol=1e-15 vntol=1e-9\n"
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

fn check(cal: Calibration, section: Section, ceiling: f64) {
    let Some(ng) = plugin_kit_spice::for_test("VCO converter against ngspice") else {
        return;
    };
    let id = section.id();
    let cache = common::target_dir().join("rt-vco-hi-2/expo");
    let mut worst: f64 = 0.0;
    for sections in [1usize, 2, 4, 8] {
        let panel = panel(section, sections);
        let mut model = Converter::new(section, &panel, &cal).expect("converter");
        for exp in [-0.01, 0.0, 0.01] {
            let plot = ms20_lab::power::run_cached(
                &ng,
                &deck(&cal, section, &panel, exp),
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
    assert!(worst <= ceiling);
}

#[test]
fn vco1_converter_matches_ngspice_at_every_scale() {
    check(OLD, Section::Vco1, CEILING_CENTS);
}

#[test]
fn vco2_converter_matches_ngspice_at_every_scale() {
    check(OLD, Section::Vco2, CEILING_CENTS);
}

/// The same figures and ceilings on 2026-11-23.
#[test]
fn ref23_vco1_converter_matches_ngspice_at_every_scale() {
    check(NEW, Section::Vco1, CEILING_CENTS);
}

#[test]
fn ref23_vco2_converter_matches_ngspice_at_every_scale() {
    check(NEW, Section::Vco2, CEILING_CENTS);
}

/// The real-time table against the offline converter halfway between its grid points (where
/// interpolation errs most), over the keyboard's CVs and `exp_control` within +-0.25 V, where the
/// current is within the core map's 0.1 to 400 uA (first figure 0.0008 cent for both, at 5 mV
/// steps of `exp_control`; at 10 mV steps it was 0.013).
const TABLE_CEILING_CENTS: f64 = 0.001;

fn table(cal: Calibration, section: Section, ceiling: f64) {
    use ms20::hi::vco_expo::{CV_GRID, EXP_GRID, Table};
    let id = section.id();
    let mut worst: f64 = 0.0;
    let mut at = (0.0, 0.0, 0.0);
    for sections in [1usize, 8] {
        let panel = panel(section, sections);
        let t0 = std::time::Instant::now();
        let table = Table::new(section, &panel, &cal).expect("table");
        let built = t0.elapsed().as_secs_f64();
        let mut model = Converter::new(section, &panel, &cal).expect("converter");
        for j in (0..EXP_GRID.2 - 1).step_by(8) {
            let exp = EXP_GRID.0 + (j as f64 + 0.5) * EXP_GRID.1;
            for k in (3..CV_GRID.2 - 1).step_by(3) {
                let cv = CV_GRID.0 + (k as f64 + 0.5) * CV_GRID.1;
                let direct = model.current(cv, exp, 10.5).expect("solve");
                // Within the core map's currents: above them the cascode leaves saturation
                // against its drain resistor's drop near 1 mA, a corner the table does not follow.
                if !(ms20::hi::vco_core::I_MIN..=ms20::hi::vco_core::I_MAX).contains(&direct) {
                    continue;
                }
                let cents = 1200.0 * libm::log2(table.current(cv, exp) / direct);
                assert!(cents.is_finite());
                if cents.abs() > worst {
                    worst = cents.abs();
                    at = (cv, exp, direct);
                }
            }
        }
        eprintln!(
            "{id} {sections} sections: table built in {built:.2} s; worst so far {worst:.5} cent at {at:?}"
        );
    }
    assert!(worst <= ceiling, "{id}: {worst} cent");
}

#[test]
fn vco1_converter_table_matches_its_offline_solve() {
    table(OLD, Section::Vco1, TABLE_CEILING_CENTS);
}

#[test]
fn vco2_converter_table_matches_its_offline_solve() {
    table(OLD, Section::Vco2, TABLE_CEILING_CENTS);
}

/// The same figures and ceilings on 2026-11-23.
#[test]
fn ref23_vco1_converter_table_matches_its_offline_solve() {
    table(NEW, Section::Vco1, TABLE_CEILING_CENTS);
}

#[test]
fn ref23_vco2_converter_table_matches_its_offline_solve() {
    table(NEW, Section::Vco2, TABLE_CEILING_CENTS);
}
