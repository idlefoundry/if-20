//! Each VCO's pitch from its CV in real time (the converter's table, `hi::vco_expo::Table`,
//! driving the core with its buffer and cascode, `hi::vco_core` at `Boundary::Core` for VCO 1 and
//! `Boundary::Loaded`, with the buffer's real load, for VCO 2) against
//! ngspice's whole VCO section (converter, core, shapers) driven by an ideal CV at the keyboard's
//! C-1 to C-4 (the calibration's KBD CV OUT readings, 1.05 to 8.38 V) at every scale, with
//! `exp_control` at 0 V, on both hardware references' calibrations (2026-11-23's R55 and R69 in
//! VCO 2's section, R10 402 kohm and the PWM IN normal in VCO 1's).

mod common;

use common::{NEW, OLD};
use ms20::calibration::Calibration;
use ms20::hi::{
    vco_core::CoreMap,
    vco_expo::Table,
    vco_prep::{self, Boundary},
};
use ms20_circuit::{Panel, part::Section};
use std::fmt::Write;
/// The keyboard's C-1 to C-4 (`docs/work/calibration-2-evidence.json`, KBD CV OUT).
const KEYS: [f64; 4] = [
    1.046_053_959_761_812_4,
    2.094_121_552_509_382,
    4.191_404_469_946_772_5,
    8.379_586_329_380_327,
];
const PERIODS: usize = 8;
const SETTLE: usize = 3;
/// When the saved window starts, s.
const SETTLED: f64 = 0.5;
/// Ceilings a little above the first figures over all 16 cases a section (2026-11-09; 13 of the
/// 32 references run by hand on the Windows machine, `docs/realtime/rt-vco-hi-2/sections-32/`):
/// VCO 1 at the core boundary +0.012 to +0.029 cent (0.05 kept until its load is built), VCO 2
/// loaded -0.0059 to +0.0106 cent.
const CEILINGS_CENTS: [f64; 2] = [0.05, 0.012];

fn rounded(v: f64) -> f64 {
    format!("{v:.6e}").parse().expect("a number")
}

/// 2026-11-23's case left out: VCO 1 with 1 section at C-4. ngspice 47 on the Linux workstation (KLU) stops
/// that section at 22.05 ms with "timestep too small" at Q5 (as in `shapers`, whose VCO 1 deck at
/// C-4 is this one); the reference's solver is not changed to make it run. VCO 1's converter and
/// core are the same parts on both builds (`vco_expo`, `vco_core`).
const LEFT_OUT_23: [(Section, usize, f64); 1] = [(Section::Vco1, 1, KEYS[3])];

