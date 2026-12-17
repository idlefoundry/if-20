//! ngspice at RELTOL 1e-6 and VNTOL 1e-9, ABSTOL, CHGTOL and TRTOL at their defaults: tighter, it
//! stops at the key's 10 us edge ("timestep too small" at Q5 or J23, ITL4 100 or not).
//!
//! The keyboard's steady CV at a held key into both VCOs' converters (`hi::keyboard::Keys` and
//! `hi::vco_expo::Table`) against ngspice's whole keyboard section (its trigger and hold logic
//! included) with both converters, their cascodes and J24 attached: the key pressed at 1 ms, the
//! state read at 30 ms. The ramps are held at 10.5 V, `exp_control` at 0, at the default scales,
//! on both hardware references' calibrations (2026-11-23's C6 and R55 among the parts).

mod common;

use common::{NEW, OLD};
use ms20::calibration::Calibration;
use ms20::hi::{
    keyboard::Keys,
    vco_expo::{self, Table},
};
use ms20_circuit::{
    Panel,
    circuit::{self, keyboard::Ladder},
    part::Section,
};
use std::fmt::Write;

const KEYS: [usize; 7] = [0, 6, 12, 18, 24, 30, 36];
/// A ceiling a little above the first figure (2026-11-09, Linux workstation: `vco1_cv` within 52 nV, both
/// VCOs' currents within 0.00012 cent at seven keys).
const CEILING_CENTS: f64 = 0.0003;

#[test]
fn keyboard_cv_into_both_converters_matches_ngspice() {
    check(OLD, CEILING_CENTS);
}

/// The same figure and ceiling on 2026-11-23.
#[test]
fn ref23_keyboard_cv_into_both_converters_matches_ngspice() {
    check(NEW, CEILING_CENTS);
}

fn check(cal: Calibration, ceiling: f64) {
    let Some(ng) = plugin_kit_spice::for_test("keyboard CV against ngspice") else {
        return;
    };
    let panel = Panel::default();
    let t1 = Table::new(Section::Vco1, &panel, &cal).expect("table");
    let t2 = Table::new(Section::Vco2, &panel, &cal).expect("table");
    let keys = Keys::new(&panel, &cal, [&t1, &t2]).expect("keys");
    let cache = common::target_dir().join("rt-vco-hi-2/keyboard");
    let results: Vec<(usize, f64, f64, f64)> = std::thread::scope(|s| {
        let handles: Vec<_> = KEYS
            .iter()
            .map(|&key| {
                let (ng, cache, cal) = (&ng, &cache, &cal);
                s.spawn(move || {
                    let mut parts = circuit::keyboard::parts_for_keys_built(
                        &panel,
                        &cal.trims,
                        Ladder::DrawingRegular18,
                        &[key],
                        cal.build.tapers,
                        cal.build.hold_cap,
                    );
                    for section in [Section::Vco1, Section::Vco2] {
                        parts.extend(vco_expo::parts(section, &panel, cal).expect("converter"));
                    }
                    parts.extend(
                        circuit::section_with(Section::Vco2, &panel, &cal.trims, cal.build)
                            .expect("vco2")
                            .into_iter()
                            .filter(|p| p.refdes == "J24.normal"),
                    );
                    let mut deck = String::from(
                        "MS-20 keyboard CV into both converters; Linux workstation\n.temp 25\n.options method=gear maxord=2 reltol=1e-6 vntol=1e-9\n",
                    );
                    deck.push_str(&ms20_lab::models::library());
                    for (rail, volts) in circuit::RAILS {
                        writeln!(deck, "v_{rail} {rail} 0 {volts}").expect("string");
                    }
                    deck.push_str(&ms20_lab::netlist::elements(&parts).expect("netlist"));
                    deck.push_str("v_key key_pressed 0 PWL(0 0 1m 0 1.01m 5)\nr_fixture_trigger keyboard_trigger 0 1e6\nr_fixture_normal keyboard_normal_trigger 0 1e6\nv_exp exp_control 0 0\nv_ramp1 vco1_ramp 0 10.5\nv_ramp2 vco2_ramp 0 10.5\n.save v(vco1_cv) v(vco1_ramp) v(vco1_sink_drain) v(vco2_ramp) v(vco2_sink_drain)\n");
                    let plot = ms20_lab::power::run_cached(ng, &deck, &["tran 10u 30m 0 10u"], cache)
                        .expect("ngspice keyboard")
                        .remove(0);
                    ms20_lab::audio::validate_with_step(&plot, 0.03, 10e-6).expect("complete keyboard run");
                    let last = |n: &str| *plot.get(n).expect("vector").last().expect("a value");
                    (
                        key,
                        last("vco1_cv"),
                        (last("vco1_ramp") - last("vco1_sink_drain")) / 1e4,
                        (last("vco2_ramp") - last("vco2_sink_drain")) / 1e4,
                    )
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().expect("key"))
            .collect()
    });
    let mut worst: [f64; 3] = [0.0; 3];
    for (key, cv, i1, i2) in results {
        let (c1, c2) = keys.cvs(keys.buffered[key]);
        let f = [
            c1 - cv,
            1200.0 * libm::log2(t1.current(c1, 0.0) / i1),
            1200.0 * libm::log2(t2.current(c2, 0.0) / i2),
        ];
        assert!(f.iter().all(|v| v.is_finite()));
        eprintln!(
            "key {key}: vco1_cv {cv:.7} V ({:+.2e} V); VCO 1 {:+.5} cents, VCO 2 {:+.5} cents",
            f[0], f[1], f[2]
        );
        for (w, v) in worst.iter_mut().zip(f) {
            *w = w.max(v.abs());
        }
    }
    eprintln!(
        "worst: CV {:.2e} V, VCO 1 {:.5} cent, VCO 2 {:.5} cent",
        worst[0], worst[1], worst[2]
    );
    assert!(worst[1] <= ceiling && worst[2] <= ceiling);
}
