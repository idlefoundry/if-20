//! Renders a key sequence through the whole pitch path (`hi::pitch::PitchPath`) to a text file of
//! 48 kHz samples (VCO 1's ramp, then VCO 2's, a line each): `legato_render PORTAMENTO OUT
//! model|DEVICE_FILE T1:KEY ... END`. `model`: the real-time path's own portamento (`key` at each
//! event, `release` at a release). A file: its second column as `vco1_cv` against its first (time from
//! the sequence's start), the keyboard solved at device level (`keyboard_play`). Both start at
//! rest with IC5's output at 0 V (diagnostic and listening).
use ms20::hi::pitch::PitchPath;
use ms20_circuit::{Panel, Trims, circuit::Build};
use std::io::Write;

const RATE: f64 = 48_000.0;

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let position: f64 = a
        .first()
        .ok_or("PORTAMENTO")?
        .parse()
        .map_err(|_| "PORTAMENTO")?;
    let out = a.get(1).ok_or("OUT")?;
    let source = a.get(2).ok_or("model or DEVICE_FILE")?;
    let mut events: Vec<(f64, i64)> = Vec::new();
    for e in &a[3..a.len() - 1] {
        let (t, k) = e.split_once(':').ok_or("T:KEY")?;
        events.push((
            t.parse().map_err(|_| "time")?,
            k.parse().map_err(|_| "key")?,
        ));
    }
    let end: f64 = a.last().ok_or("END")?.parse().map_err(|_| "END")?;
    let device: Option<(Vec<f64>, Vec<f64>)> = if source == "model" {
        None
    } else {
        let text = std::fs::read_to_string(source).map_err(|e| e.to_string())?;
        let (mut t, mut v) = (Vec::new(), Vec::new());
        for l in text.lines() {
            let mut w = l.split_whitespace();
            let (Some(a), Some(b)) = (w.next(), w.next()) else {
                continue;
            };
            let (a, b): (f64, f64) = (a.parse().map_err(|_| "time")?, b.parse().map_err(|_| "cv")?);
            if t.last().is_none_or(|&l| a > l) {
                t.push(a);
                v.push(b);
            }
        }
        Some((t, v))
    };
    let panel = Panel {
        portamento: position,
        ..Panel::default()
    };
    let mut path = PitchPath::new(
        &panel,
        &Trims::REFERENCE_2026_11_06,
        Build::REFERENCE_2026_11_06,
        RATE,
    )?;
    path.hold_at(0.0);
    let n = (end * RATE).round() as usize;
    let (mut one, mut two) = (Vec::with_capacity(n), Vec::with_capacity(n));
    let mut next = 0;
    for k in 0..n {
        let time = k as f64 / RATE;
        let y = match &device {
            Some((t, v)) => {
                let j = t.partition_point(|&x| x < time).clamp(1, t.len() - 1);
                let f = (time - t[j - 1]) / (t[j] - t[j - 1]);
                path.tick_cv(v[j - 1] + f * (v[j] - v[j - 1]))
            }
            None => {
                while next < events.len() && events[next].0 <= time + 1e-12 {
                    if events[next].1 >= 0 {
                        path.key(events[next].1 as usize);
                    } else {
                        path.release();
                    }
                    next += 1;
                }
                path.tick()
            }
        };
        one.push(y[0]);
        two.push(y[1]);
    }
    let mut f = std::io::BufWriter::new(std::fs::File::create(out).map_err(|e| e.to_string())?);
    for x in [one, two] {
        let line: Vec<String> = x.iter().map(|v| format!("{v:.9e}")).collect();
        writeln!(f, "{}", line.join(" ")).map_err(|e| e.to_string())?;
    }
    Ok(())
}