fn check(cal: Calibration, section: Section, ceilings: [f64; 2]) {
    let left_out: &[(Section, usize, f64)] = if cal == NEW { &LEFT_OUT_23 } else { &[] };
    let Some(ng) = plugin_kit_spice::for_test("VCO pitch against ngspice") else {
        return;
    };
    let id = section.id();
    // The decks' lengths come from the core boundary's map (so the reference runs are shared);
    // the model's period from each section's own boundary.
    let named = CoreMap::shared_at(section, &cal, Boundary::Core).expect("map");
    let (boundary, ceiling) = match section {
        Section::Vco2 => (Boundary::Loaded, ceilings[1]),
        _ => (Boundary::Core, ceilings[0]),
    };
    let map = CoreMap::shared_at(section, &cal, boundary).expect("map");
    let cache = common::target_dir().join("rt-vco-hi-2/pitch");
    let mut cases = Vec::new();
    for sections in [1usize, 2, 4, 8] {
        let mut panel = Panel::default();
        if section == Section::Vco1 {
            panel.range_one = sections;
        } else {
            panel.range_two = sections;
        }
        let table = Table::new(section, &panel, &cal).expect("table");
        for cv in KEYS {
            if left_out.contains(&(section, sections, cv)) {
                eprintln!("{id} {sections} sections, {cv:.4} V: left out on this calibration");
                continue;
            }
            cases.push((sections, panel, cv, table.current(cv, 0.0)));
        }
    }
    let measured: Vec<(usize, f64, f64, f64)> = std::thread::scope(|s| {
        let handles: Vec<_> = cases
            .iter()
            .map(|&(sections, panel, cv, current)| {
                let (ng, map, named, cache, cal) = (&ng, &map, &named, &cache, &cal);
                s.spawn(move || {
                    let period = named.period(current);
                    let typed =
                        ms20_circuit::circuit::section_with(section, &panel, &cal.trims, cal.build)
                            .expect("section");
                    // Jammy's SPARSE build loses convergence during this VCO 1 reset.
                    // KLU resolves it on the original time grid (shapers-jammy-report.md).
                    let linear_solver =
                        if cal == &OLD && section == Section::Vco1 && sections == 1 && cv == KEYS[2] {
                            "klu "
                        } else {
                            ""
                        };
                    let mut deck = format!(
                        "MS-20 {id} section, ideal CV; Linux workstation\n.temp 25\n.options {linear_solver}method=gear maxord=2 reltol=1e-6 abstol=1e-14 vntol=1e-9 chgtol=1e-18 trtol=1\n"
                    );
                    deck.push_str(&ms20_lab::models::library());
                    for (rail, volts) in ms20_circuit::circuit::RAILS {
                        writeln!(deck, "v_{rail} {rail} 0 {volts}").expect("string");
                    }
                    deck.push_str(&ms20_lab::netlist::elements(&typed).expect("netlist"));
                    writeln!(
                        deck,
                        "v_cv {id}_cv 0 {cv:.15e}\nv_exp exp_control 0 0\ni_kick 0 {id}_ramp PWL(0 0 1u 0 1.01u 1u 1.02u 1u 1.03u 0)\n.save v({id}_ramp)"
                    )
                    .expect("string");
                    // Measured after 0.5 s, when C1's or C12's coupling into the saw output's load
                    // (0.1 s) has settled; only that window is saved.
                    let stop = rounded(SETTLED + period * (SETTLE + PERIODS + 1) as f64);
                    let step = rounded(period / 2000.0);
                    let plot = ms20_lab::power::run_cached(
                        ng,
                        &deck,
                        &[&format!("tran {step:.6e} {stop:.6e} {SETTLED:.6e} {step:.6e}")],
                        cache,
                    )
                    .expect("ngspice section")
                    .remove(0);
                    let t0 = plot.get("time").and_then(|t| t.first().copied()).expect("time");
                    assert!((t0 - SETTLED).abs() < step, "the saved window starts at {t0}");
                    let t = plot.get("time").expect("time");
                    assert!(
                        t.last().is_some_and(|l| *l >= stop - 1e-12)
                            && t.windows(2).all(|w| w[1] > w[0] && w[1] - w[0] <= step * (1.0 + 1e-8))
                            && plot.get(&format!("{id}_ramp")).is_some_and(|y| y.iter().all(|v| v.is_finite())),
                        "finite complete section"
                    );
                    let t = plot.get("time").expect("time");
                    let y = plot.get(&format!("{id}_ramp")).expect("ramp");
                    let c = plugin_kit_spice::crossings(t, y, vco_prep::MID, false);
                    assert!(c.len() > PERIODS + SETTLE, "{} crossings", c.len());
                    let reference = (c[c.len() - 1] - c[c.len() - 1 - PERIODS]) / PERIODS as f64;
                    (sections, cv, map.period(current), reference)
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().expect("case"))
            .collect()
    });
    let mut worst: f64 = 0.0;
    for (sections, cv, period, reference) in measured {
        let cents = 1200.0 * libm::log2(reference / period);
        assert!(cents.is_finite());
        eprintln!(
            "{id} {sections} sections, {cv:.4} V: {:.4} Hz, ngspice {:.4} Hz, {cents:+.5} cents",
            1.0 / period,
            1.0 / reference
        );
        worst = worst.max(cents.abs());
    }
    eprintln!("{id}: pitch from the CV within {worst:.5} cent of ngspice's section");
    assert!(worst <= ceiling, "{id}: {worst} cent");
}

#[test]
fn vco1_pitch_from_its_cv_matches_ngspice_at_every_scale() {
    check(OLD, Section::Vco1, CEILINGS_CENTS);
}

#[test]
fn vco2_pitch_from_its_cv_matches_ngspice_at_every_scale() {
    check(OLD, Section::Vco2, CEILINGS_CENTS);
}

/// The same figures and ceilings on 2026-11-23 (VCO 1's 15 cases, `LEFT_OUT_23`).
#[test]
fn ref23_vco1_pitch_from_its_cv_matches_ngspice_at_every_scale() {
    check(NEW, Section::Vco1, CEILINGS_CENTS);
}

#[test]
fn ref23_vco2_pitch_from_its_cv_matches_ngspice_at_every_scale() {
    check(NEW, Section::Vco2, CEILINGS_CENTS);
}
