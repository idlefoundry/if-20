//! Development probe: the accepted contour fed with a stored fine ngspice run's gates,
//! either analog (as ngspice gives them) or as ideal logic switched at their 7.5 V crossings.
//! Usage: eg2_gate_probe <plot0.raw>

use ms20::hi::eg2::{Gates, Timing};
use ms20_circuit::{Panel, Trims, circuit::Build};

fn interp(t: &[f64], v: &[f64], at: f64) -> f64 {
    let k = t.partition_point(|x| *x < at).clamp(1, t.len() - 1);
    v[k - 1] + (v[k] - v[k - 1]) * (at - t[k - 1]) / (t[k] - t[k - 1])
}

fn main() -> Result<(), String> {
    let path = std::env::args().nth(1).ok_or("raw path")?;
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let plot = plugin_kit_spice::parse_raw(&bytes)
        .map_err(|e| e.to_string())?
        .remove(0);
    let t = plot.get("time").ok_or("time")?;
    let g = |n: &str| plot.get(n).ok_or(format!("missing {n}"));
    let (ag, dg, hl, vca) = (
        g("eg2_attack_gate")?,
        g("eg2_decay_gate")?,
        g("eg2_hold_logic")?,
        g("eg2_vca")?,
    );
    let mut panel = Panel::default();
    panel.eg2.decay = 0.175;
    panel.eg2.sustain = 0.5;
    panel.eg2.release = 0.215;
    let lo = |v: &[f64], f: fn(f64, f64) -> f64| v.iter().copied().fold(v[0], f);
    let rails = [
        (lo(ag, f64::min), lo(ag, f64::max)),
        (lo(dg, f64::min), lo(dg, f64::max)),
        (lo(hl, f64::min), lo(hl, f64::max)),
    ];
    eprintln!("gate rails {rails:?}");
    for mode in [
        "analog",
        "logic",
        "ag-analog",
        "hl-analog",
        "h2",
        "h5",
        "h10",
        "h20",
    ] {
        let mut m = Timing::new(&panel, &Trims::FACTORY, Build::DRAWING)?;
        let mut worst = (0.0f64, 0.0);
        let mut at = 0.0;
        let stop = 0.4;
        let mut next_print = 0usize;
        let marks = [0.0636, 0.064, 0.0645, 0.150, 0.1729, 0.1735, 0.27, 0.35];
        while at < stop - 1e-12 {
            let fine = [
                0.050, 0.057, 0.0632, 0.150, 0.152, 0.170, 0.1724, 0.1726, 0.272,
            ]
            .iter()
            .any(|&e| at > e - 1e-3 && at < e + 2e-3);
            let hold = mode
                .strip_prefix('h')
                .and_then(|s| s.parse::<f64>().ok())
                .map(|us| us * 1e-6);
            let h = if fine { 0.5e-6 } else { 1.0 / 48_000.0 };
            // Gates held piecewise constant over `hold`, sampled at each hold interval's middle.
            let mid = match hold {
                Some(w) => ((at + 0.25e-6) / w).floor() * w + 0.5 * w,
                None => at + 0.5 * h,
            };
            let pick = |v: &[f64], r: (f64, f64), which: &str| {
                let a = interp(t, v, mid);
                let q = mode
                    .strip_prefix("ag-q")
                    .and_then(|s| s.parse::<f64>().ok());
                if mode == "analog"
                    || mode.starts_with('h') && !mode.starts_with("hl")
                    || mode == format!("{which}-analog")
                {
                    a
                } else if let (Some(q), "ag") = (q, which) {
                    // Nearest of levels q volts apart from the low rail: piecewise constant.
                    (r.0 + ((a - r.0) / q).round() * q).min(r.1)
                } else if a > 7.5 {
                    r.1
                } else {
                    r.0
                }
            };
            let gates = Gates {
                attack: pick(ag, rails[0], "ag"),
                decay: pick(dg, rails[1], "dg"),
                hold: pick(hl, rails[2], "hl"),
            };
            let y = m.step(gates, h)?;
            at += h;
            let e = y.vca - interp(t, vca, at);
            if e.abs() > worst.0.abs() {
                worst = (e, at);
            }
            if next_print < marks.len() && at >= marks[next_print] {
                println!("{mode} t {at:.6} vca error {:+.4} mV", e * 1e3);
                next_print += 1;
            }
        }
        println!("{mode}: worst {:+.4} mV at {:.6}", worst.0 * 1e3, worst.1);
    }
    Ok(())
}
