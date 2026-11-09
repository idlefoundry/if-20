//! Council-requested VCO 2 sensitivity study. No transcription or default card changes.
use crate::{models, pitch, power};
use ms20_circuit::{
    Panel, Trims,
    devices::{self as dv, Bjt},
    panel::{WaveformOne, WaveformTwo},
    part::Section,
};
use plugin_kit_spice::{Ngspice, Plot};
use serde_json::{Value, json};

/// Named experimental cards rebuilt around the cached sheets' S rank, Cob and fT anchors.
/// The sheets do not identify reset storage, reverse beta or separate ohmic resistances.
/// Those fields retain D38's assumptions. The fT minimum is represented near its lower bound;
/// this is one admissible card, not an identification of the installed reset transistors.
pub const Q2SC1685S_SHEET_STUDY: Bjt = Bjt {
    name: "Q2SC1685S_SHEET_STUDY",
    bf: 335.,
    tf: 0.82e-9,
    ..dv::Q2SC1685S
};
pub const Q2SA564S_SHEET_STUDY: Bjt = Bjt {
    name: "Q2SA564S_SHEET_STUDY",
    bf: 350.,
    tf: 0.82e-9,
    ..dv::Q2SA564S
};

pub const CASES: [&str; 5] = [
    "drawn",
    "sheet-reset",
    "zero-timing-resistance",
    "tight-charge",
    "combination",
];
pub const START: f64 = 0.590;
pub const END: f64 = 0.600;
pub const MAX_STEP: f64 = 1e-6;
pub const ANALYSIS: &str = "tran 1u 600m 590m 1u";

pub fn validate_tool(ng: &Ngspice) -> Result<(), String> {
    if !ng.path.is_file() || ng.version != plugin_kit_spice::REFERENCE {
        return Err("pulse study requires an existing ngspice 47 executable".into());
    }
    Ok(())
}

pub fn deck(case: &str, vco1_reference: bool) -> Result<String, String> {
    if !CASES.contains(&case) {
        return Err("unbriefed pulse case".into());
    }
    let panel = Panel {
        waveform_one: WaveformOne::Saw,
        waveform_two: WaveformTwo::Pulse,
        mixer_one: if vco1_reference { 0.5 } else { 0. },
        mixer_two: if vco1_reference { 0. } else { 0.5 },
        ..Default::default()
    };
    let sections = if vco1_reference {
        [Section::Vco1, Section::Mixer]
    } else {
        [Section::Vco2, Section::Mixer]
    };
    let mut deck = pitch::deck(&sections, &panel, &Trims::FACTORY)?;
    if !vco1_reference && ["sheet-reset", "combination"].contains(&case) {
        deck = deck
            .replace(" Q2SC1685S $", " Q2SC1685S_SHEET_STUDY $")
            .replace(" Q2SA564S $", " Q2SA564S_SHEET_STUDY $");
        deck.push_str(&models::bjt(&Q2SC1685S_SHEET_STUDY));
        deck.push_str(&models::bjt(&Q2SA564S_SHEET_STUDY));
    }
    if !vco1_reference && ["zero-timing-resistance", "combination"].contains(&case) {
        // Replace the assumed resistor by a true ideal short, not a tiny resistor.
        let line = deck
            .lines()
            .find(|s| s.starts_with("r_vco2_timing_esr_assumed "))
            .ok_or("missing timing resistance")?
            .to_owned();
        deck = deck.replace(
            &line,
            "v_study_timing_short vco2_timing_terminal vco2_ramp 0",
        );
    }
    if !vco1_reference && ["tight-charge", "combination"].contains(&case) {
        deck.push_str(".options chgtol=1e-18 trtol=1\n");
    }
    deck.push_str(if vco1_reference {
        ".save v(vp) v(vn) v(raw) v(vco1_saw) v(mixed)\n"
    } else {
        ".save v(vp) v(vn) v(raw) v(vco2_saw) v(vco2_vco2_reference) v(vco2_comparator) v(mixed)\n"
    });
    Ok(deck)
}

