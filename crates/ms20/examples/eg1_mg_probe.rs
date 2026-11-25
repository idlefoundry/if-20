//! Dumps EG1's or the MG's ngspice bench (`ms20_lab::eg1_mg_hi`) to CSV for study:
//!
//! `eg1_mg_probe eg1 <delay> <attack> <release> <on> <off> <stop> <step> <out.csv>`
//! `eg1_mg_probe mg <rate> <shape> <stop> <step> <out.csv>`
//!
//! Controls are electrical fractions; the calibration is `MS20_CALIBRATION` (default 2026-11-23).

use ms20_circuit::Panel;
use std::io::Write;

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().collect();
    let f = |i: usize| -> Result<f64, String> {
        a.get(i)
            .ok_or("missing argument")?
            .parse::<f64>()
            .map_err(|e| e.to_string())
    };
    let cal = ms20::calibration::from_env()?;
    let ng = plugin_kit_spice::Ngspice::find().map_err(|e| e.to_string())?;
    let work = std::env::temp_dir().join(format!("eg1-mg-probe-{}", std::process::id()));
    let mut p = Panel::default();
    let (plot, names, out): (_, &[&str], _) = match a.get(1).map(String::as_str) {
        Some("eg1") => {
            (p.eg1.delay, p.eg1.attack, p.eg1.release) = (f(2)?, f(3)?, f(4)?);
            let notes = [(f(5)?, f(6)?)];
            let plot = ms20_lab::eg1_mg_hi::run_eg1(
                &ng,
                cal.build,
                &cal.trims,
                &p,
                &notes,
                5.0,
                f(7)?,
                f(8)?,
                &work,
            )?;
            (plot, &ms20_lab::eg1_mg_hi::EG1_NAMES[..], a[9].clone())
        }
        Some("mg") => {
            (p.mg_rate, p.mg_shape) = (f(2)?, f(3)?);
            let plot = ms20_lab::eg1_mg_hi::run_mg(
                &ng,
                cal.build,
                &cal.trims,
                &p,
                f(4)?,
                f(5)?,
                &std::env::var("MG_OPTIONS").unwrap_or_default(),
                &work,
            )?;
            (plot, &ms20_lab::eg1_mg_hi::MG_NAMES[..], a[6].clone())
        }
        _ => return Err("usage: eg1 ... | mg ...".into()),
    };
    let t = plot.get("time").ok_or("time")?;
    let cols: Vec<&[f64]> = names.iter().map(|n| plot.get(n).expect("saved")).collect();
    let mut w = std::io::BufWriter::new(std::fs::File::create(&out).map_err(|e| e.to_string())?);
    write!(w, "time").map_err(|e| e.to_string())?;
    for n in names {
        write!(w, ",{n}").map_err(|e| e.to_string())?;
    }
    writeln!(w).map_err(|e| e.to_string())?;
    for k in 0..t.len() {
        write!(w, "{:.12e}", t[k]).map_err(|e| e.to_string())?;
        for c in &cols {
            write!(w, ",{:.9e}", c[k]).map_err(|e| e.to_string())?;
        }
        writeln!(w).map_err(|e| e.to_string())?;
    }
    let _ = std::fs::remove_dir_all(&work);
    eprintln!("{} points to {out}", t.len());
    Ok(())
}
