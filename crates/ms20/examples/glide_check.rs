//! The glide's network on the audio grid (`hi::rt_net`): R30, VR10, R31, C7, J23, C6 with IC5's
//! input bias, and Q13 with R133, R134 and R132, its inputs IC4.a's output and Q13's base taken
//! from a device-level run of the whole keyboard (`portamento_probe`'s columns 7 and 5): `glide_check
//! POSITION PROBE RATE OUT`. Writes time and C6's voltage at each sample (diagnostic: the gate
//! network alone, its logic supplied).
use ms20::hi::{rt_net::RtNet, vco_prep::Net};
use ms20_circuit::{Panel, circuit, devices as md, part::Section};
use std::io::Write;

const PARTS: &[&str] = &[
    "R30", "VR10", "R31", "C7", "J23", "C6", "Q13", "R133", "R134", "R132",
];

fn main() -> Result<(), String> {
    let cal = ms20::calibration::from_env()?;
    let a: Vec<String> = std::env::args().skip(1).collect();
    let position: f64 = a
        .first()
        .ok_or("POSITION")?
        .parse()
        .map_err(|_| "POSITION")?;
    let probe = std::fs::read_to_string(a.get(1).ok_or("PROBE")?).map_err(|e| e.to_string())?;
    let rate: f64 = a.get(2).ok_or("RATE")?.parse().map_err(|_| "RATE")?;
    let out = a.get(3).ok_or("OUT")?;
    let rows: Vec<Vec<f64>> = probe
        .lines()
        .map(|l| {
            l.split_whitespace()
                .map(|v| v.parse().unwrap_or(f64::NAN))
                .collect()
        })
        .collect();
    let (t, buffer, base, storage): (Vec<f64>, Vec<f64>, Vec<f64>, Vec<f64>) = rows
        .iter()
        .filter(|r| r.len() >= 8)
        .map(|r| (r[0], r[7], r[5], r[2]))
        .fold((vec![], vec![], vec![], vec![]), |mut acc, r| {
            if acc.0.last().is_none_or(|&l| r.0 > l) {
                acc.0.push(r.0);
                acc.1.push(r.1);
                acc.2.push(r.2);
                acc.3.push(r.3);
            }
            acc
        });
    let at = |ys: &[f64], x: f64| {
        let k = t.partition_point(|&v| v < x).clamp(1, t.len() - 1);
        let f = (x - t[k - 1]) / (t[k] - t[k - 1]);
        ys[k - 1] + f * (ys[k] - ys[k - 1])
    };
    let panel = Panel {
        portamento: position,
        ..Panel::default()
    };
    let parts: Vec<_> = circuit::section_with(Section::Keyboard, &panel, &cal.trims, cal.build)?
        .into_iter()
        .filter(|p| PARTS.contains(&p.refdes.as_str()))
        .collect();
    let mut net = Net::of_parts(Section::Keyboard, &parts)?;
    let t0 = 0.9;
    net.fix("keyboard_key_buffer", at(&buffer, t0))?;
    net.fix("keyboard_key_hold_base", at(&base, t0))?;
    net.inject("keyboard_key_storage", md::CA3140_NULL.opamp.ib)?;
    let mut x = net.dc(&[])?;
    // C6 floats while J23 is held off: its charge is the device run's.
    for name in ["keyboard_key_storage", "J23:source"] {
        let k = net.index(name).ok_or(name)?;
        x[k] = at(&storage, t0);
    }
    let kb = net.index("keyboard_key_buffer").ok_or("buffer")?;
    let kh = net.index("keyboard_key_hold_base").ok_or("base")?;
    let ks = net.index("keyboard_key_storage").ok_or("storage")?;
    let mut rt = RtNet::from_state(net, rate, x)?;
    let mut f = std::io::BufWriter::new(std::fs::File::create(out).map_err(|e| e.to_string())?);
    let end = *t.last().ok_or("empty probe")?;
    let mut n = 1u64;
    loop {
        let time = t0 + n as f64 / rate;
        if time > end {
            break;
        }
        rt.set(kb, at(&buffer, time));
        rt.set(kh, at(&base, time));
        rt.step();
        if time >= 1.0 {
            writeln!(f, "{time:.12e} {:.12e}", rt.v(ks)).map_err(|e| e.to_string())?;
        }
        n += 1;
    }
    eprintln!("{:?}", rt.stats);
    Ok(())
}
