//! MASTER TUNE (the `exp_control` bus, `hi::total::Bus`, loaded by both converters' base
//! currents) and VCO 2's PITCH (a shift of `exp_control` through `vco_expo::Table::shift`, the
//! tables built at the default panel) against ngspice's operating point of the total modulation
//! section with both converters and their cascodes, ideal CVs at the keyboard's C-3 (4.19 V) and
//! the ramps held at 10.5 V, on both hardware references' calibrations (2026-11-23's R55, 36 kohm,
//! about doubles PITCH's shift).

mod common;

use common::{NEW, OLD};
use ms20::calibration::Calibration;
use ms20::hi::{
    total::Bus,
    vco_expo::{self, Table},
};
use ms20_circuit::{Panel, circuit, part::Section};
use std::fmt::Write;

const CV: f64 = 4.191_404_469_946_772_5;
/// A ceiling a little above the first figure (2026-11-09, Linux workstation: within 0.0027 cent, at
/// PITCH's ends, where its shift of `exp_control` is about +-20 mV).
const CEILING_CENTS: f64 = 0.004;
/// 2026-11-23, a recorded shortfall: within 0.0060 cent (Linux workstation, 2026-11-24), at PITCH 0. R55 at
/// 36 kohm makes PITCH's shift of `exp_control` +-41.5 mV, against +-20.0 mV, and the shift's error
/// grows with it (0.145 cent a volt, against 0.135). The cause, by experiment
/// (`docs/work/reference-2026-11-23-vco-merge-evidence/probe-pitch-own-table.log`): PITCH enters as
/// a shift against a table built at PITCH 0.5; a table built at each case's own panel is within
/// 0.00006 cent on both builds. Still 16 times inside the brief's 0.1 cent.
const CEILING_23_CENTS: f64 = 0.007;

#[test]
fn master_tune_and_pitch_match_ngspice() {
    check(OLD, CEILING_CENTS);
}

/// The same figure on 2026-11-23, with its recorded ceiling.
#[test]
fn ref23_master_tune_and_pitch_match_ngspice() {
    check(NEW, CEILING_23_CENTS);
}

fn check(cal: Calibration, ceiling: f64) {
    let Some(ng) = plugin_kit_spice::for_test("MASTER TUNE and PITCH against ngspice") else {
        return;
    };
    let home = Panel::default();
    let t1 = Table::new(Section::Vco1, &home, &cal).expect("table");
    let t2 = Table::new(Section::Vco2, &home, &cal).expect("table");
    let cache = common::target_dir().join("rt-vco-hi-2/controls");
    let cases = [
        (0.0, 0.5),
        (0.25, 0.5),
        (0.5, 0.5),
        (0.75, 0.5),
        (1.0, 0.5),
        (0.5, 0.0),
        (0.5, 0.25),
        (0.5, 0.75),
        (0.5, 1.0),
    ];
    let mut worst: f64 = 0.0;
    for (master, interval) in cases {
        let mut panel = home;
        panel.master_tune = master;
        panel.interval = interval;
        let mut parts =
            circuit::section_with(Section::TotalModulation, &panel, &cal.trims, cal.build)
                .expect("total");
        for section in [Section::Vco1, Section::Vco2] {
            parts.extend(vco_expo::parts(section, &panel, &cal).expect("converter"));
        }
        let mut deck = String::from(
            "MS-20 MASTER TUNE and PITCH into both converters, operating point; Linux workstation\n.temp 25\n.options reltol=1e-6 abstol=1e-15 vntol=1e-9\n",
        );
        deck.push_str(&ms20_lab::models::library());
        for (rail, volts) in circuit::RAILS {
            writeln!(deck, "v_{rail} {rail} 0 {volts}").expect("string");
        }
        deck.push_str(&ms20_lab::netlist::elements(&parts).expect("netlist"));
        writeln!(
            deck,
            "v_mg mg_triangle 0 0\nv_eg eg1_vco 0 0\nv_cv1 vco1_cv 0 {CV:e}\nv_cv2 vco2_cv 0 {CV:e}\nv_ramp1 vco1_ramp 0 10.5\nv_ramp2 vco2_ramp 0 10.5"
        )
        .expect("string");
        let plot = ms20_lab::power::run_cached(&ng, &deck, &["op"], &cache)
            .expect("ngspice operating point")
            .remove(0);
        let v = |n: &str| plot.get(n).and_then(|v| v.first().copied()).expect("node");
        let (r1, r2) = (
            (v("vco1_ramp") - v("vco1_sink_drain")) / 1e4,
            (v("vco2_ramp") - v("vco2_sink_drain")) / 1e4,
        );
        let bus = Bus::new(&panel, &cal).expect("bus");
        let base = bus.bases(t1.input(CV), t2.input(CV));
        let shift2 = t2.shift(Section::Vco2, &panel, &cal).expect("shift");
        let shift1 = t1.shift(Section::Vco1, &panel, &cal).expect("shift");
        let m1 = t1.current(CV, base + shift1);
        let m2 = t2.current(CV, base + shift2);
        let f = [1200.0 * libm::log2(m1 / r1), 1200.0 * libm::log2(m2 / r2)];
        assert!(f.iter().all(|x| x.is_finite()));
        eprintln!(
            "MASTER TUNE {master}, PITCH {interval}: exp_control {:.6e} V (model {base:.6e}); VCO 1 {:+.5} cents, VCO 2 {:+.5} cents",
            v("exp_control"),
            f[0],
            f[1]
        );
        worst = worst.max(f[0].abs()).max(f[1].abs());
    }
    eprintln!("MASTER TUNE and PITCH within {worst:.5} cent of ngspice");
    assert!(worst <= ceiling);
}
