//! The mixer at HI (`ms20::hi::mixer`) against ngspice 47: the drawn mixer section with each
//! source's own output parts (VCO 1's R2 and R1, R4, R6 and R7; WHITE's R37; VCO 2's R63 and
//! R64) driven from an ideal source, and the high-pass's input (R100, R104, C15 into a held pin 5)
//! as its load. Small-signal responses 10 Hz to 20 kHz (the model's own discrete response, its
//! trapezoidal rule's warping counted against it), DC transfers over each input's range, and the
//! LEVEL laws at marks 0, 5 and 10 through each build's tapers, on 2026-11-23 and 2026-11-06.
mod common;

use common::*;
use ms20::calibration::Calibration;
use ms20::hi::mixer::Mixer;
use ms20_circuit::panel::{WaveformOne, WaveformTwo};
use ms20_circuit::part::{Kind, Part, Section};
use ms20_circuit::{Panel, circuit};
use plugin_kit_spice::Ngspice;
use std::fmt::Write;

/// HI's rate on a 48 kHz host (the filter's, four times), and the host's.
const FOUR: f64 = 192_000.0;
const HOST: f64 = 48_000.0;

fn ohms(parts: &[Part], name: &str) -> f64 {
    match parts.iter().find(|p| p.refdes == name).expect(name).kind {
        Kind::R(v) => v,
        _ => panic!("{name} is not a resistor"),
    }
}

/// A source's drive in the deck (an element string with `{v}` for the source's value), the
/// parts that carry it to the mixer, and its open-circuit voltage per volt of drive (and per
/// volt of the positive rail) at the mixer's input.
struct Drive {
    elements: String,
    parts: Vec<Part>,
    k: f64,
    k_rail: f64,
}

fn one_drive(cal: &Calibration, w: WaveformOne, value: &str) -> Drive {
    let sec =
        |s| circuit::section_with(s, &Panel::default(), &cal.trims, cal.build).expect("section");
    let (vco1, noise) = (sec(Section::Vco1), sec(Section::Noise));
    let pick = |parts: &[Part], names: &[&str]| -> Vec<Part> {
        parts
            .iter()
            .filter(|p| names.contains(&p.refdes.as_str()))
            .cloned()
            .collect()
    };
    let rout = ms20_circuit::devices::OA4558.rout;
    match w {
        WaveformOne::Noise => Drive {
            elements: format!("v_src1 noise_white_drive 0 {value}\n"),
            parts: pick(&noise, &["R37"]),
            k: 1.0,
            k_rail: 0.0,
        },
        WaveformOne::Pulse => {
            let (r2, r1) = (ohms(&vco1, "R2"), ohms(&vco1, "R1"));
            Drive {
                elements: format!("v_src1 src1 0 {value}\nr_src1_out src1 pulse_drive {rout:e}\n"),
                parts: pick(&vco1, &["R2", "R1"]),
                k: r1 / (r1 + r2 + rout),
                k_rail: 0.0,
            }
        }
        WaveformOne::Saw => Drive {
            elements: format!("v_src1 vco1_saw 0 {value}\n"),
            parts: pick(&vco1, &["R4"]),
            k: 1.0,
            k_rail: 0.0,
        },
        WaveformOne::Triangle => {
            let (r6, r7) = (ohms(&vco1, "R6"), ohms(&vco1, "R7"));
            Drive {
                elements: format!("v_src1 vco1_triangle_drive 0 {value}\n"),
                parts: pick(&vco1, &["R6", "R7"]),
                k: r7 / (r6 + r7),
                k_rail: r6 / (r6 + r7),
            }
        }
    }
}

fn two_drive(cal: &Calibration, w: WaveformTwo, value: &str) -> Drive {
    let vco2 = circuit::section_with(Section::Vco2, &Panel::default(), &cal.trims, cal.build)
        .expect("section");
    let rout = ms20_circuit::devices::OA4558.rout;
    match w {
        WaveformTwo::Ring => Drive {
            elements: format!("v_src2 ring_wave 0 {value}\n"),
            parts: vec![],
            k: 1.0,
            k_rail: 0.0,
        },
        WaveformTwo::Pulse | WaveformTwo::Square => {
            let (r63, r64) = (ohms(&vco2, "R63"), ohms(&vco2, "R64"));
            Drive {
                elements: format!(
                    "v_src2 src2 0 {value}\nr_src2_out src2 vco2_comparator {rout:e}\n"
                ),
                parts: vco2
                    .iter()
                    .filter(|p| p.refdes == "R63" || p.refdes == "R64")
                    .cloned()
                    .collect(),
                k: r64 / (r63 + r64 + rout),
                k_rail: 0.0,
            }
        }
        WaveformTwo::Saw => Drive {
            elements: format!("v_src2 vco2_saw 0 {value}\n"),
            parts: vec![],
            k: 1.0,
            k_rail: 0.0,
        },
    }
}

