//! VCO 1 through the mixer at one PW setting and waveform, for comparison with the hardware
//! reference's takes (docs/calibration/reference-2026-11-06.md). Prints the isolated VCO 1 and mixer
//! pitch bench (VCO 2's level 0) with a transient that writes the saw, the comparator's output and
//! the mixer's output; run it with scripts/ngspice.sh, long enough for the saw's coupling (C1, R13:
//! 0.1 s) to settle.
//!
//!     cargo run -p ms20-lab --example vco1_pw -- PULSE_WIDTH tri|saw|pulse OUT.csv
//!
//! PULSE_WIDTH is VR9's electrical fraction, 0 to 1 (`Panel::pulse_width`).
use ms20_circuit::{Panel, Trims, panel::WaveformOne, part::Section};

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.len() != 3 {
        return Err("usage: vco1_pw PULSE_WIDTH tri|saw|pulse OUT.csv".into());
    }
    let pw: f64 = a[0]
        .parse()
        .map_err(|_| format!("not a number: {}", a[0]))?;
    if !(0.0..=1.0).contains(&pw) {
        return Err(format!("a fraction from 0 to 1: {pw}"));
    }
    let waveform_one = match a[1].as_str() {
        "tri" => WaveformOne::Triangle,
        "saw" => WaveformOne::Saw,
        "pulse" => WaveformOne::Pulse,
        w => return Err(format!("unknown waveform: {w}")),
    };
    let panel = Panel {
        pulse_width: pw,
        waveform_one,
        mixer_one: 0.5,
        mixer_two: 0.0,
        ..Panel::default()
    };
    let deck = ms20_lab::pitch::deck(&[Section::Vco1, Section::Mixer], &panel, &Trims::default())?;
    print!(
        "{deck}.control\nset filetype=ascii\nset wr_singlescale\ntran 1u 600m 590m 1u\nwrdata {} v(vco1_saw) v(pulse_drive) v(mixed)\nquit\n.endc\n.end\n",
        a[2]
    );
    Ok(())
}
