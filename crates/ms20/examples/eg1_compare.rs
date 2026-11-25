//! EG1's HI model against its ngspice bench, one case:
//! `eg1_compare <delay> <attack> <release> <stop> <on> <off> [<on> <off> ...]` (electrical
//! fractions; `MS20_CALIBRATION` picks the build). Prints events, offsets and differences.

use ms20::hi::eg1::{Eg1, Event};
use ms20_circuit::Panel;

const RATE: f64 = 48_000.0;

fn main() -> Result<(), String> {
    let a: Vec<f64> = std::env::args()
        .skip(1)
        .map(|s| s.parse::<f64>().map_err(|e| e.to_string()))
        .collect::<Result<_, _>>()?;
    if a.len() < 6 || !a.len().is_multiple_of(2) {
        return Err("usage: delay attack release stop on off [on off ...]".into());
    }
    let cal = ms20::calibration::from_env()?;
    let mut p = Panel::default();
    (p.eg1.delay, p.eg1.attack, p.eg1.release) = (a[0], a[1], a[2]);
    let stop = a[3];
    let notes: Vec<(f64, f64)> = a[4..].chunks(2).map(|c| (c[0], c[1])).collect();
    let knots = ms20_lab::eg1_mg_hi::trigger_knots(&notes, 5.0);
    let t0 = std::time::Instant::now();
    let mut m = Eg1::new(&p, &cal, RATE)?;
    eprintln!(
        "prepared in {:?}; threshold {:.6} V",
        t0.elapsed(),
        m.trigger_threshold()
    );
    m.record_events();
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
    let n = (stop * RATE) as usize;
    let mut times = vec![0.0];
    let o = m.output();
    let mut cols: [Vec<f64>; 7] = std::array::from_fn(|_| Vec::with_capacity(n + 1));
    let push = |cols: &mut [Vec<f64>; 7], o: &ms20::hi::eg1::Output| {
        for (c, v) in cols
            .iter_mut()
            .zip([o.env, o.buffer, o.negative, o.reverse, o.vco, o.j12, o.mvca])
        {
            c.push(v);
        }
    };
    push(&mut cols, &o);
    let t1 = std::time::Instant::now();
    for k in 1..=n {
        let end = k as f64 / RATE;
        let mut y = None;
        while m.time < end - 1e-15 {
            let at = m.time;
            let next = knots
                .iter()
                .map(|x| x.0)
                .find(|&t| t > at + 1e-15)
                .unwrap_or(end)
                .min(end);
            y = Some(m.advance(level(at), level(next), next - at)?);
        }
        times.push(end);
        push(&mut cols, &y.expect("output"));
    }
    eprintln!(
        "ran {n} samples in {:?} ({:?}/sample, debug or release as built); counters {:?}",
        t1.elapsed(),
        t1.elapsed() / n as u32,
        m.counters
    );
    let events: Vec<(f64, f64)> = m
        .events
        .as_ref()
        .expect("present")
        .iter()
        .filter_map(|(t, e)| match e {
            Event::AttackOn => Some((*t, 1.0)),
            Event::AttackOff => Some((*t, -1.0)),
            _ => None,
        })
        .collect();
    eprintln!("model events {:?}", m.events.as_ref().expect("present"));
    let ng = plugin_kit_spice::Ngspice::find().map_err(|e| e.to_string())?;
    let work = std::env::temp_dir().join(format!("eg1-compare-{}", std::process::id()));
    let plot = ms20_lab::eg1_mg_hi::run_eg1(
        &ng,
        cal.build,
        &cal.trims,
        &p,
        &notes,
        5.0,
        stop,
        std::env::var("EG1_STEP")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(1.0 / RATE),
        &work,
    )?;
    let _ = std::fs::remove_dir_all(&work);
    if let (Some(t), Some(c)) = (plot.get("time"), plot.get("eg1_trigger_collector")) {
        eprintln!(
            "reference collector crossings {:?}",
            ms20_lab::eg1_mg_hi::crossings(t, c, 7.5)
        );
    }
    match ms20_lab::eg1_mg_hi::compare_eg1(&plot, &events, &times, &cols, stop, 1.0 / RATE) {
        Ok(c) => {
            println!("reference events {:?}", c.reference);
            println!(
                "offsets us {:?}",
                c.offsets.iter().map(|o| o * 1e6).collect::<Vec<_>>()
            );
            println!(
                "aligned mV {:?}",
                c.aligned.iter().map(|o| o * 1e3).collect::<Vec<_>>()
            );
            println!("aligned at {:?}", c.aligned_at);
            println!(
                "absolute mV {:?}",
                c.absolute.iter().map(|o| o * 1e3).collect::<Vec<_>>()
            );
            println!("points {}", c.points);
        }
        Err(e) => println!("compare: {e}"),
    }
    Ok(())
}
