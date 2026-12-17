//! Rejection evidence for a reset subtotal. No complete oscillator is certified here. Its parts are
//! the same on both hardware references' calibrations (`vco_core`'s
//! `the_cores_networks_are_the_same_on_both_builds`), so it runs on 2026-11-06's only.

mod common;

use ms20::calibration::Calibration;
use ms20::hi::vco_reset::{Reset, parts};
use ms20_circuit::part::Section;
use plugin_kit_spice::Ngspice;
use std::{fmt::Write, path::PathBuf};

const STOP: f64 = 0.04;

fn current(t: f64, sink: f64) -> f64 {
    let kick = if t <= 0.001 {
        0.0
    } else if t < 0.00101 {
        (t - 0.001) / 1e-5
    } else if t <= 0.00102 {
        1.0
    } else if t < 0.00103 {
        (0.00103 - t) / 1e-5
    } else {
        0.0
    };
    sink - 1e-6 * kick
}

fn reference(ng: &Ngspice) -> plugin_kit_spice::Plot {
    let typed = parts(Section::Vco1, &Calibration::REFERENCE_2026_11_06).expect("reset parts");
    let mut deck = String::from(
        "MS-20 reset subtotal, ideal supplied current; Linux workstation\n.temp 25\n.options method=gear maxord=2\n",
    );
    deck.push_str(&ms20_lab::models::library());
    for (rail, volts) in ms20_circuit::circuit::RAILS {
        writeln!(deck, "v_{rail} {rail} 0 {volts}").expect("string");
    }
    deck.push_str(&ms20_lab::netlist::elements(&typed).expect("typed netlist"));
    deck.push_str("i_sink vco1_ramp 0 2e-5\ni_kick 0 vco1_ramp PWL(0 0 1m 0 1.01m 1u 1.02m 1u 1.03m 0)\n.save v(vco1_ramp)\n");
    let cache = std::env::var_os("MS20_RESET_CACHE")
        .map(PathBuf::from)
        .unwrap_or_else(|| common::target_dir().join("rt-vco-hi/reset"));
    ms20_lab::power::run_cached(ng, &deck, &["tran 100n 40m 0 100n"], &cache)
        .expect("ngspice reset")
        .remove(0)
}

#[test]
fn supplied_current_reset_is_rejected_at_its_cap() {
    let Some(ng) = plugin_kit_spice::for_test("VCO reset subtotal rejection") else {
        return;
    };
    let reference = reference(&ng);
    ms20_lab::audio::validate_with_step(&reference, STOP, 100e-9)
        .expect("finite complete reference");
    let pitch = ms20_lab::measurements::ramp_pitch(&reference, "vco1_ramp", 0.01, STOP)
        .expect("ngspice's reset runs");
    eprintln!("ngspice subtotal only: {pitch}");
    for (label, rate, windowed, first_cap) in [
        ("4x with junction limiting", 192_000.0, false, None),
        ("64x with junction limiting", 3_072_000.0, false, Some(135)),
        (
            "4x with a 512-times-finer window",
            192_000.0,
            true,
            Some(49),
        ),
    ] {
        let mut model = Reset::new(
            Section::Vco1,
            &Calibration::REFERENCE_2026_11_06,
            rate,
            20e-6,
        )
        .expect("reset model");
        if windowed {
            model = model.with_event_windows();
        }
        let mut failure = None;
        for n in 1..=(STOP * rate).round() as usize {
            match model.step(current(n as f64 / rate, 20e-6)) {
                Ok(v) => assert!(v.is_finite()),
                Err(e) => {
                    failure = Some((n, e));
                    break;
                }
            }
        }
        let (sample, error) =
            failure.expect("this rejected method must not silently become accepted");
        eprintln!(
            "{label}, host/native-call {sample}: {error}; {:?}",
            model.counters()
        );
        assert_eq!(model.counters().capped, 1, "one failed solve is counted");
        if let Some(expected) = first_cap {
            assert_eq!(model.counters().steps, expected);
        }
        let stopped = model.counters();
        assert!(
            model.step(20e-6).is_err(),
            "a failed model must stay rejected"
        );
        assert_eq!(stopped, model.counters(), "no processing after a failure");
    }
}
