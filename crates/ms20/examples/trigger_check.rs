//! The trigger in real time (`hi::trigger`) through a key sequence, as `keyboard_play` plays it
//! offline: `trigger_check RATE OUT T1:KEY ... END` (a key -1 releases; at rest for 1 s first,
//! times from then). Writes time and the trigger output at each sample (diagnostic).
use ms20::hi::trigger::Trigger;
use ms20_circuit::Panel;
use std::io::Write;

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let rate: f64 = a.first().ok_or("RATE")?.parse().map_err(|_| "RATE")?;
    let out = a.get(1).ok_or("OUT")?;
    let mut events: Vec<(f64, bool)> = Vec::new();
    for e in &a[2..a.len() - 1] {
        let (t, k) = e.split_once(':').ok_or("T:KEY")?;
        let k: i64 = k.parse().map_err(|_| "key")?;
        events.push((t.parse().map_err(|_| "time")?, k >= 0));
    }
    let end: f64 = a.last().ok_or("END")?.parse().map_err(|_| "END")?;
    let mut tr = Trigger::new(
        &Panel::default(),
        &ms20::calibration::from_env()?,
        rate,
        1e6,
    )?;
    let mut f = std::io::BufWriter::new(std::fs::File::create(out).map_err(|e| e.to_string())?);
    let (mut held, mut next) = (false, 0);
    let mut n = 0u64;
    loop {
        // Sample n covers (n / rate, (n + 1) / rate]; an event takes effect from the sample
        // that starts at or after it (the grid here puts every event on a sample boundary).
        let t = n as f64 / rate;
        if t >= end {
            break;
        }
        while next < events.len() && events[next].0 <= t + 1e-12 {
            held = events[next].1;
            next += 1;
        }
        let v = tr.tick(held);
        writeln!(f, "{:.12e} {v:.12e}", (n + 1) as f64 / rate).map_err(|e| e.to_string())?;
        n += 1;
    }
    Ok(())
}