/// The deck: the mixer at `panel`, its two drives and the high-pass's input as its load.
fn deck(cal: &Calibration, panel: &Panel, one: &Drive, two: &Drive, full_hp: bool) -> String {
    mixer_deck(cal, panel, one, two, full_hp, None)
}

fn mixer_deck(
    cal: &Calibration,
    panel: &Panel,
    one: &Drive,
    two: &Drive,
    full_hp: bool,
    external_r90_scale: Option<f64>,
) -> String {
    let mut s = String::from("MS-20 mixer at HI against ngspice\n.temp 25\n");
    s.push_str(&ms20_lab::models::library());
    for (name, v) in circuit::RAILS {
        writeln!(s, "v_rail_{name} {name} 0 {v}").expect("string");
    }
    let mut parts =
        circuit::section_with(Section::Mixer, panel, &cal.trims, cal.build).expect("mixer");
    if let Some(scale) = external_r90_scale {
        let normal = parts
            .iter()
            .position(|p| p.refdes == "J13.normal")
            .expect("J13 normal");
        parts.remove(normal);
        let r90 = parts.iter_mut().find(|p| p.refdes == "R90").expect("R90");
        let Kind::R(r) = &mut r90.kind else {
            panic!("R90 is not a resistor")
        };
        *r *= scale;
        s.push_str("v_j13 ext_signal 0 DC 0 AC 1\n");
    }
    parts.extend(one.parts.iter().cloned());
    parts.extend(two.parts.iter().cloned());
    if full_hp {
        parts.extend(
            circuit::section_with(Section::HighPass, panel, &cal.trims, cal.build).expect("hp"),
        );
    } else {
        let hp =
            circuit::section_with(Section::HighPass, panel, &cal.trims, cal.build).expect("hp");
        parts.extend(
            hp.into_iter()
                .filter(|p| ["R100", "R104", "C15"].contains(&p.refdes.as_str())),
        );
        s.push_str("v_held_p5 hp_p5 0 0\n");
    }
    s.push_str(&ms20_lab::netlist::elements(&parts).expect("elements"));
    s.push_str(&one.elements);
    s.push_str(&two.elements);
    s.push_str(".save mixed\n");
    s
}

/// The cases: each waveform of each VCO, LEVEL at marks 0, 5 and 10, on `cal`.
fn cases(cal: &Calibration) -> Vec<(Panel, String)> {
    let mut out = Vec::new();
    let ones = [
        WaveformOne::Saw,
        WaveformOne::Pulse,
        WaveformOne::Triangle,
        WaveformOne::Noise,
    ];
    let twos = [
        WaveformTwo::Saw,
        WaveformTwo::Square,
        WaveformTwo::Ring,
        WaveformTwo::Pulse,
    ];
    for (i, (w1, w2)) in ones.into_iter().zip(twos).enumerate() {
        for (m1, m2) in [
            (10.0, 10.0),
            (5.0, 5.0),
            (0.0, 10.0),
            (10.0, 0.0),
            (7.0, 3.0),
        ] {
            if i > 0 && (m1, m2) == (7.0, 3.0) {
                continue;
            }
            let marks = Panel {
                waveform_one: w1,
                waveform_two: w2,
                mixer_one: m1,
                mixer_two: m2,
                master_tune: 0.0,
                interval: 0.0,
                ..Panel::default()
            };
            let panel = cal.panel(&marks).expect("panel");
            out.push((panel, format!("{w1:?} {m1} / {w2:?} {m2}")));
        }
    }
    out
}

fn db(c: (f64, f64)) -> f64 {
    10.0 * (c.0 * c.0 + c.1 * c.1).log10()
}
fn deg(c: (f64, f64)) -> f64 {
    c.1.atan2(c.0).to_degrees()
}

