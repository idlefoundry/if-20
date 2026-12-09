//! The SPICE-to-neural correctors (`ms20::hi::neural`) for their scorecard
//! (`docs/spice-neural.md`).
//!
//!     spice_neural_verify render DATASET_DIR OUT_DIR [--split holdout|train|all]
//!         each corner's corrected output from the dataset's stimulus and the real-time model's
//!         own output (`.x`, `.rt`, `.rt2`), as little-endian f64 (`OUT_DIR/<name>.<block>.f64`)
//!         for the parity check against `scripts/spice-neural/corrector.py`
//!     spice_neural_verify bench [--out-json PATH]
//!         the cost at 48 kHz: each corrector alone, and REV 1 and REV 2 HI paths with and
//!         without theirs (a 110 Hz sawtooth, LP 0.7 PEAK 0.7), in 512-frame blocks
use ms20::calibration::Calibration;
use ms20::hi::neural::{Block, Corrector, NeuralPath};
use ms20::hi::rev1::{self, Controls, Options, Rate, Read};
use ms20::hi::rev2;
use ms20_circuit::Panel;
use ms20_circuit::circuit::Filters;
use std::path::{Path, PathBuf};
use std::time::Instant;

fn read_f64(p: &Path) -> Vec<f64> {
    let b = std::fs::read(p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
    b.chunks_exact(8)
        .map(|c| f64::from_le_bytes(c.try_into().expect("8 bytes")))
        .collect()
}

fn write_f64(p: &Path, v: &[f64]) {
    let mut b = Vec::with_capacity(v.len() * 8);
    for x in v {
        b.extend_from_slice(&x.to_le_bytes());
    }
    std::fs::write(p, b).expect("write");
}

fn field<'a>(line: &'a str, key: &str) -> &'a str {
    let k = format!("\"{key}\":");
    let i = line
        .find(&k)
        .unwrap_or_else(|| panic!("no {key} in {line}"))
        + k.len();
    let rest = &line[i..];
    let rest = rest.trim_start_matches('"');
    let end = rest.find(['"', ',', '}']).expect("end");
    &rest[..end]
}

fn knobs_of(line: &str) -> [f64; 4] {
    let i = line.find("\"knobs\":[").expect("knobs") + 9;
    let j = line[i..].find(']').expect("]") + i;
    let v: Vec<f64> = line[i..j]
        .split(',')
        .map(|s| s.trim().parse().expect("knob"))
        .collect();
    [v[0], v[1], v[2], v[3]]
}