fn vectors<'a>(plot: &'a Plot, names: &[&str]) -> Result<Vec<&'a [f64]>, String> {
    power::validate_plots(std::slice::from_ref(plot), 1)?;
    if !plot.complex.is_empty() {
        return Err("expected real transient".into());
    }
    let t = plot.get("time").ok_or("missing time")?;
    if t.len() < 10001
        || t[0] > START + MAX_STEP
        || t[0] < START - MAX_STEP
        || (t[t.len() - 1] - END).abs() > 1e-10
        || t.windows(2)
            .any(|w| w[1] <= w[0] || w[1] - w[0] > MAX_STEP * 1.00001)
    {
        return Err("short, unordered or coarse pulse window".into());
    }
    let mut out = vec![t];
    for name in names {
        let y = plot.get(name).ok_or_else(|| format!("missing {name}"))?;
        if y.len() != t.len() || y.iter().any(|v| !v.is_finite()) {
            return Err(format!("invalid {name}"));
        }
        out.push(y);
    }
    Ok(out)
}

/// Exact first and second moments of the native piecewise-linear signal.
fn rms(t: &[f64], y: &[f64]) -> Result<f64, String> {
    let (mut area, mut square) = (0., 0.);
    for (dt, v) in t.windows(2).map(|t| t[1] - t[0]).zip(y.windows(2)) {
        area += dt * (v[0] + v[1]) / 2.;
        square += dt * (v[0] * v[0] + v[0] * v[1] + v[1] * v[1]) / 3.;
    }
    let duration = t[t.len() - 1] - t[0];
    let result = (square / duration - (area / duration).powi(2)).sqrt();
    if !result.is_finite() || result <= 0. {
        return Err("nonfinite or silent RMS".into());
    }
    Ok(result)
}

pub fn reference_rms(plot: &Plot) -> Result<f64, String> {
    let v = vectors(plot, &["mixed"])?;
    rms(v[0], v[1])
}

pub fn measure(plot: &Plot, reference_rms: f64) -> Result<Value, String> {
    if !reference_rms.is_finite() || reference_rms <= 0. {
        return Err("invalid reference RMS".into());
    }
    let v = vectors(
        plot,
        &[
            "vco2_saw",
            "vco2_vco2_reference",
            "vco2_comparator",
            "mixed",
        ],
    )?;
    let maximum = |y: &[f64]| y.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let minimum = |y: &[f64]| y.iter().copied().fold(f64::INFINITY, f64::min);
    let pulse = rms(v[0], v[4])?;
    let threshold = v[2].iter().sum::<f64>() / v[2].len() as f64;
    let peak = maximum(v[1]);
    let comparator_min = minimum(v[3]);
    let mut low = 0.;
    for (t, y) in v[0].windows(2).zip(v[3].windows(2)) {
        let fraction = if y[0] < 0. && y[1] < 0. {
            1.
        } else if y[0] >= 0. && y[1] >= 0. {
            0.
        } else {
            let cross = -y[0] / (y[1] - y[0]);
            if y[0] < 0. { cross } else { 1. - cross }
        };
        low += (t[1] - t[0]) * fraction;
    }
    let level = 20. * (pulse / reference_rms).log10();
    if ![peak, threshold, comparator_min, level, low]
        .iter()
        .all(|x| x.is_finite())
    {
        return Err("invalid pulse measurement".into());
    }
    Ok(
        json!({"saw_peak_volts":peak, "saw_peak_to_peak_volts":peak-minimum(v[1]),
        "threshold_volts":threshold, "margin_volts":peak-threshold,
        "mixer_pulse_rms_volts":pulse, "pulse_db_relative_to_vco1_saw":level,
        "comparator_min_volts":comparator_min, "comparator_max_volts":maximum(v[3]),
        "comparator_below_zero_fraction":low/(v[0][v[0].len()-1]-v[0][0])}),
    )
}
