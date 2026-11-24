//! VCO 1's PW reference (`ms20::hi::pw`) against ngspice 47's operating point of the same parts as
//! the lab netlists them (`ms20_lab::netlist::elements`, its device library and rails): the divider,
//! the PWM IN normal where the build has it, VR9, R12 and IC2.a, IC2.a's inverting input (the saw)
//! held at 0 V. On 2026-11-23 through the jack's normal (R10 402 kΩ and its switched contact), on
//! 2026-11-06 the drawn divider. DC transfers to four significant digits (the brief's).

use ms20::calibration::Calibration;
use ms20::hi::pw;
use ms20_circuit::{Panel, circuit, part::Section};
use std::fmt::Write;

#[test]
fn pw_reference_matches_ngspice_on_both_calibrations() {
    let Some(ng) = plugin_kit_spice::for_test("PW reference") else {
        return;
    };
    let mut worst = 0.0f64;
    for (cal, name) in [
        (Calibration::REFERENCE_2026_11_06, "2026-11-06"),
        (Calibration::REFERENCE_2026_11_23, "2026-11-23"),
    ] {
        for pw_fraction in [0.0, 0.5, 0.9] {
            let panel = Panel {
                pulse_width: pw_fraction,
                ..Panel::default()
            };
            let model = pw::reference(&cal, &panel).expect("model");
            let typed = cal.parts(&[Section::Vco1], &panel).expect("VCO 1");
            let subset: Vec<_> = typed
                .iter()
                .filter(|p| pw::PARTS.contains(&p.refdes.as_str()) || p.refdes == "IC2.a")
                .cloned()
                .collect();
            assert_eq!(subset.len(), if cal.build.pwm_in.jack() { 6 } else { 5 });
            let ic2 = subset.iter().find(|p| p.refdes == "IC2.a").expect("IC2.a");
            let mut deck = String::from("PW reference\n.temp 25\n");
            deck.push_str(&ms20_lab::models::library_for(cal.build));
            for (rail, volts) in circuit::RAILS {
                writeln!(deck, "v_rail_{rail} {rail} 0 {volts}").expect("string");
            }
            deck.push_str(&ms20_lab::netlist::elements(&subset).expect("netlist"));
            writeln!(deck, "v_test_saw {} 0 0", ic2.nodes[1]).expect("string");
            let tight = format!("{deck}.options reltol=1e-6 vntol=1e-9\n.end\n");
            let work = std::env::temp_dir().join(format!(
                "ms20-pw-reference-{name}-{pw_fraction}-{}",
                std::process::id()
            ));
            std::fs::create_dir_all(&work).expect("run directory");
            let plots = ng
                .run(&tight, &["op"], &work)
                .expect("ngspice's operating point");
            let get = |n: &str| {
                let v = plots[0]
                    .get(n)
                    .or_else(|| plots[0].get(&format!("v({n})")))
                    .unwrap_or_else(|| panic!("ngspice has no {n}"));
                assert_eq!(v.len(), 1);
                assert!(v[0].is_finite());
                v[0]
            };
            let (top, threshold) = (get("vco1_pw_reference"), get("vco1_pw_wiper"));
            let rel = |m: f64, g: f64| ((m - g) / g).abs();
            let (et, ew) = (
                rel(model.top, top),
                rel(model.threshold, threshold.max(1e-3)),
            );
            eprintln!(
                "{name} PW {pw_fraction}: top {:.6} V against ngspice {top:.6} ({et:.2e}); threshold {:.6} V against {threshold:.6} ({ew:.2e})",
                model.top, model.threshold
            );
            worst = worst.max(et).max(if threshold > 1e-3 { ew } else { 0.0 });
            let _ = std::fs::remove_dir_all(&work);
        }
    }
    eprintln!("largest relative difference {worst:.2e}");
    assert!(worst < 1e-4, "{worst}");
}