fn bench_one(name: &str, mut f: impl FnMut(f64) -> f64) -> (String, f64, f64) {
    let n_blocks = 600;
    let mut sink = 0.0;
    let mut worst = 0.0f64;
    let saw = |i: usize| 0.5 * (2.0 * (i as f64 / 48_000.0 * 110.0).fract() - 1.0);
    for i in 0..4800 {
        sink += f(saw(i));
    }
    let t0 = Instant::now();
    let mut i = 0;
    for _ in 0..n_blocks {
        let tb = Instant::now();
        for _ in 0..512 {
            sink += f(saw(i));
            i += 1;
        }
        worst = worst.max(tb.elapsed().as_secs_f64());
    }
    let el = t0.elapsed().as_secs_f64();
    let pct = 100.0 * el / (n_blocks as f64 * 512.0 / 48_000.0);
    println!(
        "{name}: {pct:.3} % of one core ({:.2} us a 512-frame block, worst {:.1} us) [{sink:.3}]",
        el / n_blocks as f64 * 1e6,
        worst * 1e6
    );
    (name.to_string(), pct, worst * 1e6)
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let opt = |k: &str| {
        args.iter()
            .position(|a| a == k)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    match args.first().map(String::as_str) {
        Some("render") => {
            let ds = PathBuf::from(&args[1]);
            let out = PathBuf::from(&args[2]);
            std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
            let split = opt("--split").unwrap_or_else(|| "all".into());
            let man =
                std::fs::read_to_string(ds.join("manifest.json")).map_err(|e| e.to_string())?;
            for line in man.lines().filter(|l| l.starts_with("{\"name\"")) {
                let sp = field(line, "split");
                if split != "all" && sp != split {
                    continue;
                }
                let name = field(line, "name");
                let block = field(line, "block");
                let base = ds.join(field(line, "base"));
                let kn = knobs_of(line);
                let x = read_f64(&base.with_extension("x"));
                let jobs: Vec<(Block, &str, &str)> = match block {
                    "rev1" => vec![(Block::Rev1, "rt", "rev1")],
                    "rev2" => vec![(Block::Rev2, "rt", "rev2")],
                    _ => vec![
                        (Block::EspAmp, "rt", "esp_amp"),
                        (Block::EspBpf, "rt2", "esp_bpf"),
                    ],
                };
                for (b, ext, tag) in jobs {
                    let rt = read_f64(&base.with_extension(ext));
                    let mut c = Corrector::new(b, kn);
                    let y: Vec<f64> = x
                        .iter()
                        .zip(&rt)
                        .map(|(&xi, &ri)| c.process(xi, ri))
                        .collect();
                    if y.iter().any(|v| !v.is_finite()) {
                        return Err(format!("{name}: non-finite"));
                    }
                    write_f64(&out.join(format!("{name}.{tag}.f64")), &y);
                }
            }
            eprintln!("rendered into {}", out.display());
        }
        Some("bench") => {
            let mut rows = Vec::new();
            for b in [Block::Rev1, Block::Rev2, Block::EspAmp, Block::EspBpf] {
                let mut c = Corrector::new(b, [0.3, 0.6, 0.7, 0.7]);
                rows.push(bench_one(&format!("{b:?} corrector alone"), |x| {
                    c.process(x, 0.9 * x)
                }));
            }
            let mut p = Panel::default();
            (p.high_pass.cutoff, p.high_pass.peak) = (0.0, 0.0);
            (p.low_pass.cutoff, p.low_pass.peak) = (0.7, 0.7);
            p.volume = 1.0;
            for (label, cal) in [
                ("REV 1", Calibration::REFERENCE_2026_11_23),
                (
                    "REV 2",
                    Calibration::REFERENCE_2026_11_23.with_filters(Filters::Klm307),
                ),
            ] {
                if cal.build.filters == Filters::Klm307 {
                    let mut m = rev2::Path::on(
                        cal,
                        Read::SignalOut,
                        48_000.0,
                        Rate::Hi,
                        &p,
                        Controls::default(),
                        Options::DEFAULT,
                    )?;
                    rows.push(bench_one(&format!("{label} HI path"), |x| m.process(x)));
                } else {
                    let mut m = rev1::Path::on(
                        cal,
                        Read::SignalOut,
                        48_000.0,
                        Rate::Hi,
                        &p,
                        Controls::default(),
                        Options::DEFAULT,
                    )?;
                    rows.push(bench_one(&format!("{label} HI path"), |x| m.process(x)));
                }
                let mut np = NeuralPath::on(cal, 48_000.0, &p, Controls::default())?;
                assert!(
                    np.corrected(),
                    "{label}: the corrector is not active at 48 kHz"
                );
                rows.push(bench_one(&format!("{label} HI path + corrector"), |x| {
                    np.process(x)
                }));
            }
            if let Some(path) = opt("--out-json") {
                let body: Vec<String> = rows
                    .iter()
                    .map(|(n, p, w)| {
                        format!("{{\"name\":\"{n}\",\"cpu_pct\":{p},\"worst_block_us\":{w}}}")
                    })
                    .collect();
                std::fs::write(path, format!("[{}]\n", body.join(",\n")))
                    .map_err(|e| e.to_string())?;
            }
        }
        _ => {
            return Err(
                "usage: spice_neural_verify render DATASET OUT [--split S] | bench [--out-json P]"
                    .into(),
            );
        }
    }
    Ok(())
}