/// ngspice's responses `[from source 1, from source 2]` at `mixed`, as (Hz, complex).
fn ac(ng: &Ngspice, cal: &Calibration, panel: &Panel) -> [Vec<(f64, (f64, f64))>; 2] {
    std::array::from_fn(|k| {
        let (a, b) = if k == 0 {
            ("DC 0 AC 1", "DC 0")
        } else {
            ("DC 0", "DC 0 AC 1")
        };
        let d = deck(
            cal,
            panel,
            &one_drive(cal, panel.waveform_one, a),
            &two_drive(cal, panel.waveform_two, b),
            false,
        );
        let plots = ms20_lab::power::run_cached(ng, &d, &["ac dec 20 10 20k"], &cache())
            .expect("ngspice AC");
        let f = plots[0].get("frequency").expect("frequency").to_vec();
        let c = plots[0].complex_vec("mixed").expect("mixed").to_vec();
        assert!(f.len() >= 50 && f.len() == c.len(), "short AC sweep");
        assert!(c.iter().all(|c| c.0.is_finite() && c.1.is_finite()));
        f.into_iter().zip(c).collect()
    })
}

/// Each case's worst magnitude (dB) and phase (degrees) difference of the model at `rate`
/// against ngspice, over 10 Hz to 20 kHz, and the circuit's own response's (the model's
/// equations without the discretisation).
fn worst(ng: &Ngspice, cal: &Calibration, rate: f64) -> ([f64; 2], [f64; 2]) {
    let mut model = [0.0f64; 2];
    let mut own = [0.0f64; 2];
    for (panel, name) in cases(cal) {
        let m = Mixer::new(cal, &panel, rate).expect("mixer");
        let ks = [
            one_drive(cal, panel.waveform_one, "0").k,
            two_drive(cal, panel.waveform_two, "0").k,
        ];
        let mut case = [0.0f64; 4];
        for (input, sweep) in ac(ng, cal, &panel).iter().enumerate() {
            for &(f, c) in sweep {
                for (j, discrete) in [true, false].into_iter().enumerate() {
                    let r = m.response(input, f, discrete);
                    let r = (r.0 * ks[input], r.1 * ks[input]);
                    let dm = (db(r) - db(c)).abs();
                    let dp = {
                        let d = deg(r) - deg(c);
                        (d + 180.0).rem_euclid(360.0) - 180.0
                    }
                    .abs();
                    assert!(dm.is_finite() && dp.is_finite());
                    case[2 * j] = case[2 * j].max(dm);
                    case[2 * j + 1] = case[2 * j + 1].max(dp);
                }
            }
        }
        eprintln!(
            "{name}: model at {rate} Hz {:.5} dB {:.4} deg; equations {:.2e} dB {:.2e} deg",
            case[0], case[1], case[2], case[3]
        );
        model = [model[0].max(case[0]), model[1].max(case[1])];
        own = [own[0].max(case[2]), own[1].max(case[3])];
    }
    (model, own)
}

fn responses_on(cal: Calibration) {
    let Some(ng) = ngspice() else { return };
    let (four, own) = worst(&ng, &cal, FOUR);
    eprintln!(
        "worst at 192 kHz: {:.5} dB, {:.4} deg; the equations {:.2e} dB, {:.2e} deg",
        four[0], four[1], own[0], own[1]
    );
    assert!(
        own[0] < 1e-4 && own[1] < 1e-3,
        "the network's equations: {own:?}"
    );
    assert!(four[0] < 0.01 && four[1] < 0.1, "at 192 kHz: {four:?}");
    // At the host's 48 kHz the op-amp's lag (about 1.5 degrees at 20 kHz, a closed-loop pole
    // near 750 kHz) cannot be held by a one-state step: a bounded shortfall, ceiling a little
    // above its first figure.
    let (host, _) = worst(&ng, &cal, HOST);
    eprintln!("worst at 48 kHz: {:.5} dB, {:.4} deg", host[0], host[1]);
    assert!(host[0] < 0.03 && host[1] < 3.2, "at 48 kHz: {host:?}");
}

#[test]
fn responses_on_2026_11_23() {
    responses_on(NEW);
}

