//! EG2 at one setting of its controls under a pattern of notes, for comparison with the hardware
//! reference's envelope and EG2 diagnostic takes (docs/calibration/reference-2026-11-06.md). Prints
//! the isolated EG2 bench with its trigger replaced by the given notes (S-trigger: low while a key is
//! held, 10 us edges) and a transient writing EG2's buffer (`eg2_vca`, IC21, what the VCA and EG2 OUT
//! follow), its reversed output and the trigger; run it with scripts/ngspice.sh.
//!
//!     cargo run -p ms20-lab --example eg2_times -- HOLD ATTACK DECAY SUSTAIN RELEASE NOTES STOP OUT.csv
//!
//! HOLD to RELEASE are the pots' electrical fractions, 0 to 1 (`Panel::eg2`); NOTES is
//! "on:off,on:off,..." in seconds, each on after 10 ms and after the last off; the transient runs to
//! STOP seconds with a 100 us maximum step.
use ms20_circuit::{Panel, Trims, part::Section};
use std::fmt::Write;

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.len() != 8 {
        return Err("usage: eg2_times HOLD ATTACK DECAY SUSTAIN RELEASE NOTES STOP OUT.csv".into());
    }
    let num = |s: &str| -> Result<f64, String> {
        let v: f64 = s.parse().map_err(|_| format!("not a number: {s}"))?;
        if !v.is_finite() {
            return Err(format!("not finite: {s}"));
        }
        Ok(v)
    };
    let mut f = [0.0; 5];
    for (i, x) in f.iter_mut().enumerate() {
        *x = num(&a[i])?;
        if !(0.0..=1.0).contains(x) {
            return Err(format!("a fraction from 0 to 1: {x}"));
        }
    }
    let mut panel = Panel::default();
    panel.eg2.hold = f[0];
    panel.eg2.attack = f[1];
    panel.eg2.decay = f[2];
    panel.eg2.sustain = f[3];
    panel.eg2.release = f[4];
    let stop = num(&a[6])?;
    let mut notes = Vec::new();
    for pair in a[5].split(',') {
        let (on, off) = pair
            .split_once(':')
            .ok_or_else(|| format!("not on:off: {pair}"))?;
        notes.push((num(on)?, num(off)?));
    }
    let mut last = 0.0;
    for &(on, off) in &notes {
        if on < last + 0.01 || off <= on + 1e-3 {
            return Err("notes must start 10 ms after the last ends and last 1 ms or more".into());
        }
        last = off;
    }
    if stop <= last {
        return Err("STOP must follow the last note".into());
    }
    let deck = ms20_lab::filters::deck(&[Section::Eg2], false, &panel, &Trims::default())?;
    let gate = "v_fixture_gate keyboard_normal_trigger 0 PWL(0 5 1m 5 1.01m 0 3m 0 3.01m 5)";
    if !deck.contains(gate) {
        return Err("the bench's trigger has changed".into());
    }
    let mut pwl = String::from("v_fixture_gate keyboard_normal_trigger 0 PWL(0 5");
    for (on, off) in notes {
        write!(
            pwl,
            " {on:.9} 5 {:.9} 0 {off:.9} 0 {:.9} 5",
            on + 10e-6,
            off + 10e-6
        )
        .expect("write a string");
    }
    pwl.push(')');
    let deck = deck.replace(gate, &pwl);
    print!(
        "{deck}.control\nset filetype=ascii\nset wr_singlescale\ntran 100u {stop} 0 100u\nwrdata {} v(eg2_vca) v(eg2_reverse) v(keyboard_normal_trigger)\nquit\n.endc\n.end\n",
        a[7]
    );
    Ok(())
}
