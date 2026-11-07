//! The filters and the VCA driven by a full waveform, for comparison with the hardware reference's
//! resonant takes (docs/calibration/reference-2026-11-06.md, "Resonance at the takes' drive"). Prints
//! the isolated high-pass, low-pass and VCA bench (VOLUME at 1, the bench's EG2 fixture holding the
//! VCA open) with the bench's 500 Hz source replaced by one repeating PWL at the high-pass input, and
//! a transient writing the low-pass and signal outputs; run it with scripts/ngspice.sh.
//!
//!     cargo run -p ms20-lab --example filter_drive -- [--klm307-vca] [--reference|--rev2|--rev2-reference] HP_CUTOFF HP_PEAK LP_CUTOFF LP_PEAK PERIOD.txt SCALE STOP OUT.csv [VR7 VR8 [VR1 VR2]]
//!
//! `--klm307-vca` builds the KLM-307's VCA in place of the early one (D97). The optional trims override
//! the build's: the cutoff trims, then the KLM-307's PEAK trims (fractions).
//!
//! Each control is the pot's electrical fraction, 0 to 1. PERIOD.txt holds one period of the drive
//! as lines of "time volts", the first at time 0 (`drive_period.py` writes it from the circuit's own
//! VCO 1 and mixer); SCALE multiplies its volts. The transient runs to STOP seconds with a 1 us
//! maximum step and writes from STOP - 0.2 s. `--reference` builds D87's calibrated filters
//! (`Build::REFERENCE_2026_11_06`, `Trims::REFERENCE_2026_11_06`), `--rev2` the KLM-307's (`Build::KLM307`,
//! D93); otherwise the drawing at factory
//! trims. One PWL source and no other time-varying source, so D54's coincident breakpoints cannot
//! arise.
use ms20_circuit::{Panel, Trims, circuit::Build, part::Section};
use std::fmt::Write;

fn main() -> Result<(), String> {
    let mut a: Vec<String> = std::env::args().skip(1).collect();
    let klm307_vca = a.first().is_some_and(|x| x == "--klm307-vca");
    if klm307_vca {
        a.remove(0);
    }
    let reference = a.first().is_some_and(|x| x == "--reference");
    let rev2_reference = a.first().is_some_and(|x| x == "--rev2-reference");
    let rev2 = rev2_reference || a.first().is_some_and(|x| x == "--rev2");
    if reference || rev2 {
        a.remove(0);
    }
    if ![8, 10, 12].contains(&a.len()) {
        return Err("usage: filter_drive [--klm307-vca] [--reference|--rev2|--rev2-reference] HP_CUTOFF HP_PEAK LP_CUTOFF LP_PEAK PERIOD.txt SCALE STOP OUT.csv [VR7 VR8 [VR1 VR2]]".into());
    }
    let num = |i: usize| -> Result<f64, String> {
        let v: f64 = a[i]
            .parse()
            .map_err(|_| format!("not a number: {}", a[i]))?;
        if !v.is_finite() {
            return Err(format!("not finite: {}", a[i]));
        }
        Ok(v)
    };
    let fraction = |i: usize| -> Result<f64, String> {
        let v = num(i)?;
        if !(0.0..=1.0).contains(&v) {
            return Err(format!("a fraction from 0 to 1: {v}"));
        }
        Ok(v)
    };
    let mut panel = Panel::default();
    panel.high_pass.cutoff = fraction(0)?;
    panel.high_pass.peak = fraction(1)?;
    panel.low_pass.cutoff = fraction(2)?;
    panel.low_pass.peak = fraction(3)?;
    panel.volume = 1.0;
    let scale = num(5)?;
    let stop = num(6)?;
    if scale <= 0.0 || stop <= 0.25 {
        return Err("SCALE above 0 and STOP above 0.25 s".into());
    }
    let text = std::fs::read_to_string(&a[4]).map_err(|e| format!("{}: {e}", a[4]))?;
    let mut knots = Vec::new();
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let mut w = line.split_whitespace().map(str::parse::<f64>);
        match (w.next(), w.next(), w.next()) {
            (Some(Ok(t)), Some(Ok(v)), None) if t.is_finite() && v.is_finite() => {
                knots.push((t, v))
            }
            _ => return Err(format!("not a time and a voltage: {line}")),
        }
    }
    if knots.len() < 3 || knots[0].0 != 0.0 || knots.windows(2).any(|k| k[1].0 <= k[0].0) {
        return Err("the period needs three or more knots, the first at 0, times rising".into());
    }
    let (mut trims, build) = if reference {
        (Trims::REFERENCE_2026_11_06, Build::REFERENCE_2026_11_06)
    } else if rev2_reference {
        (
            Trims::REFERENCE_2026_11_06,
            Build::REFERENCE_2026_11_06_REV2,
        )
    } else if rev2 {
        (Trims::FACTORY, Build::KLM307)
    } else {
        (Trims::FACTORY, Build::DRAWING)
    };
    if a.len() >= 10 {
        if rev2 {
            trims.klm307_hp_cutoff = fraction(8)?;
            trims.klm307_lp_cutoff = fraction(9)?;
        } else {
            trims.high_pass_cutoff = fraction(8)?;
            trims.low_pass_cutoff = fraction(9)?;
        }
    }
    if a.len() == 12 {
        trims.klm307_hp_peak = fraction(10)?;
        trims.klm307_lp_peak = fraction(11)?;
    }
    let mut build = build;
    if klm307_vca {
        build.vca = ms20_circuit::circuit::Vca::Klm307;
    }
    let deck = ms20_lab::filters::deck_with(
        &[Section::HighPass, Section::LowPass, Section::VcaOutput],
        false,
        &panel,
        &trims,
        build,
    )?;
    let source = "v_fixture_high_pass mixed 0 SIN(0 .001 500)";
    if !deck.contains(source) {
        return Err("the bench's high-pass source has changed".into());
    }
    let mut pwl = String::from("v_fixture_high_pass mixed 0 PWL(");
    for (t, v) in &knots {
        write!(pwl, "\n+ {t:.12e} {:.9e}", v * scale).expect("write a string");
    }
    pwl.push_str("\n+ r=0)");
    let deck = deck.replace(source, &pwl);
    print!(
        "{deck}.control\nset filetype=ascii\nset wr_singlescale\ntran 1u {stop} {} 1u\nwrdata {} v(mixed) v(lp_out) v(signal_output)\nquit\n.endc\n.end\n",
        stop - 0.2,
        a[7]
    );
    Ok(())
}