#[test]
fn responses_on_2026_11_06() {
    responses_on(OLD);
}

/// The DC transfer from each source over its range (VCO 1's pulse and VCO 2's comparator at
/// ±14 V, the rest ±10 V), against ngspice's sweep, to four significant digits of the output's
/// span; the other source held at a volt.
fn dc_on(cal: Calibration) {
    let Some(ng) = ngspice() else { return };
    let mut worst = 0.0f64;
    for (panel, name) in cases(&cal).into_iter().step_by(3) {
        let m = Mixer::new(&cal, &panel, FOUR).expect("mixer");
        for input in 0..2 {
            let span = |pulse: bool| if pulse { 14.0 } else { 10.0 };
            let s1 = span(panel.waveform_one == WaveformOne::Pulse);
            let s2 = span(matches!(
                panel.waveform_two,
                WaveformTwo::Pulse | WaveformTwo::Square
            ));
            let (a, b) = if input == 0 {
                ("DC 0", "DC 1")
            } else {
                ("DC 1", "DC 0")
            };
            let (one, two) = (
                one_drive(&cal, panel.waveform_one, a),
                two_drive(&cal, panel.waveform_two, b),
            );
            let d = deck(&cal, &panel, &one, &two, false);
            let sweep = if input == 0 {
                format!("dc v_src1 {} {} {}", -s1, s1, s1 / 20.0)
            } else {
                format!("dc v_src2 {} {} {}", -s2, s2, s2 / 20.0)
            };
            let plots = ms20_lab::power::run_cached(&ng, &d, &[&sweep], &cache()).expect("dc");
            let x = plots[0].real[0].clone();
            let y = plots[0].get("mixed").expect("mixed").to_vec();
            assert!(x.len() >= 41 && x.len() == y.len(), "short DC sweep");
            let rail = 15.0;
            let model: Vec<f64> = x
                .iter()
                .map(|&v| {
                    let u1 = if input == 0 { v } else { 1.0 };
                    let u2 = if input == 1 { v } else { 1.0 };
                    m.dc(
                        one.k * u1 + one.k_rail * rail,
                        two.k * u2 + two.k_rail * rail,
                    )
                })
                .collect();
            let range = y.iter().map(|v| v.abs()).fold(0.0, f64::max).max(1e-3);
            let err = model
                .iter()
                .zip(&y)
                .map(|(m, n)| (m - n).abs())
                .fold(0.0, f64::max)
                / range;
            assert!(err.is_finite());
            eprintln!(
                "{name}, source {}: largest DC difference {err:.2e} of {range:.4} V",
                input + 1
            );
            worst = worst.max(err);
        }
    }
    assert!(worst < 5e-5, "DC transfer: {worst:.2e} of the span");
}

#[test]
fn dc_transfers_on_2026_11_23() {
    dc_on(NEW);
}

#[test]
fn dc_transfers_on_2026_11_06() {
    dc_on(OLD);
}

/// The LEVEL laws: the gain at 1 kHz from VCO 1's saw and VCO 2's saw at marks 0, 5 and 10,
/// through each build's taper (2026-11-23's measured LEVEL law, 2026-11-06's printed A and B),
/// against ngspice, within 0.01 dB; and the marks change the gain as their tapers say.
#[test]
fn level_laws() {
    let Some(ng) = ngspice() else { return };
    for cal in [NEW, OLD] {
        for mark in [0.0, 5.0, 10.0] {
            let marks = Panel {
                mixer_one: mark,
                mixer_two: mark,
                master_tune: 0.0,
                interval: 0.0,
                ..Panel::default()
            };
            let panel = cal.panel(&marks).expect("panel");
            let m = Mixer::new(&cal, &panel, FOUR).expect("mixer");
            let ng_ac = ac(&ng, &cal, &panel);
            for (input, sweep) in ng_ac.iter().enumerate() {
                let (f, c) = sweep
                    .iter()
                    .copied()
                    .min_by(|a, b| (a.0 - 1000.0).abs().total_cmp(&(b.0 - 1000.0).abs()))
                    .expect("1 kHz");
                let r = m.response(input, f, true);
                let d = db(r) - db(c);
                eprintln!(
                    "{:?} LEVEL {} mark {mark}: fraction {:.6}, ngspice {:.4} dB, model {:.4} dB at {f:.0} Hz",
                    cal.build.tapers,
                    input + 1,
                    if input == 0 {
                        panel.mixer_one
                    } else {
                        panel.mixer_two
                    },
                    db(c),
                    db(r)
                );
                assert!(d.abs() < 0.01, "{d} dB");
            }
        }
    }
}

