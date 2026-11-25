//! Sweeps the MG's preparation over panels: `mg_sweep`.
use ms20::hi::mg_prep::{POINTS, Prep, tau};
use ms20_circuit::Panel;
fn main() -> Result<(), String> {
    let cal = ms20::calibration::from_env()?;
    let args: Vec<f64> = std::env::args()
        .skip(1)
        .map(|s| s.parse().expect("present"))
        .collect();
    let rates = if args.is_empty() {
        vec![0.0, 0.25, 0.5, 0.75, 1.0]
    } else {
        vec![args[0]]
    };
    let shapes = if args.len() > 1 {
        vec![args[1]]
    } else {
        vec![0.0, 0.05, 0.25, 0.5, 0.75, 0.95, 1.0]
    };
    for &r in &rates {
        for &sh in &shapes {
            let mut p = Panel::default();
            (p.mg_rate, p.mg_shape) = (r, sh);
            let t = std::time::Instant::now();
            let mut prep = Prep::new(&p, &cal)?;
            if let Ok(v) = std::env::var("MG_TOL") {
                let v: Vec<f64> = v.split(',').map(|x| x.parse().expect("present")).collect();
                prep.tol.abs = v[0];
                prep.tol.rel = v[1];
                prep.h_max = v[2];
            }
            let [hi, lo] = prep.pair()?;
            let el = t.elapsed();
            for (n, s) in [("high", &hi), ("low", &lo)] {
                let rmax = s.residual.iter().fold(0.0f64, |a, b| a.max(b.abs()));
                let r400 = s
                    .residual
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| tau(*i) > 400e-6)
                    .fold(0.0f64, |a, (_, b)| a.max(b.abs()));
                println!(
                    "rate {r:.2} shape {sh:.2} {n}: s0 {:.6} s1 {:.3e} start {:.6} offset {:+.6} resid max {:.3e} after400 {:.3e} q {:.4} pulse {:.4} work {:?} ({:?})",
                    s.s0, s.s1, s.start, s.offset, rmax, r400, s.levels[0], s.levels[2], s.work, el
                );
            }
            let _ = POINTS;
        }
    }
    Ok(())
}
