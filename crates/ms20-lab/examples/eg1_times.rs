//! EG1's attack and release at one setting of its tracks, for comparison with the hardware reference's
//! envelope takes (docs/calibration/reference-2026-11-06.md). Prints the isolated EG1 bench with a
//! 4 s trigger (low from 50 ms to 4.05 s) and a 7 s transient writing the timing capacitor's node, the
//! buffer and the reversed output; run it with scripts/ngspice.sh.
//!
//!     cargo run -p ms20-lab --example eg1_times -- ATTACK RELEASE OUT.csv
//!
//! ATTACK and RELEASE are VR28's and VR29's electrical fractions, 0 to 1 (`Panel::eg1`).
use ms20_circuit::{Panel, Trims, part::Section};

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.len() != 3 {
        return Err("usage: eg1_times ATTACK RELEASE OUT.csv".into());
    }
    let f = |i: usize| -> Result<f64, String> {
        let v: f64 = a[i]
            .parse()
            .map_err(|_| format!("not a number: {}", a[i]))?;
        if !(0.0..=1.0).contains(&v) {
            return Err(format!("a fraction from 0 to 1: {v}"));
        }
        Ok(v)
    };
    let mut panel = Panel::default();
    panel.eg1.attack = f(0)?;
    panel.eg1.release = f(1)?;
    panel.eg1.delay = 0.0;
    let deck = ms20_lab::filters::deck(&[Section::Eg1], false, &panel, &Trims::default())?;
    let gate = "v_fixture_gate eg2_trigger 0 PWL(0 5 1m 5 1.01m 0 3m 0 3.01m 5)";
    if !deck.contains(gate) {
        return Err("the bench's trigger has changed".into());
    }
    let deck = deck.replace(
        gate,
        "v_fixture_gate eg2_trigger 0 PWL(0 5 50m 5 50.01m 0 4.05 0 4.06 5)",
    );
    print!(
        "{deck}.control\nset filetype=ascii\nset wr_singlescale\ntran 200u 7 0 200u\nwrdata {} v(eg1_env) v(eg1_buffer) v(eg1_reverse)\nquit\n.endc\n.end\n",
        a[2]
    );
    Ok(())
}