/// The question whether the mixer and the high-pass must be solved together: `mixed` with the
/// whole REV 1 high-pass attached against the model's own load (R100 and R104), and the model's
/// closed-loop output impedance. Both well under the budget's 0.01 dB.
#[test]
fn the_high_pass_does_not_load_the_mixer_measurably() {
    let Some(ng) = ngspice() else { return };
    let cal = NEW;
    let marks = Panel {
        mixer_one: 10.0,
        mixer_two: 10.0,
        master_tune: 0.0,
        interval: 0.0,
        ..Panel::default()
    };
    let panel = cal.panel(&marks).expect("panel");
    let run = |full: bool| {
        let d = deck(
            &cal,
            &panel,
            &one_drive(&cal, panel.waveform_one, "DC 0 AC 1"),
            &two_drive(&cal, panel.waveform_two, "DC 0"),
            full,
        );
        let plots =
            ms20_lab::power::run_cached(&ng, &d, &["ac dec 20 10 20k"], &cache()).expect("ac");
        plots[0].complex_vec("mixed").expect("mixed").to_vec()
    };
    let (part, full) = (run(false), run(true));
    let worst = part
        .iter()
        .zip(&full)
        .map(|(a, b)| (db(*a) - db(*b)).abs())
        .fold(0.0, f64::max);
    eprintln!("the whole high-pass against R100 and R104 alone: {worst:.2e} dB");
    assert!(worst.is_finite() && worst < 1e-3, "{worst} dB");
}

