//! This candidate's boundary is gate voltage, not a key: no whole-envelope fidelity claim.
use ms20::hi::eg2::{Gates, Timing};
use ms20_circuit::{Panel, Trims, circuit::Build};

#[test]
fn timing_network_rejects_invalid_inputs_and_controls() {
    let p = Panel::default();
    let mut m = Timing::new(&p, &Trims::FACTORY, Build::DRAWING).expect("timing model");
    let gates = Gates {
        attack: 15.0,
        decay: 0.0,
        hold: 15.0,
    };
    for seconds in [f64::NAN, f64::INFINITY, 0.0, -1.0, 0.1] {
        assert!(m.step(gates, seconds).is_err());
    }
    for value in [f64::NAN, f64::INFINITY, 17.0, -2.0] {
        assert!(
            m.step(
                Gates {
                    attack: value,
                    ..gates
                },
                1.0 / 48_000.0
            )
            .is_err()
        );
        assert!(
            m.step(
                Gates {
                    decay: value,
                    ..gates
                },
                1.0 / 48_000.0
            )
            .is_err()
        );
        assert!(
            m.step(
                Gates {
                    hold: value,
                    ..gates
                },
                1.0 / 48_000.0
            )
            .is_err()
        );
    }
    for control in [f64::NAN, f64::INFINITY, -0.1, 1.1] {
        let mut bad = p;
        bad.eg2.attack = control;
        assert!(Timing::new(&bad, &Trims::FACTORY, Build::DRAWING).is_err());
    }
}

#[test]
fn supplied_gate_edges_and_control_extremes_have_finite_outputs_and_no_caps() {
    for value in [0.0, 0.5, 1.0] {
        let mut p = Panel::default();
        p.eg2.hold = value;
        p.eg2.attack = value;
        p.eg2.decay = value;
        p.eg2.sustain = value;
        p.eg2.release = value;
        let mut m = Timing::new(&p, &Trims::FACTORY, Build::DRAWING).expect("timing model");
        for k in 0..9600 {
            let phase = k % 2400;
            let g = if phase < 800 {
                Gates {
                    attack: 0.0,
                    decay: 15.0,
                    hold: 0.0,
                }
            } else if phase < 1600 {
                Gates {
                    attack: 15.0,
                    decay: 15.0,
                    hold: 0.0,
                }
            } else {
                Gates {
                    attack: 15.0,
                    decay: 0.0,
                    hold: 15.0,
                }
            };
            let out = m.step(g, 1.0 / 48_000.0).expect("finite converged step");
            assert!(out.vca.is_finite() && out.reverse.is_finite());
            assert!((-0.001..10.0).contains(&out.vca));
        }
        assert_eq!(m.counters().capped, 0);
    }
}
