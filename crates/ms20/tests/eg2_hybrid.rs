use ms20::hi::eg2_hybrid::Memory;
use ms20::hi::eg2_hybrid::{Envelope, Event};
use ms20_circuit::{Panel, Trims, circuit::Build};

#[test]
fn hybrid_memory_edges_smoke() {
    let mut p = Panel::default();
    p.eg2.decay = 0.175;
    p.eg2.sustain = 0.5;
    p.eg2.release = 0.215;
    let started = std::time::Instant::now();
    let mut m = Memory::new(&p, &Trims::FACTORY, Build::DRAWING).expect("prepared memory");
    eprintln!(
        "{}; prepare {} s",
        m.description(),
        started.elapsed().as_secs_f64()
    );
    let threshold = m.trigger_threshold();
    let knots = [
        (0.05 + (5.0 - threshold) / 5.0 * 10e-6, true),
        (0.15 + threshold / 5.0 * 10e-6, false),
        (0.17 + (5.0 - threshold) / 5.0 * 10e-6, true),
        (0.27 + threshold / 5.0 * 10e-6, false),
    ];
    for (at, off) in knots {
        for e in m.advance(at - m.time).expect("advance memory") {
            eprintln!("{e:?}");
        }
        eprintln!(
            "trigger {at:.12}, state {:?}, event {:?}",
            m.state(),
            m.set_trigger(off).expect("trigger")
        );
    }
    for e in m.advance(0.4 - m.time).expect("tail") {
        eprintln!("{e:?}");
    }
    eprintln!("counters {:?}", m.counters);
    assert_eq!(m.counters.capped, 0);
}

fn interpolate(t: &[f64], v: &[f64], at: f64) -> f64 {
    if at <= t[0] {
        return v[0];
    }
    if at >= t[t.len() - 1] {
        return v[v.len() - 1];
    }
    let k = t.partition_point(|x| *x < at).clamp(1, t.len() - 1);
    v[k - 1] + (v[k] - v[k - 1]) * (at - t[k - 1]) / (t[k] - t[k - 1])
}

