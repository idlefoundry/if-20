//! Studies the MG's preparation at one panel: each state's steady ramp from the DC solve and
//! one transition from the device-level transient. `mg_prep_probe <rate> <shape>`.

use ms20::hi::vco_prep::{Net, Tolerance, Transient};
use ms20_circuit::{
    Panel, devices as md,
    part::{Kind, Section},
};

fn main() -> Result<(), String> {
    let a: Vec<f64> = std::env::args()
        .skip(1)
        .map(|s| s.parse().unwrap())
        .collect();
    let cal = ms20::calibration::from_env()?;
    let mut p = Panel::default();
    (p.mg_rate, p.mg_shape) = (a[0], a[1]);
    let parts = cal.parts(&[Section::ModulationGenerator], &p)?;
    let reduced: Vec<_> = parts
        .iter()
        .filter(|q| q.refdes != "IC14" && q.refdes != "C22")
        .cloned()
        .collect();
    let c22 = parts
        .iter()
        .find_map(|q| match q.kind {
            Kind::C(v) if q.refdes == "C22" => Some(v),
            _ => None,
        })
        .unwrap();
    let (r26, shape) = parts
        .iter()
        .find_map(|q| match q.kind {
            Kind::Pot { r, pos, .. } if q.refdes == "VR26" => Some((r, pos)),
            _ => None,
        })
        .unwrap();
    let lower = (r26 * shape).clamp(
        ms20_circuit::part::POT_MIN,
        r26 - ms20_circuit::part::POT_MIN,
    );
    let (r_top, r_bot) = (r26 - lower, lower);
    let tl = md::OATL081;
    let t0 = std::time::Instant::now();
    let mut net = Net::of_parts(Section::ModulationGenerator, &reduced)?;
    let idx = |net: &Net, n: &str| net.index(n).unwrap();
    let (ktri, ksum, ksp, kq, kst, ksb, kp, kv) = (
        idx(&net, "mg_triangle_drive"),
        idx(&net, "mg_integration_sum"),
        idx(&net, "mg_schmitt_plus"),
        idx(&net, "mg_square_drive"),
        idx(&net, "mg_shape_top"),
        idx(&net, "mg_shape_bottom"),
        idx(&net, "mg_pulse"),
        idx(&net, "mg_inverted_square"),
    );
    let slope_of = |x: &[f64]| {
        let i_in = (x[kst] - x[ksum]) / r_top + (x[ksb] - x[ksum]) / r_bot - tl.ib;
        -i_in / (c22 * (1.0 + 1.0 / tl.a0))
    };
    let mut fixes = |net: &mut Net, tri: f64| {
        net.fix("mg_triangle_drive", tri).unwrap();
        net.fix("mg_integration_sum", -tri / tl.a0).unwrap();
    };
    for start in [3.2, -3.2] {
        fixes(&mut net, start);
        let mut x = net.dc(&[])?;
        println!(
            "state from tri {start}: q {:.6} v {:.6} pulse {:.6} slope {:.6}",
            x[kq],
            x[kv],
            x[kp],
            slope_of(&x)
        );
        let dir = if x[kq] > 0.0 { -1.0 } else { 1.0 };
        let mut tri = start;
        let mut rows = Vec::new();
        // March along the branch towards its threshold.
        loop {
            let next = tri + dir * 0.05;
            fixes(&mut net, next);
            match net.dc_continue(&x) {
                Ok(y) if (y[kq] > 0.0) == (x[kq] > 0.0) => {
                    x = y;
                    tri = next;
                    rows.push((tri, x[ksp], slope_of(&x), x[kq]));
                }
                _ => break,
            }
            if rows.len() > 400 {
                break;
            }
        }
        let n = rows.len();
        for r in rows.iter().skip(n.saturating_sub(4)) {
            println!(
                "  tri {:.4} sp {:.6} slope {:.6} q {:.6}",
                r.0, r.1, r.2, r.3
            );
        }
        let mid = rows
            .iter()
            .min_by(|a, b| a.0.abs().total_cmp(&b.0.abs()))
            .unwrap();
        println!("  mid tri {:.4} slope {:.8}", mid.0, mid.2);
    }
    println!("steady prep {:?}", t0.elapsed());
    // A transition: from 0.2 V before the High state's threshold (tri falling), full network.
    let full = Net::of_parts(Section::ModulationGenerator, &parts)?;
    fixes(&mut net, 3.2);
    let mut x = net.dc(&[])?;
    let mut tri: f64 = 3.2;
    let target = -2.55;
    while tri > target + 1e-9 {
        tri = (tri - 0.05).max(target);
        fixes(&mut net, tri);
        x = net.dc_continue(&x)?;
    }
    let slope = slope_of(&x);
    let mut x0 = vec![0.0; full.nodes()];
    for k in 0..full.nodes() {
        let name = full.name(k).to_string();
        if let Some(j) = net.index(&name) {
            x0[k] = x[j];
        }
    }
    let i_in = -slope * c22 * (1.0 + 1.0 / tl.a0);
    let i_out = -i_in + (x[ktri] - x[ksp]) / 20000.0;
    let kx = full.index("IC14:x").unwrap();
    x0[kx] = x[ktri] + tl.rout * i_out;
    let t1 = std::time::Instant::now();
    let mut tr = Transient::start(
        &full,
        x0,
        Tolerance {
            abs: 1e-7,
            rel: 1e-6,
            max_share: 1.0,
        },
        2e-6,
    )?;
    let names = [
        "mg_triangle_drive",
        "mg_square_drive",
        "mg_inverted_square",
        "mg_pulse",
        "mg_gate17",
        "mg_gate18",
        "mg_rate_feed",
    ];
    let ks: Vec<usize> = names.iter().map(|n| full.index(n).unwrap()).collect();
    let mut rec: Vec<(f64, Vec<f64>)> = Vec::new();
    let stop = (0.2 / slope.abs()) + 600e-6;
    tr.step_until(stop, |t| {
        rec.push((t.time(), ks.iter().map(|&k| t.at(k)).collect()))
    })?;
    println!(
        "transient {} steps in {:?}, stats {:?}",
        rec.len(),
        t1.elapsed(),
        tr.stats
    );
    // Crossing of q through 0.
    let kq_rec = 1;
    let tc = rec
        .windows(2)
        .find(|w| w[0].1[kq_rec] > 0.0 && w[1].1[kq_rec] <= 0.0)
        .map(|w| w[1].0)
        .unwrap();
    for dt in [
        -100e-6, -40e-6, -20e-6, -10e-6, 0.0, 10e-6, 20e-6, 30e-6, 50e-6, 80e-6, 120e-6, 200e-6,
        300e-6, 450e-6, 590e-6,
    ] {
        let t = tc + dt;
        let k = rec.partition_point(|r| r.0 < t).min(rec.len() - 1);
        print!("{:+6.0}us", dt * 1e6);
        for v in &rec[k].1 {
            print!(" {:10.6}", v);
        }
        println!();
    }
    Ok(())
}
