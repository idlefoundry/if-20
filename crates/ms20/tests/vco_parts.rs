//! The VCO HI models read each hardware reference's own parts through its calibration: the parts
//! 2026-11-23 changes for the VCOs (R55 36 kohm in VCO 2's converter, C6 270 nF in the keyboard,
//! R69 19.8 kohm at VCO 2's pulse threshold; the PWM IN normal is `shapers`'
//! `the_pw_reference_is_the_builds`). The ngspice tests of the converter and of MASTER TUNE and
//! PITCH build their decks from the model's own `vco_expo::parts`, so they cannot see a model that
//! ignores its calibration; this test can. No ngspice.

mod common;

use common::{NEW, OLD};
use ms20::calibration::Calibration;
use ms20::hi::{keyboard, pitch::portamento_tau, shapers::Shapers, vco_expo};
use ms20_circuit::{
    Panel,
    part::{Kind, Part, Section},
};

fn value(parts: &[Part], name: &str) -> f64 {
    match parts.iter().find(|p| p.refdes == name).map(|p| &p.kind) {
        Some(Kind::R(v) | Kind::C(v) | Kind::Ce(v)) => *v,
        other => panic!("{name}: {other:?}"),
    }
}

#[test]
fn the_vco_models_read_each_builds_parts() {
    let panel = Panel::default();
    for (cal, r55, c6, r69) in [(OLD, 75e3, 220e-9, 20e3), (NEW, 36e3, 270e-9, 19.8e3)] {
        let converter = vco_expo::parts(Section::Vco2, &panel, &cal).expect("converter");
        assert_eq!(value(&converter, "R55"), r55, "VCO 2's converter");
        let cv = keyboard::cv_parts(&panel, &cal, 12).expect("keyboard");
        assert_eq!(value(&cv, "C6"), c6, "the keyboard's CV path");
        // VCO 2's comparator reference: R70 100 kohm over R69 from 15 V, moved about 1 mV by the
        // input's bias current through the divider's 17 kohm. The two builds' dividers differ by 21 mV.
        let sh = Shapers::new(Section::Vco2, &panel, &cal, 48_000.0).expect("shapers");
        let (reference, ..) = sh.comparator_levels();
        let divider = 15.0 * r69 / (100e3 + r69);
        eprintln!("R69 {r69}: reference {reference:.6} V, divider {divider:.6} V");
        assert!((reference - divider).abs() < 2e-3, "{reference} V");
    }
    // Portamento's time constant is (R30 + VR10 + J23's channel) C6: only C6 differs.
    for position in [0.0, 0.5, 1.0] {
        let p = Panel {
            portamento: position,
            ..panel
        };
        let tau = |cal: &Calibration| portamento_tau(&p, cal).expect("tau");
        let ratio = tau(&NEW) / tau(&OLD);
        eprintln!("portamento {position}: 2026-11-23 over 2026-11-06 {ratio:.12}");
        assert!((ratio - 270.0 / 220.0).abs() < 1e-12, "{ratio}");
    }
}
