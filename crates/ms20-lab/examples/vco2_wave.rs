//! VCO 2 through the mixer at one waveform, for comparison with the hardware reference's takes
//! (docs/calibration/reference-2026-11-06.md). Prints the isolated VCO 2 and mixer pitch bench
//! (VCO 2 LEVEL 0.5, VCO 1 LEVEL 0, 8 feet) with a transient that writes the saw, the comparator's
//! output and the mixer's output; run it with scripts/ngspice.sh, long enough for the coupling
//! capacitors to settle (as `vco1_pw`).
//!
//!     cargo run -p ms20-lab --example vco2_wave -- [--reference] saw|square|pulse OUT.csv
//!
//! `--reference` builds `Build::REFERENCE_2026_11_06` (D89's R69 and D90's series resistor).
use ms20_circuit::{Panel, Trims, circuit::Build, panel::WaveformTwo, part::Section};

fn main() -> Result<(), String> {
    let mut a: Vec<String> = std::env::args().skip(1).collect();
    let reference = a.first().is_some_and(|x| x == "--reference");
    if reference {
        a.remove(0);
    }
    if a.len() != 2 {
        return Err("usage: vco2_wave [--reference] saw|square|pulse OUT.csv".into());
    }
    let build = if reference {
        Build::REFERENCE_2026_11_06
    } else {
        Build::DRAWING
    };
    let waveform_two = match a[0].as_str() {
        "saw" => WaveformTwo::Saw,
        "square" => WaveformTwo::Square,
        "pulse" => WaveformTwo::Pulse,
        w => return Err(format!("unknown waveform: {w}")),
    };
    let panel = Panel {
        waveform_two,
        mixer_one: 0.0,
        mixer_two: 0.5,
        ..Panel::default()
    };
    let deck = ms20_lab::pitch::deck_with(
        &[Section::Vco2, Section::Mixer],
        &panel,
        &Trims::default(),
        build,
    )?;
    print!(
        "{deck}.control\nset filetype=ascii\nset wr_singlescale\ntran 1u 600m 590m 1u\nwrdata {} v(vco2_saw) v(vco2_comparator) v(mixed)\nquit\n.endc\n.end\n",
        a[1]
    );
    Ok(())
}