#[test]
fn rejected_hybrid_candidate_bounds_its_fine_edge_shortfall() {
    let Some(ng) = plugin_kit_spice::for_test("hybrid EG2 fine edges") else {
        return;
    };
    let mut panel = Panel::default();
    panel.eg2.decay = 0.175;
    panel.eg2.sustain = 0.5;
    panel.eg2.release = 0.215;
    let notes = [(0.05, 0.15), (0.17, 0.27)];
    let stop = 0.4;
    let work = std::env::var_os("MS20_EG2_HYBRID")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join(format!("eg2-hybrid-{}", std::process::id())));
    let (reference, _) =
        ms20_lab::eg2_hi::run(&ng, &panel, &notes, stop, &work).expect("fine ngspice");
    let rt = reference.get("time").expect("time");
    let mut ref_events = Vec::new();
    for (name, up, down) in [
        ("eg2_trigger_collector", Event::TriggerOn, Event::TriggerOff),
        ("eg2_hold_logic", Event::HoldOn, Event::HoldOff),
        ("eg2_attack_gate", Event::AttackOff, Event::AttackOn),
    ] {
        let v = reference.get(name).expect("gate");
        for k in 1..rt.len() {
            if (v[k - 1] < 7.5 && v[k] >= 7.5) || (v[k - 1] > 7.5 && v[k] <= 7.5) {
                let t = rt[k - 1] + (7.5 - v[k - 1]) / (v[k] - v[k - 1]) * (rt[k] - rt[k - 1]);
                ref_events.push((t, if v[k] > v[k - 1] { up } else { down }));
            }
        }
    }
    ref_events.sort_by(|a, b| a.0.total_cmp(&b.0));
    let prepared = std::time::Instant::now();
    let mut model =
        Envelope::new(&panel, &Trims::FACTORY, Build::DRAWING, 48_000.0).expect("hybrid envelope");
    eprintln!(
        "prepared envelope in {} s",
        prepared.elapsed().as_secs_f64()
    );
    model.record_events();
    let mut knots = vec![(0.0, 5.0)];
    for &(on, off) in &notes {
        knots.extend([(on, 5.0), (on + 10e-6, 0.0), (off, 0.0), (off + 10e-6, 5.0)]);
    }
    let ts: Vec<_> = knots.iter().map(|k| k.0).collect();
    let vs: Vec<_> = knots.iter().map(|k| k.1).collect();
    let mut times = vec![0.0];
    let mut vca = vec![0.0];
    let mut reverse = vec![2.446468];
    for k in 1..=(stop * 48_000.0) as usize {
        let end = k as f64 / 48_000.0;
        let mut y = None;
        while model.time < end {
            let at = model.time;
            let next = ts.partition_point(|t| *t <= at);
            let to = end.min(ts.get(next).copied().unwrap_or(end));
            y = Some(
                model
                    .advance(
                        interpolate(&ts, &vs, at),
                        interpolate(&ts, &vs, to),
                        to - at,
                    )
                    .unwrap_or_else(|e| panic!("at {at}: {e}")),
            );
        }
        let y = y.expect("output");
        times.push(end);
        vca.push(y.vca);
        reverse.push(y.reverse);
    }
    let events = model.gate_events.as_ref().expect("event log");
    for (i, (t, e)) in events.iter().enumerate() {
        eprintln!(
            "model event {i}: {t:.12} {e:?}; reference {:?}",
            ref_events.get(i)
        );
    }
    let mut out = std::fs::File::create(work.join("hybrid.csv")).expect("csv");
    use std::io::Write;
    for k in 0..times.len() {
        writeln!(out, "{:.12e} {:.12e} {:.12e}", times[k], vca[k], reverse[k]).expect("csv");
    }
    let mut absolute = [0.0f64; 2];
    for (i, name) in ["eg2_vca", "eg2_reverse"].iter().enumerate() {
        let reference = reference.get(name).expect("probe");
        let values = if i == 0 { &vca } else { &reverse };
        for (&t, &v) in times.iter().zip(values) {
            absolute[i] = absolute[i].max((v - interpolate(rt, reference, t)).abs());
        }
    }
    eprintln!(
        "absolute max {:?}; counters {:?}",
        absolute,
        model.counters()
    );
    assert_eq!(events.len(), ref_events.len(), "event count");
    let mut max_dt = 0.0f64;
    for ((t, e), (tr, er)) in events.iter().zip(&ref_events) {
        assert_eq!(e, er, "event sequence");
        let offset = (t - tr).abs();
        assert!(offset <= 1.0 / 48_000.0, "individual {e:?} offset {offset}");
        max_dt = max_dt.max(offset);
    }
    eprintln!("max event offset {} us", max_dt * 1e6);
    let mut aligned = [0.0f64; 2];
    let mut count = 0;
    let mut pairs = vec![(0.0, 0.0)];
    pairs.extend(events.iter().zip(&ref_events).map(|(a, b)| (a.0, b.0)));
    pairs.push((stop, stop));
    for pair in pairs.windows(2) {
        let ((tm, tr), (tm1, tr1)) = (pair[0], pair[1]);
        let lo = tr + 1.0 / 48_000.0;
        let hi = tr1.min(tm1 - (tm - tr)) - 1.0 / 48_000.0;
        for (k, &at) in rt
            .iter()
            .enumerate()
            .take(rt.partition_point(|t| *t < hi))
            .skip(rt.partition_point(|t| *t < lo))
        {
            for (i, name) in ["eg2_vca", "eg2_reverse"].iter().enumerate() {
                let vals = if i == 0 { &vca } else { &reverse };
                let v = interpolate(&times, vals, at + tm - tr);
                let r = reference.get(name).expect("ref")[k];
                aligned[i] = aligned[i].max((v - r).abs());
            }
            count += 1;
        }
    }
    eprintln!(
        "aligned max {:?}, {} compared points, evidence {}",
        aligned,
        count,
        work.display()
    );
    assert!(max_dt <= 1.0 / 48_000.0, "individual event gate");
    // This is a recorded rejection, not a relaxed shipping tolerance. The
    // unchanged 1 mV acceptance predicate must remain false for this candidate.
    let accepted = aligned.iter().all(|e| *e <= 0.001);
    assert!(
        !accepted,
        "candidate changed: run the full acceptance matrix"
    );
    assert!(
        aligned[0] > 0.0039 && aligned[0] < 0.0041,
        "recorded VCA shortfall"
    );
    assert!(
        aligned[1] > 0.0037 && aligned[1] < 0.0039,
        "recorded reverse shortfall"
    );
    assert!(
        absolute[0] < 0.0041 && absolute[1] < 0.0433,
        "ungated absolute-axis evidence ceiling"
    );
    assert!(max_dt < 8.3e-6, "recorded individual offset ceiling");
    let (memory, comparator, contour) = model.counters();
    assert_eq!(memory.capped + comparator.capped + contour.capped, 0);
    let (memory, comparator) = model.preparation_counters();
    assert_eq!(memory.capped + comparator.capped, 0);
    assert!(count > 49_000, "complete between-event comparison");
}
