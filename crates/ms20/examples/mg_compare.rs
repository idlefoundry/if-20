//! The MG's HI model against its ngspice bench: `mg_compare <rate> <shape> <periods>`
//! (electrical fractions; `MS20_CALIBRATION` picks the build).
use ms20::hi::mg::Mg;
use ms20_circuit::Panel;
const RATE: f64 = 48_000.0;
fn main() -> Result<(), String> {
    let a: Vec<f64> = std::env::args()
        .skip(1)
        .map(|s| s.parse().expect("present"))
        .collect();
    let cal = ms20::calibration::from_env()?;
    let mut p = Panel::default();
    (p.mg_rate, p.mg_shape) = (a[0], a[1]);
    let t0 = std::time::Instant::now();
    let mut m = Mg::new(&p, &cal, RATE)?;
    eprintln!(
        "grid prepared in {:.2} s on {} threads (this process: {:?})",
        m.grid().seconds,
        m.grid().threads,
        t0.elapsed()
    );
    // The period from the model's own first cycles, then the run.
    let mut times = Vec::new();
    let mut cols: [Vec<f64>; 3] = Default::default();
    let mut k = 0usize;
    let mut probe = m.clone();
    probe.record_events();
    while probe.events.as_ref().expect("present").len() < 3 && k < 48_000 * 40 {
        probe.step();
        k += 1;
    }
    let ev = probe.events.expect("present");
    let period = ev[2].0 - ev[0].0;
    let stop = 1e-3 + period * a[2];
    let n = (stop * RATE) as usize;
    let t1 = std::time::Instant::now();
    for k in 0..=n {
        let y = if k == 0 { m.output() } else { m.step() };
        times.push(k as f64 / RATE);
        cols[0].push(y.triangle);
        cols[1].push(y.square);
        cols[2].push(y.pulse);
    }
    eprintln!(
        "model period ~{period:.6} s; {n} samples in {:?}",
        t1.elapsed()
    );
    let ng = plugin_kit_spice::Ngspice::find().map_err(|e| e.to_string())?;
    let work = std::env::temp_dir().join(format!("mg-compare-{}", std::process::id()));
    let step = std::env::var("MG_STEP")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or((period / 10_000.0).clamp(2e-6, 1e-4));
    let plot = ms20_lab::eg1_mg_hi::run_mg(
        &ng,
        cal.build,
        &cal.trims,
        &p,
        stop + period,
        step,
        "reltol=1e-6",
        &work,
    )?;
    let _ = std::fs::remove_dir_all(&work);
    if std::env::var_os("MG_DUMP").is_some() {
        let rt = plot.get("time").expect("time");
        let rq = plot.get("mg_square_drive").expect("square");
        let rtri = plot.get("mg_triangle_drive").expect("triangle");
        let re = ms20_lab::eg1_mg_hi::crossings(rt, rq, 0.0);
        let me = ms20_lab::eg1_mg_hi::crossings(&times, &cols[1], 0.0);
        let (r, m) = (re[re.len() - 2].0, me[me.len() - 2].0);
        for k in (1..=12).rev() {
            let dt = k as f64 / RATE;
            let i = times.partition_point(|t| *t < m - dt);
            let tm = times[i];
            let tr = r - (m - tm);
            println!(
                "{:+.1} us: model q {:.6} tri {:.7} | ref q {:.6} tri {:.7}",
                (tm - m) * 1e6,
                cols[1][i],
                cols[0][i],
                ms20_lab::eg1_mg_hi::at(rt, rq, tr),
                ms20_lab::eg1_mg_hi::at(rt, rtri, tr)
            );
        }
    }
    // The model shifted so that its run spans the reference's: compare the last whole period.
    let c = ms20_lab::eg1_mg_hi::compare_mg(&plot, &times, &cols, 1.0 / RATE)?;
    println!(
        "period model {:.9} ref {:.9} diff {:.4} %; halves {:+.4} {:+.4} %",
        c.period[0],
        c.period[1],
        100.0 * (c.period[0] / c.period[1] - 1.0),
        100.0 * c.halves[0],
        100.0 * c.halves[1]
    );
    println!(
        "top model {:.6} ref {:.6} ({:+.3} mV); bottom model {:.6} ref {:.6} ({:+.3} mV)",
        c.top[0],
        c.top[1],
        1e3 * (c.top[0] - c.top[1]),
        c.bottom[0],
        c.bottom[1],
        1e3 * (c.bottom[0] - c.bottom[1])
    );
    println!(
        "aligned mV tri {:.4} square {:.4} pulse {:.4} at {:?} s; points {}",
        1e3 * c.aligned[0],
        1e3 * c.aligned[1],
        1e3 * c.aligned[2],
        c.aligned_at,
        c.points
    );
    let e: Vec<f64> = ms20_lab::eg1_mg_hi::crossings(&times, &cols[1], 0.0)
        .iter()
        .map(|c| c.0)
        .collect();
    println!("model square edges {:?}", &e[e.len().saturating_sub(3)..]);
    Ok(())
}
