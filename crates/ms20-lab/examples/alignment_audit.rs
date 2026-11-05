//! Offline known-waveform witness for D59's residual measurement proposal.
use ms20_lab::{audio, convergence, measurements};
use plugin_kit_spice::Plot;
use serde_json::json;
use std::f64::consts::TAU;

fn waveform(time: f64, shift: f64, harmonics: usize) -> f64 {
    (1..=harmonics)
        .map(|k| (TAU * 523.8 * k as f64 * (time + shift)).sin() / k as f64)
        .sum()
}
fn audit() -> Result<serde_json::Value, String> {
    let duration = 0.3;
    let step = 0.5e-6;
    let shift = 0.37 / f64::from(audio::RATE);
    let mut results = Vec::new();
    for harmonics in [1, 10, 83] {
        let direct = |shift| {
            (0..(duration * f64::from(audio::RATE)) as usize)
                .map(|i| waveform(i as f64 / f64::from(audio::RATE), shift, harmonics) as f32)
                .collect::<Vec<_>>()
        };
        let converted = |shift| {
            let time: Vec<_> = (0..=600_000).map(|i| i as f64 * step).collect();
            let signal = time
                .iter()
                .map(|&t| waveform(t, shift, harmonics))
                .collect();
            let plot = Plot {
                name: "known phase-shifted periodic waveform".into(),
                names: vec!["time".into(), "v(signal)".into(), "v(vco1_ramp)".into()],
                real: vec![
                    time.clone(),
                    signal,
                    time.iter().map(|&t| waveform(t, shift, 1)).collect(),
                ],
                complex: vec![],
            };
            let measured = measurements::ramp_pitch(&plot, "vco1_ramp", 0.130014, 0.185014)?;
            Ok::<_, String>((
                audio::from_plot_with_step(&plot, "signal", duration, step)?,
                measured["frequency_hz"]
                    .as_f64()
                    .ok_or("missing known-waveform period")?,
            ))
        };
        for (stage, a, b) in [
            (
                "alignment_only",
                (direct(0.), 523.8),
                (direct(shift), 523.8),
            ),
            ("converter_and_alignment", converted(0.)?, converted(shift)?),
        ] {
            let (db, scale, offset) =
                convergence::aligned_residual(&a.0, &b.0, 0.130014, 0.185014, 1. / a.1, 1. / b.1)?;
            results.push(json!({"stage":stage,"reference_measured_hz":a.1,"candidate_measured_hz":b.1,"harmonics":harmonics,"highest_hz":523.8 * harmonics as f64,"residual_db":db,"passes":db<=-55.,"alignment_scale":scale,"offset_seconds":offset}));
        }
    }
    Ok(
        json!({"kind":"offline analytic waveform witness; no circuit simulation","frequency_hz":523.8,"phase_shift_seconds":shift,"native_step_seconds":step,"window_seconds":[0.130014,0.185014],"target_db":-55.,"results":results}),
    )
}
fn main() -> Result<(), String> {
    println!(
        "{}",
        serde_json::to_string_pretty(&audit()?).map_err(|e| e.to_string())?
    );
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn converter_and_alignment_preserve_known_periodic_shapes_across_phase() {
        let result = audit().expect("known waveforms through the current measurement pipeline");
        let cases = result["results"].as_array().expect("six waveform cases");
        assert_eq!(cases.len(), 6);
        for case in cases {
            let db = case["residual_db"].as_f64().expect("finite residual");
            assert!(db.is_finite() && db <= -55., "{case}");
            assert_eq!(case["passes"], true);
        }
    }
}
