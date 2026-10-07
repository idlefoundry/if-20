//! KLM-127 OLD PRODUCTION, service PDF page 4, read at 300 dpi.
//! Reviewed builders at 2c66ae6, corrected by transcription review T1/T8/T9/T12.
use crate::{
    Panel, devices as dv,
    part::{Part, Parts, Section, Taper},
};
pub fn parts(panel: &Panel) -> Vec<Part> {
    use crate::panel::{WaveformOne, WaveformTwo};
    let mut p = Parts::new(Section::Mixer);
    p.block("waveform selectors");
    let one = match panel.waveform_one {
        WaveformOne::Noise => "@white",
        WaveformOne::Pulse => "@vco1_pulse",
        WaveformOne::Saw => "@vco1_saw_wave",
        WaveformOne::Triangle => "@vco1_triangle",
    };
    p.link("SW-1.signal", one, "@wave1");
    p.note("Printed SW-1; top to bottom noise/pulse/saw/triangle. Contact 0.1 ohm under D16/T12.");
    let two = match panel.waveform_two {
        WaveformTwo::Ring => "@ring_wave",
        WaveformTwo::Pulse | WaveformTwo::Square => "@vco2_vco2_pulse",
        WaveformTwo::Saw => "@vco2_saw",
    };
    p.link("SW-4.signal", two, "@wave2");
    p.note("Left pole ring/pulse/square/saw; saw/saw2 are one drawn wire, no zero-volt helper source (T12).");
    if matches!(panel.waveform_two, WaveformTwo::Ring | WaveformTwo::Square) {
        p.link("SW-4.reference", "@vco2_vco2_reference", "0");
        p.note("Right pole grounds IC6 pin 3 at ring and square only; review U5 reading.");
    }
    p.block("oscillator levels and summing amplifier");
    p.pot(
        "VR13",
        100000.0,
        Taper::A,
        panel.mixer_one,
        "@wave1",
        "mix1",
        "0",
    );
    p.pot(
        "VR14",
        100000.0,
        Taper::B,
        panel.mixer_two,
        "@wave2",
        "mix2",
        "0",
    );
    p.r("R75", 100000.0, "mix1", "mix_sum");
    p.r("R77", 100000.0, "mix2", "mix_sum");
    p.note("T8: R77, not a duplicate R72; both scans agree.");
    p.r("R90", 100000.0, "@ext_signal", "mix_sum");
    p.r("R73", 100000.0, "@mixed", "mix_sum");
    p.note("R75/R73 cross the R90/IC8 pin 2 wire without a dot; read as a junction for negative feedback, review F6.");
    p.r("R74", 33000.0, "mix_plus", "0");
    p.oa(
        "IC8.a",
        dv::OA4558,
        "mix_plus",
        "mix_sum",
        "@mixed",
        "@vp",
        "@vn",
        "3,2,1,8,4",
    );
    p.link("J13.normal", "0", "@ext_signal");
    p.note("Drawn switched ground normal, unpatched; 0.1 ohm under D16/T12.");
    p.finish()
}
