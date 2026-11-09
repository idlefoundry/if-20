//! Development probe: the complete EG2 (`hi::eg2_events`) against a stored fine bench run
//! (`eg2_fine_bench`). Usage: eg2_events_probe <work> <hold> <attack> <decay> <sustain>
//! <release> <stop> <on:off>... [MS20_EG2_DETAIL=switch|nocharge|nolag|nolatchlag]

use ms20::hi::eg2_events::{Detail, Envelope, Q22Edge};
use ms20_circuit::{Panel, Trims, circuit::Build};

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let num = |s: &str| s.parse::<f64>().map_err(|e| format!("{s}: {e}"));
    let mut panel = Panel::default();
    panel.eg2.hold = num(&a[1])?;
    panel.eg2.attack = num(&a[2])?;
    panel.eg2.decay = num(&a[3])?;
    panel.eg2.sustain = num(&a[4])?;
    panel.eg2.release = num(&a[5])?;
    let stop = num(&a[6])?;
    let notes = a[7..]
        .iter()
        .map(|n| {
            let (on, off) = n.split_once(':').ok_or("note on:off")?;
            Ok((num(on)?, num(off)?))
        })
        .collect::<Result<Vec<_>, String>>()?;
    let work = std::path::PathBuf::from(&a[0]);
    let bytes = std::fs::read(work.join("fine/plot0.raw")).map_err(|e| e.to_string())?;
    let plot = plugin_kit_spice::parse_raw(&bytes)
        .map_err(|e| e.to_string())?
        .remove(0);
    let mut detail = Detail::default();
    let env = |k: &str| std::env::var(k).ok().and_then(|v| v.parse::<f64>().ok());
    for (i, k) in ["EG2_TX", "EG2_TB", "EG2_TC", "EG2_TG"].iter().enumerate() {
        if let Some(v) = env(k) {
            detail.tolerance[i] = v;
        }
    }
    if let Some(v) = env("EG2_GS") {
        detail.gate_step = v;
    }
    if let Some(v) = env("EG2_ET") {
        detail.edge_tolerance = v;
    }
    if let Some(v) = env("EG2_RS") {
        detail.restart = v;
    }
    detail.trace = std::env::var_os("EG2_WINDOWS").is_some();
    match std::env::var("MS20_EG2_DETAIL").as_deref() {
        Ok("switch") => detail.comparator_window = false,
        Ok("nocharge") => detail.q21_charge = false,
        Ok("nolag") => detail.input_lag = false,
        Ok("nolatchlag") => detail.latch_lag = false,
        Ok("staticq22") => detail.q22 = Q22Edge::Static,
        Ok("integratedq22") => detail.q22 = Q22Edge::Integrated,
        _ => {}
    }
    let started = std::time::Instant::now();
    let mut m = Envelope::with_detail(&panel, &Trims::FACTORY, Build::DRAWING, 48_000.0, detail)?;
    eprintln!(
        "prepared in {:.3} s: {}",
        started.elapsed().as_secs_f64(),
        m.description()
    );
    m.record_events();
    let mut knots = vec![(0.0, 5.0)];
    for &(on, off) in &notes {
        knots.extend([(on, 5.0), (on + 10e-6, 0.0), (off, 0.0), (off + 10e-6, 5.0)]);
    }
    let level = |t: f64| {
        let k = knots
            .partition_point(|x| x.0 <= t)
            .clamp(1, knots.len() - 1);
        let ((t0, v0), (t1, v1)) = (knots[k - 1], knots[k]);
        if t >= t1 {
            v1
        } else {
            v0 + (v1 - v0) * (t - t0) / (t1 - t0)
        }
    };
    let rate = 48_000.0;
    let (mut times, mut vca, mut reverse) = (
        vec![0.0],
        vec![0.0],
        vec![m.advance(5.0, 5.0, 1e-9)?.reverse],
    );
    let mut attack = vec![m.gates().attack];
    let started = std::time::Instant::now();
    for k in 1..=(stop * rate) as usize {
        let end = k as f64 / rate;
        let mut y = None;
        while m.time < end - 1e-15 {
            let at = m.time;
            let next = knots
                .iter()
                .map(|k| k.0)
                .find(|&t| t > at + 1e-15)
                .unwrap_or(end);
            let to = end.min(next);
            y = Some(
                m.advance(level(at), level(to), to - at)
                    .map_err(|e| format!("at {at}: {e}"))?,
            );
        }
        let y = y.ok_or("no output")?;
        let every: usize = std::env::var("EG2_MEMORY")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);
        if every > 0 && k % every == 0 {
            let (h, ac) = m.memory_now()?;
            eprintln!("memory {end:.9} hold {h:.6} ac {ac:.6}");
        }
        times.push(end);
        vca.push(y.vca);
        reverse.push(y.reverse);
        attack.push(m.gates().attack);
    }
    let wall = started.elapsed().as_secs_f64();
    let events: Vec<(f64, &'static str)> = m
        .gate_events
        .as_ref()
        .ok_or("event log")?
        .iter()
        .map(|(t, e)| {
            (
                *t,
                match e {
                    ms20::hi::eg2_events::Event::TriggerOn => "TriggerOn",
                    ms20::hi::eg2_events::Event::TriggerOff => "TriggerOff",
                    ms20::hi::eg2_events::Event::HoldOn => "HoldOn",
                    ms20::hi::eg2_events::Event::HoldOff => "HoldOff",
                    ms20::hi::eg2_events::Event::AttackOn => "AttackOn",
                    ms20::hi::eg2_events::Event::AttackOff => "AttackOff",
                },
            )
        })
        .collect();
    eprintln!(
        "ran {stop} s in {wall:.3} s ({:.4} us a sample); counters {:?}; contour {:?}",
        wall / (stop * rate) * 1e6,
        m.counters,
        m.contour_counters()
    );
    let r = ms20_lab::eg2_hi::reference_events(&plot)?;
    for i in 0..events.len().max(r.len()) {
        eprintln!(
            "event {i}: model {:?} reference {:?}",
            events.get(i),
            r.get(i)
        );
    }
    let c = ms20_lab::eg2_hi::compare(&plot, &events, &times, &vca, &reverse, stop, 1.0 / rate)?;
    if let Ok(path) = std::env::var("MS20_EG2_CSV") {
        let mut s = String::new();
        for k in 0..times.len() {
            s.push_str(&format!(
                "{:.12e} {:.12e} {:.12e} {:.12e}\n",
                times[k], vca[k], reverse[k], attack[k]
            ));
        }
        std::fs::write(path, s).map_err(|e| e.to_string())?;
    }
    for (i, s) in c.segments.iter().enumerate() {
        println!(
            "segment {i}: {:.6}..{:.6} shift {:+.3} us, vca {:.4} mV at {:.6}, reverse {:.4} mV at {:.6}, {} points",
            s.from,
            s.to,
            s.shift * 1e6,
            s.vca * 1e3,
            s.vca_at,
            s.reverse * 1e3,
            s.reverse_at,
            s.points
        );
    }
    let worst = c.offsets.iter().fold(0.0f64, |a, b| a.max(b.abs()));
    println!(
        "events {}; largest offset {:.3} us; aligned vca {:.4} mV reverse {:.4} mV (native grid {:.4}, {:.4}); absolute vca {:.4} mV reverse {:.4} mV; {} points",
        c.offsets.len(),
        worst * 1e6,
        c.aligned[0] * 1e3,
        c.aligned[1] * 1e3,
        c.aligned_native[0] * 1e3,
        c.aligned_native[1] * 1e3,
        c.absolute[0] * 1e3,
        c.absolute[1] * 1e3,
        c.points
    );
    Ok(())
}
