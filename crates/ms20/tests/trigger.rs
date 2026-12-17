//! The keyboard's trigger in real time (`hi::trigger`, at 48 kHz) against ngspice's whole keyboard
//! section (`hi::keyboard_deck::sequence_parts`, key 12, both converters' ladders, the decks'
//! 1 Mohm loads on both trigger outputs) at RELTOL 1e-6 and VNTOL 1e-9: key 12 down at 1 ms, up
//! at 20 ms, down again at 31 ms (C17 still 1.2 time constants from rest, so that edge comes
//! early) and up at 45 ms. Each edge is where the trigger output crosses 2.5 V. On both hardware
//! references' calibrations.

mod common;

use common::{NEW, OLD};
use ms20::calibration::Calibration;
use ms20::hi::{keyboard_deck, trigger::Trigger};
use ms20_circuit::{Panel, circuit};
use std::fmt::Write;

const RATE: f64 = 48_000.0;
const EVENTS: [(f64, bool); 4] = [(1e-3, true), (20e-3, false), (31e-3, true), (45e-3, false)];
const STOP: f64 = 60e-3;
/// Ceilings a little above the first figures (2026-11-09, Linux workstation).
const EDGE_US: f64 = 7.0;
const LEVEL_MV: f64 = 1.0;

fn edges(t: &[f64], y: &[f64]) -> Vec<(bool, f64)> {
    let mut out = Vec::new();
    for k in 1..t.len() {
        let (a, b) = (y[k - 1] - 2.5, y[k] - 2.5);
        if (a > 0.0) != (b > 0.0) {
            out.push((b > 0.0, t[k - 1] + (t[k] - t[k - 1]) * a / (a - b)));
        }
    }
    out
}

#[test]
fn trigger_matches_ngspice() {
    check(OLD, EDGE_US, LEVEL_MV);
}

/// The same figures and ceilings on 2026-11-23.
#[test]
fn ref23_trigger_matches_ngspice() {
    check(NEW, EDGE_US, LEVEL_MV);
}

fn check(cal: Calibration, edge_us: f64, level_mv: f64) {
    let Some(ng) = plugin_kit_spice::for_test("the trigger against ngspice") else {
        return;
    };
    let panel = Panel::default();
    let (parts, ladders) = keyboard_deck::sequence_parts(&panel, &cal, &[12]).expect("parts");
    let mut deck = String::from(
        "MS-20 keyboard trigger; Linux workstation\n.temp 25\n.options method=gear maxord=2 reltol=1e-6 vntol=1e-9\n",
    );
    deck.push_str(&ms20_lab::models::library());
    for (rail, volts) in circuit::RAILS {
        writeln!(deck, "v_{rail} {rail} 0 {volts}").expect("string");
    }
    deck.push_str(&ms20_lab::netlist::elements(&parts).expect("netlist"));
    for (k, (node, v, r)) in ladders.iter().enumerate() {
        writeln!(
            deck,
            "r_ladder{k} {node} ladder_sum{k} {r:e}\nv_ladder{k} ladder_sum{k} 0 {v:.15e}"
        )
        .expect("string");
    }
    // The contact switches where its control crosses 2.5 V: 10 us edges centred on the times.
    let mut pwl = String::from("0 0");
    for (t, down) in EVENTS {
        let (from, to) = if down { (0, 5) } else { (5, 0) };
        write!(pwl, " {} {from} {} {to}", t - 5e-6, t + 5e-6).expect("string");
    }
    writeln!(deck, "v_key key_pressed 0 PWL({pwl})").expect("string");
    deck.push_str("r_fixture_trigger keyboard_trigger 0 1e6\nr_fixture_normal keyboard_normal_trigger 0 1e6\n.save v(keyboard_trigger)\n");
    let cache = common::target_dir().join("rt-vco-hi-2/trigger");
    let plot = ms20_lab::power::run_cached(&ng, &deck, &["tran 1e-6 60e-3 0 1e-5"], &cache)
        .expect("ngspice trigger")
        .remove(0);
    let t = plot.get("time").expect("time");
    let y = plot.get("keyboard_trigger").expect("trigger");
    let reference = edges(t, y);

    let mut model = Trigger::new(&panel, &cal, RATE, 1e6).expect("trigger");
    let (mut mt, mut my) = (vec![0.0], vec![model.output()]);
    let mut held = false;
    let n = (STOP * RATE).round() as usize;
    for k in 0..n {
        let start = k as f64 / RATE;
        for (te, down) in EVENTS {
            if (te - start).abs() < 0.5 / RATE {
                held = down;
            }
        }
        let v = model.tick(held);
        assert!(v.is_finite(), "trigger not finite at sample {k}");
        mt.push((k + 1) as f64 / RATE);
        my.push(v);
    }
    let ours = edges(&mt, &my);
    assert_eq!(ours.len(), 4, "the model's edges: {ours:?}");
    assert_eq!(reference.len(), 4, "ngspice's edges: {reference:?}");
    let mut worst: f64 = 0.0;
    for ((up_m, tm), (up_r, tr)) in ours.iter().zip(&reference) {
        assert_eq!(up_m, up_r);
        let d = (tm - tr) * 1e6;
        eprintln!(
            "{} edge: model {:.4} ms, ngspice {:.4} ms ({d:+.2} us)",
            if *up_r { "rising" } else { "falling" },
            tm * 1e3,
            tr * 1e3
        );
        worst = worst.max(d.abs());
    }
    let level = (my[0] - y[0]) * 1e3;
    eprintln!(
        "trigger: edges within {worst:.2} us of ngspice, level {:.6} V ({level:+.4} mV)",
        y[0]
    );
    assert!(worst.is_finite() && worst <= edge_us, "edges {worst} us");
    assert!(level.abs() <= level_mv, "level {level} mV");
}
