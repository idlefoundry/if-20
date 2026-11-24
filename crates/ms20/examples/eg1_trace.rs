//! Traces EG1's model at a fine step around a time: `eg1_trace <d> <a> <r> <on> <off> <from> <to> <step>`.
use ms20::hi::eg1::Eg1;
use ms20_circuit::Panel;
fn main() -> Result<(), String> {
    let a: Vec<f64> = std::env::args()
        .skip(1)
        .map(|s| s.parse().expect("present"))
        .collect();
    let cal = ms20::calibration::from_env()?;
    let mut p = Panel::default();
    (p.eg1.delay, p.eg1.attack, p.eg1.release) = (a[0], a[1], a[2]);
    let knots = ms20_lab::eg1_mg_hi::trigger_knots(&[(a[3], a[4])], 5.0);
    let level = |t: f64| {
        let i = knots
            .partition_point(|x| x.0 <= t)
            .clamp(1, knots.len() - 1);
        let ((ta, va), (tb, vb)) = (knots[i - 1], knots[i]);
        if t >= tb {
            vb
        } else {
            va + (vb - va) * (t - ta) / (tb - ta)
        }
    };
    let mut m = Eg1::new(&p, &cal, 48_000.0)?;
    let (from, to, step) = (a[5], a[6], a[7]);
    let mut t = 0.0;
    while t < to {
        let h = if t < from - 1e-4 {
            1.0 / 48_000.0
        } else {
            step
        };
        let end = (t + h).min(to);
        let y = m.advance(level(t), level(end), end - t)?;
        t = end;
        if t >= from {
            let (c39, g) = m.delay_state();
            println!(
                "{t:.9} trig {:.4} c39 {c39:.6} gate {g:.5} ctl {:.4} env {:.6}",
                level(t),
                y.control,
                y.env
            );
        }
    }
    Ok(())
}
