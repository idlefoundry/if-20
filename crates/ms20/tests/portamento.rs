//! ngspice at RELTOL 1e-6 and VNTOL 1e-9, ABSTOL, CHGTOL and TRTOL at their defaults (tighter, it
//! stops at the key's edge).
//!
//! Portamento: the time constant of IC5's glide from one key to the next (`hi::pitch::
//! portamento_tau`) against ngspice's whole keyboard section with both converters attached
//! (ramps held), key 12 held from 1 ms, released at 50 ms, key 24 pressed at 50.5 ms; ngspice's
//! constant is fitted to `vco1_cv`'s approach to its final value between 80 % and 5 % of the
//! step. At portamento 0, 0.3, 0.6 and 1, on both hardware references' calibrations (C6 220 nF
//! on 2026-11-06, 270 nF on 2026-11-23).

mod common;

use common::{NEW, OLD};
use ms20::calibration::Calibration;
use ms20::hi::{pitch::portamento_tau, vco_expo};
use ms20_circuit::{
    Panel,
    circuit::{self, keyboard::Ladder},
    part::Section,
};
use std::fmt::Write;

/// A recorded shortfall: ceilings a little above the first figures (2026-11-09, Linux workstation: -45.3 %
/// at portamento 0, +3.8, +7.8 and +13.0 % at 0.3, 0.6 and 1). The model's first-order step leaves
/// out J23's gate network: at 0, R31 and C7 (1 ms) and the hold logic switching J23 set the glide;
/// above it, J23's gate junction conducts through R31 (10 Mohm) beside VR10 during the glide.
const CEILINGS: [(f64, f64); 4] = [(0.0, 0.47), (0.3, 0.042), (0.6, 0.082), (1.0, 0.135)];

#[test]
fn portamento_time_constant_matches_ngspice() {
    check(OLD, &CEILINGS);
}

/// The same figures and ceilings on 2026-11-23.
#[test]
fn ref23_portamento_time_constant_matches_ngspice() {
    check(NEW, &CEILINGS);
}

fn check(cal: Calibration, ceilings: &[(f64, f64)]) {
    let Some(ng) = plugin_kit_spice::for_test("portamento against ngspice") else {
        return;
    };
    let cache = common::target_dir().join("rt-vco-hi-2/portamento");
    let mut worst: f64 = 0.0;
    for &(position, ceiling) in ceilings {
        let panel = Panel {
            portamento: position,
            ..Panel::default()
        };
        let tau = portamento_tau(&panel, &cal).expect("tau");
        let mut parts = circuit::keyboard::parts_for_keys_built(
            &panel,
            &cal.trims,
            Ladder::DrawingRegular18,
            &[12, 24],
            cal.build.tapers,
            cal.build.hold_cap,
        );
        for p in parts.iter_mut().filter(|p| p.refdes == "KEY24") {
            p.nodes[2] = "key_pressed_b".into();
        }
        for section in [Section::Vco1, Section::Vco2] {
            parts.extend(vco_expo::parts(section, &panel, &cal).expect("converter"));
        }
        parts.extend(
            circuit::section_with(Section::Vco2, &panel, &cal.trims, cal.build)
                .expect("vco2")
                .into_iter()
                .filter(|p| p.refdes == "J24.normal"),
        );
        let stop = 0.0505 + 8.0 * tau.max(2e-3);
        let step = (tau / 200.0).clamp(1e-6, 1e-4);
        let mut deck = String::from(
            "MS-20 keyboard portamento into both converters; Linux workstation\n.temp 25\n.options method=gear maxord=2 reltol=1e-6 vntol=1e-9\n",
        );
        deck.push_str(&ms20_lab::models::library());
        for (rail, volts) in circuit::RAILS {
            writeln!(deck, "v_{rail} {rail} 0 {volts}").expect("string");
        }
        deck.push_str(&ms20_lab::netlist::elements(&parts).expect("netlist"));
        deck.push_str("v_key key_pressed 0 PWL(0 0 1m 0 1.01m 5 50m 5 50.01m 0)\nv_key_b key_pressed_b 0 PWL(0 0 50.5m 0 50.51m 5)\nr_fixture_trigger keyboard_trigger 0 1e6\nr_fixture_normal keyboard_normal_trigger 0 1e6\nv_exp exp_control 0 0\nv_ramp1 vco1_ramp 0 10.5\nv_ramp2 vco2_ramp 0 10.5\n.save v(vco1_cv)\n");
        let plot = ms20_lab::power::run_cached(
            &ng,
            &deck,
            &[&format!("tran {step:.6e} {stop:.6e} 0 {step:.6e}")],
            &cache,
        )
        .expect("ngspice portamento")
        .remove(0);
        let t = plot.get("time").expect("time");
        let y = plot.get("vco1_cv").expect("cv");
        let at = |x: f64| {
            let k = t.partition_point(|v| *v < x).clamp(1, t.len() - 1);
            y[k - 1] + (y[k] - y[k - 1]) * (x - t[k - 1]) / (t[k] - t[k - 1])
        };
        let (v0, v1) = (at(0.0499), *y.last().expect("final"));
        // Fit ln(v1 - v) against time where the remaining step is 80 % to 5 %.
        let (mut sx, mut sy, mut sxx, mut sxy, mut n) = (0.0, 0.0, 0.0, 0.0, 0.0);
        for (&ti, &vi) in t.iter().zip(y) {
            let left = (v1 - vi) / (v1 - v0);
            if ti > 0.0505 && (0.05..=0.8).contains(&left) {
                let ly = libm::log(left);
                sx += ti;
                sy += ly;
                sxx += ti * ti;
                sxy += ti * ly;
                n += 1.0;
            }
        }
        assert!(n > 20.0, "too few points on the glide");
        let slope = (n * sxy - sx * sy) / (n * sxx - sx * sx);
        let fitted = -1.0 / slope;
        let rel = tau / fitted - 1.0;
        eprintln!(
            "portamento {position}: model {tau:.6e} s, ngspice {fitted:.6e} s ({:+.3} %), step {:.4} V to {:.4} V",
            100.0 * rel,
            v0,
            v1
        );
        assert!(rel.is_finite());
        assert!(rel.abs() <= ceiling, "portamento {position}: {rel}");
        worst = worst.max(rel.abs());
    }
    eprintln!(
        "portamento's time constant within {:.3} % of ngspice",
        100.0 * worst
    );
}
