//! The listening comparison of the HI REV 1 filters (`docs/realtime/fidelity.md`): two cases,
//! the model at 192 kHz fed the calibration's drive itself and decimated by the production
//! path's decimator (the kit's `over::Half`, twice) to 48 kHz, beside ngspice 47's run of the
//! lab's bench (the same decks the tests run, from their cache). Writes `CASE-model.txt` (48 kHz
//! samples) and `CASE-ngspice.txt` (time, value) for SIGNAL OUT into OUT_DIR. Opens no audio
//! device.
//!
//!     cargo run -p ms20 --release --example listen_filter_hi2 -- OUT_DIR
use ms20::calibration::Calibration;
use ms20::hi::rev1::{Controls, Options, Rev1};
use ms20_circuit::{Panel, Trims, circuit::Build, part::Section};
use plugin_kit_circuit::over::Half;
use plugin_kit_spice::Ngspice;
use std::fmt::Write as _;
use std::io::Write;

const PERIOD: &str = include_str!("../tests/fixtures/rt-filter-hi-period.txt");

fn knots() -> Vec<(f64, f64)> {
    PERIOD
        .lines()
        .map(|s| {
            let v: Vec<f64> = s
                .split_whitespace()
                .map(|v| v.parse().expect("number"))
                .collect();
            (v[0], v[1])
        })
        .collect()
}

fn drive(k: &[(f64, f64)], t: f64) -> f64 {
    let t = t % k[k.len() - 1].0;
    let i = k.partition_point(|x| x.0 <= t).clamp(1, k.len() - 1);
    let ((t0, v0), (t1, v1)) = (k[i - 1], k[i]);
    v0 + (v1 - v0) * (t - t0) / (t1 - t0)
}

/// The tests' deck (`tests/common`), byte for byte, so the cached run is reused.
fn deck(panel: &Panel, source: &str, save: &[&str]) -> String {
    let base = ms20_lab::filters::deck_with(
        &[Section::HighPass, Section::LowPass, Section::VcaOutput],
        false,
        panel,
        &Trims::REFERENCE_2026_11_06,
        Build::REFERENCE_2026_11_06,
    )
    .expect("bench");
    let mut d = base.replace(
        "v_fixture_high_pass mixed 0 SIN(0 .001 500)",
        &format!("v_fixture_high_pass mixed 0 {source}"),
    );
    writeln!(d, ".save {}", save.join(" ")).expect("string");
    d
}

fn pwl(k: &[(f64, f64)], scale: f64) -> String {
    let mut s = String::from("PWL(");
    for &(t, x) in k {
        write!(s, "\n+ {t:.12e} {:.9e}", x * scale).expect("string");
    }
    s.push_str("\n+ r=0)");
    s
}

fn main() -> Result<(), String> {
    let out = std::path::PathBuf::from(std::env::args().nth(1).ok_or("usage: OUT_DIR")?);
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let ng = Ngspice::find().map_err(|e| e.to_string())?;
    let cache = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/rt-filter-hi/test-cache");
    let k = knots();
    let mut lp77 = Panel::default();
    (lp77.high_pass.cutoff, lp77.high_pass.peak) = (0.0, 0.0);
    (lp77.low_pass.cutoff, lp77.low_pass.peak) = (0.7, 0.7);
    lp77.volume = 1.0;
    let mut sweep = Panel::default();
    (sweep.high_pass.cutoff, sweep.high_pass.peak) = (0.0, 0.0);
    (sweep.low_pass.cutoff, sweep.low_pass.peak) = (0.3, 0.7);
    sweep.low_pass.eg_depth = 1.0;
    sweep.volume = 1.0;
    let ramp = |t: f64| 8.0 * ((t - 0.05) / 0.3).clamp(0.0, 1.0);
    for (name, p, stop, tran, swept) in [
        ("lp7-peak7", &lp77, 0.45, "tran 1u 0.45 0.25 1u", false),
        ("eg2-sweep", &sweep, 0.36, "tran 1u 0.36 0.04 1u", true),
    ] {
        let mut d = deck(
            p,
            &pwl(&k, 1.0),
            &if swept {
                vec!["v(lp_out)", "v(signal_output)"]
            } else {
                vec!["v(mixed)", "v(lp_out)", "v(signal_output)"]
            },
        );
        if swept {
            d = d.replace(
                "v_fixture_filter_envelope eg2_vcf 0 0",
                "v_fixture_filter_envelope eg2_vcf 0 PWL(0 0 0.05 0 0.35 8)",
            );
        }
        let plots = ms20_lab::power::run_cached(&ng, &d, &[tran], &cache)?;
        let (t, v) = (plots[0].vec("time"), plots[0].vec("v(signal_output)"));
        let mut f = std::io::BufWriter::new(
            std::fs::File::create(out.join(format!("{name}-ngspice.txt")))
                .map_err(|e| e.to_string())?,
        );
        for (t, v) in t.iter().zip(v) {
            writeln!(f, "{t:.12e} {v:.12e}").map_err(|e| e.to_string())?;
        }
        f.flush().map_err(|e| e.to_string())?;
        // The model at 192 kHz, decimated twice.
        let rate = 192_000.0;
        // The deck's calibration, whatever the default.
        let mut m = Rev1::on(
            Calibration::REFERENCE_2026_11_06,
            rate,
            None,
            p,
            Controls::default(),
            true,
            drive(&k, 0.0),
            Options::DEFAULT,
        )?;
        let (mut d1, mut d2) = (Half::new(), Half::new());
        let rest = m.step(drive(&k, 0.0))[2];
        d1.fill(rest);
        d2.fill(rest);
        let delay = d1.delay() as f64 / 2.0 + d2.delay() as f64;
        let mut f = std::io::BufWriter::new(
            std::fs::File::create(out.join(format!("{name}-model.txt")))
                .map_err(|e| e.to_string())?,
        );
        writeln!(
            f,
            "# 48 kHz from t = 1/48000 s; decimator delay {delay} samples"
        )
        .map_err(|e| e.to_string())?;
        let mut buf = [0.0; 4];
        for n in 1..=(stop * rate) as usize / 4 {
            for (i, b) in buf.iter_mut().enumerate() {
                let t = (4 * (n - 1) + i + 1) as f64 / rate;
                if swept {
                    m.set_controls(Controls {
                        eg2_vcf: ramp(t),
                        ..Controls::default()
                    })?;
                }
                *b = m.step(drive(&k, t))[2];
            }
            let y = d2.push(d1.push(buf[0], buf[1]), d1.push(buf[2], buf[3]));
            writeln!(f, "{y:.12e}").map_err(|e| e.to_string())?;
        }
        f.flush().map_err(|e| e.to_string())?;
        if m.total().capped > 0 {
            return Err("capped solves".into());
        }
        eprintln!("{name}: {:?}", m.total());
    }
    Ok(())
}
