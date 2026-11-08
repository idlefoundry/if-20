//! The LM13600 section's amplifier as the kit's transconductance device (`adapt::LM13600_OTA`,
//! D107) against the section's transistors on the same DC bench (`ms20::lm13600`): the output
//! current over an input sweep, the transconductance and the input currents, at bias currents
//! across the REV 2 filters' dial (0.8 uA at CUTOFF 0, 18 uA at 5, 830 uA at 10) and the output
//! at -10, 0 and +10 V. The ceilings are a little above each first figure; above 100 uA (past
//! CUTOFF 7.5) the device's straight knee falls behind the transistors' and the ceilings record
//! that shortfall.

use ms20::adapt::Lm13600;
use ms20::lm13600::{Bench, worst};

/// (bias current A; ceilings on the largest output difference over the bias current, on the
/// transconductance's relative difference, on the input current gain's relative difference)
const CASES: &[(f64, f64, f64, f64)] = &[
    // First figures 5.75e-3, 0.30 %, 0.93 %.
    (1e-6, 6.5e-3, 0.004, 0.012),
    // 5.52e-3, 0.51 %, 0.43 %.
    (10e-6, 6.5e-3, 0.006, 0.006),
    // 6.57e-3, 0.56 %, 0.55 %.
    (100e-6, 7.5e-3, 0.0065, 0.007),
    // The dial's top: 0.117, 2.0 %, 8.1 %.
    (830e-6, 0.125, 0.022, 0.09),
];

#[test]
fn the_lm13600_device_follows_its_transistors() {
    let full = Bench::new(Lm13600::Transistors, None).expect("the transistors' bench");
    let ota = Bench::new(Lm13600::Ota, None).expect("the device's bench");
    let full_in = Bench::new(Lm13600::Transistors, Some(100.0)).expect("the transistors' bench");
    let ota_in = Bench::new(Lm13600::Ota, Some(100.0)).expect("the device's bench");
    for &(ib, c_out, c_gm, c_beta) in CASES {
        for vout in [-10.0, 0.0, 10.0] {
            let w = worst(&full, &ota, ib, vout).expect("the sweep");
            let (f, o) = (
                full.shape(ib, vout).expect("the transistors' shape"),
                ota.shape(ib, vout).expect("the device's shape"),
            );
            let gm = (o.gm / f.gm - 1.0).abs();
            eprintln!("{ib:.1e} A, {vout} V: largest {w:.3e} of the bias current, gm {gm:.3e}");
            assert!(
                w <= c_out,
                "{ib:e} A at {vout} V: the output {w:e} of the bias current off"
            );
            assert!(
                gm <= c_gm,
                "{ib:e} A at {vout} V: transconductance {} against {}",
                o.gm,
                f.gm
            );
        }
        let (bf, bo) = (
            full_in.beta_in(ib).expect("the transistors' inputs"),
            ota_in.beta_in(ib).expect("the device's inputs"),
        );
        let beta = (bo / bf - 1.0).abs();
        eprintln!("{ib:.1e} A: input current gain {bo} against {bf}");
        assert!(
            beta <= c_beta,
            "{ib:e} A: input current gain {bo} against {bf}"
        );
    }
}