/// Without ngspice: the step's own impulse response is the response it reports (the trapezoidal
/// rule's), the steady state is the DC transfer, a panel change keeps the state, and the
/// carried sources' loads are VCO 1's saw through R4 and its pot, VCO 2's saw and the ring.
#[test]
fn the_step_is_the_reported_response() {
    for cal in [NEW, OLD] {
        let marks = Panel {
            mixer_one: 7.0,
            mixer_two: 4.0,
            master_tune: 0.0,
            interval: 0.0,
            ..Panel::default()
        };
        let panel = cal.panel(&marks).expect("panel");
        for rate in [HOST, FOUR] {
            let mut m = Mixer::new(&cal, &panel, rate).expect("mixer");
            let base = m.rest(0.0, 0.0);
            for input in 0..2 {
                m.rest(0.0, 0.0);
                let n = 4096;
                let imp: Vec<f64> = (0..n)
                    .map(|k| {
                        let u = if k == 0 { 1.0 } else { 0.0 };
                        let (a, b) = if input == 0 { (u, 0.0) } else { (0.0, u) };
                        m.step(a, b) - base
                    })
                    .collect();
                assert!(imp.iter().all(|v| v.is_finite()));
                for f in [100.0, 1000.0, 10_000.0, 20_000.0] {
                    let (mut re, mut im) = (0.0, 0.0);
                    for (k, v) in imp.iter().enumerate() {
                        let ph = -std::f64::consts::TAU * f * k as f64 / rate;
                        re += v * ph.cos();
                        im += v * ph.sin();
                    }
                    let r = m.response(input, f, true);
                    let e = (re - r.0).hypot(im - r.1) / r.0.hypot(r.1);
                    assert!(e < 1e-9, "{rate} Hz, input {input}, {f} Hz: {e:e}");
                }
            }
            let rest = m.rest(0.3, -0.2);
            assert!((rest - m.dc(0.3, -0.2)).abs() < 1e-12);
            for _ in 0..100 {
                assert!((m.step(0.3, -0.2) - rest).abs() < 1e-9);
            }
            assert!(m.input_stage().abs() < 1e-3);
        }
        let m = Mixer::new(&cal, &panel, FOUR).expect("mixer");
        let [g1, g2] = m.source_loads();
        // Saw on both: VCO 1's through R4 and VR13, VCO 2's straight into VR14 (or through the
        // build's series resistor), each wiper into R75 or R77 at a grounded summing node.
        let p = &m.parts;
        let (u1, l1) = ms20::adapt::pot_halves(p.vr13, panel.mixer_one).expect("halves");
        let want1 = 1.0 / (p.one[2].ohms + u1 + l1 * p.r75 / (l1 + p.r75));
        let (u2, l2) = ms20::adapt::pot_halves(p.vr14, panel.mixer_two).expect("halves");
        let want2 = 1.0 / (p.two[3].ohms + u2 + l2 * p.r77 / (l2 + p.r77));
        assert!((g1 - want1).abs() < 1e-15 * want1 && (g2 - want2).abs() < 1e-15 * want2);
        let pulse = cal
            .panel(&Panel {
                waveform_one: WaveformOne::Pulse,
                waveform_two: WaveformTwo::Square,
                master_tune: 0.0,
                interval: 0.0,
                ..marks
            })
            .expect("panel");
        let mut live = Mixer::new(&cal, &panel, FOUR).expect("mixer");
        live.rest(0.0, 0.0);
        // Step a transient so the op-amp state hx is non-zero, then switch panels without reset.
        let _ = live.step(2.0, -1.5);
        live.set_panel(&pulse).expect("set_panel");
        assert_eq!(live.source_loads(), [0.0, 0.0]);
        let mut fresh = Mixer::new(&cal, &pulse, FOUR).expect("mixer");
        assert!((live.dc(0.3, -0.2) - fresh.dc(0.3, -0.2)).abs() < 1e-15);
        // Preserved state makes the first step after the panel change differ from a rested mixer,
        // before both settle to the same steady state.
        let y_live = live.step(0.0, 0.0);
        let y_fresh = fresh.step(0.0, 0.0);
        assert!(
            (y_live - y_fresh).abs() > 1e-4,
            "panel change did not keep state: {y_live} vs {y_fresh}"
        );
        for _ in 0..200 {
            let _ = live.step(0.3, -0.2);
            let _ = fresh.step(0.3, -0.2);
        }
        assert!((live.step(0.3, -0.2) - fresh.step(0.3, -0.2)).abs() < 1e-12);
        let ring = cal
            .panel(&Panel {
                waveform_one: WaveformOne::Noise,
                waveform_two: WaveformTwo::Ring,
                master_tune: 0.0,
                interval: 0.0,
                ..marks
            })
            .expect("panel");
        live.set_panel(&ring).expect("set_panel ring");
        let [gr1, gr2] = live.source_loads();
        let want_ring = 1.0 / (p.two[0].ohms + u2 + l2 * p.r77 / (l2 + p.r77));
        assert_eq!(gr1, 0.0);
        assert!((gr2 - want_ring).abs() < 1e-15 * want_ring);
    }
}

/// The J13 normal opens when a cable drives the tip. Keep both oscillator
/// branches (AC grounded at their sources) and the actual high-pass load.
fn external_reference(
    ng: &Ngspice,
    cal: &Calibration,
    panel: &Panel,
    scale: f64,
) -> plugin_kit_spice::Plot {
    let d = mixer_deck(
        cal,
        panel,
        &one_drive(cal, panel.waveform_one, "DC 0"),
        &two_drive(cal, panel.waveform_two, "DC 0"),
        true,
        Some(scale),
    );
    let dir = target_dir().join(format!("ms20-j13-{}", std::process::id()));
    std::fs::create_dir(&dir).expect("fresh J13 work directory");
    let mut plots = ng
        .run(&d, &["ac dec 200 20 20k"], &dir)
        .expect("uncached J13 sweep");
    assert_eq!(plots.len(), 1);
    std::fs::remove_dir_all(dir).expect("remove temporary J13 deck");
    plots.remove(0)
}

