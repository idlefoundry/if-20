//! Read sample arrays from stdin; the driver hash-checks and decodes cached WAVs in memory.
use ms20_lab::measurements;
use serde::Deserialize;
use serde_json::{Value, json};
use std::io::Read;

#[derive(Debug, Deserialize)]
struct Request {
    samples: Vec<f64>,
    rate: f64,
    mode: String,
    low: Option<f64>,
    high: Option<f64>,
    frequency: Option<f64>,
    shape: Option<String>,
    size: Option<usize>,
    hop: Option<usize>,
}
fn execute() -> Result<Value, String> {
    let mut input = String::new();
    std::io::stdin()
        .read_to_string(&mut input)
        .map_err(|e| e.to_string())?;
    let r: Request = serde_json::from_str(&input).map_err(|e| e.to_string())?;
    match r.mode.as_str() {
        "tone" => {
            let f = measurements::sampled_pitch(
                &r.samples,
                r.rate,
                r.low.ok_or("missing low")?,
                r.high.ok_or("missing high")?,
            )?;
            let note = (69. + 12. * (f / 440.).log2()).round() as u32;
            let nominal = 440. * 2_f64.powf((note as f64 - 69.) / 12.);
            Ok(
                json!({"frequency_hz":f,"midi_note":note,"nominal_hz":nominal,"cents_from_equal_temperament":1200.*(f/nominal).log2(),"harmonics":measurements::harmonic_ratios(&r.samples,r.rate,f)?,"shape":measurements::waveform_shape(&r.samples,r.rate,f,r.shape.as_deref().ok_or("missing shape")?)?}),
            )
        }
        "cycles" => {
            measurements::cycle_track(&r.samples, r.rate, r.frequency.ok_or("missing frequency")?)
        }
        "ridge" => measurements::resonance_ridge(
            &r.samples,
            r.rate,
            r.size.ok_or("missing size")?,
            r.hop.ok_or("missing hop")?,
            r.low.ok_or("missing low")?,
            r.high.ok_or("missing high")?,
        ),
        "peaks-band" => measurements::spectral_peak_track_in_band(
            &r.samples,
            r.rate,
            r.size.ok_or("missing size")?,
            r.hop.ok_or("missing hop")?,
            r.low.ok_or("missing low")?,
            r.high.ok_or("missing high")?,
        ),
        "peaks" => measurements::spectral_peak_track(
            &r.samples,
            r.rate,
            r.size.ok_or("missing size")?,
            r.hop.ok_or("missing hop")?,
        ),
        "noise" => measurements::noise_slope(&r.samples, r.rate),
        _ => Err("unknown measurement mode".into()),
    }
}
fn main() {
    match execute() {
        Ok(v) => println!("{v}"),
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
}
