//! The isolated filters' small-signal response at one panel setting, for comparison with the
//! hardware reference's takes (docs/calibration/reference-2026-11-06.md). Prints the deck with the
//! bench's 500 Hz source replaced by an AC source at the high-pass input and an AC sweep of the
//! low-pass output; run it with scripts/ngspice.sh.
//!
//!     cargo run -p ms20-lab --example filter_ac -- HP_CUTOFF HP_PEAK LP_CUTOFF LP_PEAK OUT.csv [VR7 VR8]
//!
//! Each argument is the pot's electrical fraction, 0 to 1 (the panel's marks 0 to 10 over ten);
//! VR7 and VR8, the cutoff trims, default to their factory positions (`Trims::FACTORY`).
use ms20_circuit::{Panel, Trims, part::Section};

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.len() != 5 && a.len() != 7 {
        return Err(
            "usage: filter_ac HP_CUTOFF HP_PEAK LP_CUTOFF LP_PEAK OUT.csv [VR7 VR8]".into(),
        );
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
    panel.high_pass.cutoff = f(0)?;
    panel.high_pass.peak = f(1)?;
    panel.low_pass.cutoff = f(2)?;
    panel.low_pass.peak = f(3)?;
    let mut trims = Trims::FACTORY;
    if a.len() == 7 {
        trims.high_pass_cutoff = f(5)?;
        trims.low_pass_cutoff = f(6)?;
    }
    let deck = ms20_lab::filters::deck(
        &[Section::HighPass, Section::LowPass],
        false,
        &panel,
        &trims,
    )?;
    let source = "v_fixture_high_pass mixed 0 SIN(0 .001 500)";
    if !deck.contains(source) {
        return Err("the bench's high-pass source has changed".into());
    }
    let deck = deck.replace(source, "v_fixture_high_pass mixed 0 DC 0 AC 1");
    print!(
        "{deck}.control\nset filetype=ascii\nset wr_singlescale\nop\nac dec 48 10 40000\nwrdata {} vm(lp_out) vm(hp_out) vm(mixed)\nquit\n.endc\n.end\n",
        a[4]
    );
    Ok(())
}