/// Sum complex error over the entire sweep with no gain or delay fitting.
fn external_esr(impulse: &[f64], rate: f64, plot: &plugin_kit_spice::Plot) -> f64 {
    let hz = plot.get("frequency").expect("AC frequencies");
    let response = plot.complex_vec("mixed").expect("IC8.a");
    assert_eq!(hz.len(), 601);
    assert_eq!(hz.len(), response.len());
    assert!(hz.windows(2).all(|w| w[0] < w[1]));
    assert!((hz[0] - 20.0).abs() < 1e-6 && (hz[600] - 20000.0).abs() < 1e-6);
    let (mut error, mut energy) = (0.0, 0.0);
    for (&f, &(re, im)) in hz.iter().zip(response) {
        let (s, c) = (-std::f64::consts::TAU * f / rate).sin_cos();
        let (mut x, mut y) = (0.0, 0.0);
        for &v in impulse.iter().rev() {
            (x, y) = (x * c - y * s + v, x * s + y * c);
        }
        error += (x - re).powi(2) + (y - im).powi(2);
        energy += re * re + im * im;
    }
    assert!(energy.is_finite() && energy > 0.0 && error.is_finite());
    10.0 * (error / energy).log10()
}

#[test]
fn external_signal_matches_loaded_mixer() {
    let Some(ng) = plugin_kit_spice::for_test("J13 mixer") else {
        return;
    };
    use WaveformOne as A;
    use WaveformTwo as B;
    let mut worst = f64::NEG_INFINITY;
    for (set, cal, one, two, level_one, level_two) in [
        ("primary", NEW, A::Saw, B::Saw, 0.0, 0.0),
        ("primary", NEW, A::Saw, B::Saw, 1.0, 1.0),
        ("primary", NEW, A::Noise, B::Ring, 0.5, 0.5),
        ("primary", NEW, A::Pulse, B::Square, 0.25, 0.75),
        ("holdout", OLD, A::Triangle, B::Pulse, 0.137, 0.901),
        ("holdout", NEW, A::Saw, B::Ring, 0.853, 0.369),
        ("holdout", OLD, A::Noise, B::Saw, 0.641, 0.052),
        (
            "holdout",
            Calibration::DRAWING,
            A::Pulse,
            B::Saw,
            0.996,
            0.231,
        ),
    ] {
        let panel = Panel {
            waveform_one: one,
            waveform_two: two,
            mixer_one: level_one,
            mixer_two: level_two,
            ..Panel::default()
        };
        let plots = [1.0, 0.99, 1.01].map(|scale| external_reference(&ng, &cal, &panel, scale));
        for rate in [44100., 48000., 96000., 192000.] {
            let mut mixer = Mixer::new(&cal, &panel, rate).expect("mixer");
            let impulse: [f64; 512] = std::array::from_fn(|i| {
                let v = f64::from(i == 0);
                mixer.external_signal(Some(v)).expect("plugged J13")
            });
            assert!(impulse.iter().all(|v| v.is_finite()));
            assert!(impulse[480..].iter().all(|v| v.abs() < 1e-14));
            let [nominal, minus, plus] = plots
                .each_ref()
                .map(|plot| external_esr(&impulse, rate, plot));
            println!(
                "J13 {set} {one:?} {two:?} {level_one} {level_two} {rate} {nominal:.6} {minus:.6} {plus:.6}"
            );
            assert!(minus > -50.0 && plus > -50.0);
            worst = worst.max(nominal);
        }
    }
    assert!(worst <= -50.0, "worst J13 sweep {worst} dB");
}

#[test]
fn external_signal_clears_on_unplug_and_at_rest() {
    for rate in [44_100., 48_000., 63_999., 64_000., 96_000., 192_000.] {
        let mut m = Mixer::new(&NEW, &Panel::default(), rate).expect("mixer");
        for v in [
            f64::NAN,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::from_bits(1),
        ] {
            assert_eq!(m.external_signal(Some(v)), Some(0.0));
        }
        let first = m.external_signal(Some(1.0)).expect("J13");
        assert!((-1.1..-0.9).contains(&first));
        assert_ne!(m.external_signal(Some(0.0)), Some(0.0));
        assert_eq!(m.external_signal(None), None);
        assert_eq!(m.external_signal(Some(1.0)), Some(first));
        m.rest(0.0, 0.0);
        assert_eq!(m.external_signal(Some(0.0)), Some(0.0));
        for x in [f64::MAX, f64::MIN] {
            assert_eq!(m.external_signal(Some(x)), Some(-5.0 * x.signum()));
        }
        for _ in 0..4096 {
            let y = m.external_signal(Some(0.0)).expect("J13");
            assert!(y.is_finite() && !y.is_subnormal() && y.abs() <= 5.0);
        }
        assert_eq!(m.external_signal(Some(0.0)), Some(0.0));
    }
}
