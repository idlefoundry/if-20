//! The fits of the calibration `REFERENCE_2026_11_23` (docs/work/reference-2026-11-23-build-report.md):
//! each block in ngspice 47 (through plugin-kit-spice's slots and lock) against the hardware
//! reference's measurements of 2026-11-23. Runs are cached under CACHE (deleted after the fits).
//!
//!     cargo run -p ms20-lab --example reference_2026_11_23_fit -- CACHE COMMAND [ARGS]
//!
//! `probe-*` commands print one measurement; `fit-*` commands print a JSON record of a fit.
use ms20_circuit::{
    Trims,
    circuit::{self, Build},
};
use ms20_lab::reference_2026_11_23::{EgTime, Filter};
mod r {
    //! The lab's benches, with every run's deck patched by `FIT_SET` ("R181=39000,C2=18.7e-9"):
    //! the value of each named part's netlist line replaced, as D86's fit edited its decks.
    pub use ms20_lab::reference_2026_11_23::*;
    use plugin_kit_spice::{Ngspice, Plot};
    use std::path::Path;
    pub fn run(ng: &Ngspice, deck: &str, analysis: &str, root: &Path) -> Result<Plot, String> {
        let mut deck = deck.to_string();
        if let Ok(set) = std::env::var("FIT_SET") {
            for pair in set.split(',').filter(|s| !s.is_empty()) {
                let (name, value) = pair.split_once('=').ok_or("FIT_SET wants NAME=VALUE")?;
                let tag = format!(" $ {name}");
                let lines: Vec<&str> = deck.lines().filter(|l| l.ends_with(&tag)).collect();
                if lines.len() != 1 {
                    return Err(format!("{} lines for {name}", lines.len()));
                }
                let old = lines[0].to_string();
                let mut words: Vec<&str> = old.split(' ').collect();
                let n = words.len();
                if n < 6 {
                    return Err(format!("not a two-terminal part: {old}"));
                }
                words[n - 3] = value;
                deck = deck.replace(&old, &words.join(" "));
            }
        }
        ms20_lab::reference_2026_11_23::run(ng, &deck, analysis, root)
    }
}
use plugin_kit_spice::Ngspice;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

fn main() {
    if let Err(e) = execute() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

fn num(s: &str) -> Result<f64, String> {
    s.parse::<f64>().map_err(|_| format!("not a number: {s}"))
}

/// A named build, with the trims it pairs with.
fn build(name: &str) -> Result<(Build, Trims), String> {
    Ok(match name {
        "drawing" => (Build::DRAWING, Trims::FACTORY),
        "d87" => (Build::REFERENCE_2026_11_06, Trims::REFERENCE_2026_11_06),
        "d97" => (
            Build::REFERENCE_2026_11_06_REV2,
            Trims::REFERENCE_2026_11_06,
        ),
        "d87-klm307-vca" => (
            Build {
                vca: circuit::Vca::Klm307,
                ..Build::REFERENCE_2026_11_06
            },
            Trims::REFERENCE_2026_11_06,
        ),
        "ref" => (Build::REFERENCE_2026_11_23, Trims::REFERENCE_2026_11_23),
        "ref-early-vca" => (
            Build {
                vca: circuit::Vca::Early,
                ..Build::REFERENCE_2026_11_23
            },
            Trims::REFERENCE_2026_11_23,
        ),
        "ref-rev2" => (
            Build::REFERENCE_2026_11_23_REV2,
            Trims::REFERENCE_2026_11_23,
        ),
        _ => return Err(format!("unknown build {name}")),
    })
}

fn print(v: &Value) -> Result<(), String> {
    println!(
        "{}",
        serde_json::to_string_pretty(v).map_err(|e| e.to_string())?
    );
    Ok(())
}

/// Linear interpolation of x at y over monotone samples (x, y), in log y when `log`.
fn invert(samples: &[(f64, f64)], target: f64, log: bool) -> Option<f64> {
    let g = |v: f64| if log { v.ln() } else { v };
    let tt = g(target);
    for w in samples.windows(2) {
        let (a, b) = (g(w[0].1), g(w[1].1));
        if (a <= tt && tt <= b) || (b <= tt && tt <= a) {
            if a == b {
                return Some(w[0].0);
            }
            return Some(w[0].0 + (w[1].0 - w[0].0) * (tt - a) / (b - a));
        }
    }
    None
}

/// From an interpolated first fraction, secant steps on the circuit's own measure (monotone in the
/// fraction; in log when `log`) until within `tol` of `target` in that space, or four runs; returns
/// the best (fraction, measure).
fn refine(
    first: f64,
    target: f64,
    log: bool,
    grid: &[(f64, f64)],
    tol: f64,
    eval: impl Fn(f64) -> Result<f64, String>,
) -> Result<(f64, f64), String> {
    let g = |v: f64| if log { v.max(1e-300).ln() } else { v };
    let tt = g(target);
    let mut pts: Vec<(f64, f64)> = vec![(first, eval(first)?)];
    // the grid's local slope for the first step
    let near = grid
        .windows(2)
        .find(|w| w[0].0 <= first && first <= w[1].0)
        .unwrap_or(&grid[grid.len() - 2..]);
    let mut slope = (g(near[1].1) - g(near[0].1)) / (near[1].0 - near[0].0);
    for _ in 0..3 {
        let (x, y) = pts[pts.len() - 1];
        if (g(y) - tt).abs() <= tol || slope == 0.0 || !slope.is_finite() {
            break;
        }
        let nx = (x + (tt - g(y)) / slope).clamp(0.0, 1.0);
        if nx == x {
            break;
        }
        let ny = eval(nx)?;
        if nx != x && g(ny) != g(y) {
            slope = (g(ny) - g(y)) / (nx - x);
        }
        pts.push((nx, ny));
    }
    Ok(pts
        .into_iter()
        .min_by(|a, b| (g(a.1) - tt).abs().total_cmp(&(g(b.1) - tt).abs()))
        .expect("one point"))
}

fn cents(a: f64, b: f64) -> f64 {
    1200.0 * (a / b).log2()
}

fn execute() -> Result<(), String> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.len() < 2 {
        return Err("usage: reference_2026_11_23_fit CACHE COMMAND [ARGS]".into());
    }
    let root = PathBuf::from(&a[0]);
    let ng = Ngspice::find().map_err(|e| e.to_string())?;
    if ng.version != plugin_kit_spice::REFERENCE {
        return Err(format!("need ngspice 47, found {}", ng.version));
    }
    let rest: Vec<&str> = a[2..].iter().map(String::as_str).collect();
    match (a[1].as_str(), rest.as_slice()) {
        ("probe-pink", [b]) => {
            let (b, _) = build(b)?;
            let plot = r::run(&ng, &r::pink_deck(b)?, r::PINK_ANALYSIS, &root)?;
            let (fc, g, rms) = r::pink_pole(&plot)?;
            print(&json!({"fc_hz": fc, "gain_db": g, "rms_db": rms}))
        }
        ("probe-vca", [b, v]) => {
            let (b, _) = build(b)?;
            let plot = r::run(&ng, &r::vca_deck(b, num(v)?)?, r::VCA_ANALYSIS, &root)?;
            print(&json!({"gain": r::vca_gain(&plot)?}))
        }
        ("fit-vca", [b]) => fit_vca(&ng, &root, b),
        ("probe-level-voice", [b, mark]) => probe_level_voice(&ng, &root, b, num(mark)?),
        ("probe-vca-large", [b, v]) => {
            let (b, _) = build(b)?;
            let mut rows = Vec::new();
            for amp in [0.01, 0.1, 0.3, 1.0, 2.0, 4.0] {
                let plot = r::run(
                    &ng,
                    &r::vca_large_deck(b, num(v)?, amp)?,
                    r::VCA_LARGE_ANALYSIS,
                    &root,
                )?;
                rows.push(json!({"amp_v": amp, "gain": r::vca_large_gain(&plot, amp)?}));
            }
            print(&json!(rows))
        }
        ("probe-level", [b, which, f]) => {
            let (b, _) = build(b)?;
            let plot = r::run(
                &ng,
                &r::level_deck(b, *which == "two", num(f)?)?,
                r::LEVEL_ANALYSIS,
                &root,
            )?;
            print(&json!({"gain": r::level_gain(&plot)?}))
        }
        ("fit-level", [b]) => fit_level(&ng, &root, b),
        ("probe-selfosc", [b, which, cutoff, guess]) => {
            let (b, trims) = build(b)?;
            let filter = if *which == "hp" {
                Filter::HighPass
            } else {
                Filter::LowPass
            };
            let hz = selfosc(&ng, &root, b, &trims, filter, num(cutoff)?, num(guess)?)?;
            print(&json!({"hz": hz}))
        }
        ("fit-cutoff", [b, which]) => fit_cutoff(&ng, &root, b, which),
        ("probe-peak", [b, which, cutoff, p]) => {
            let (b, trims) = build(b)?;
            let filter = if *which == "hp" {
                Filter::HighPass
            } else {
                Filter::LowPass
            };
            let (f, db) = peak(&ng, &root, b, &trims, filter, num(cutoff)?, num(p)?)?;
            print(&json!({"peak_hz": f, "peak_db": db}))
        }
        ("fit-peak", [b, which, cutoff]) => fit_peak(&ng, &root, b, which, num(cutoff)?),
        ("probe-mg", [b, f, guess]) => {
            let (b, _) = build(b)?;
            print(&json!({"hz": mg(&ng, &root, b, num(f)?, num(guess)?)?}))
        }
        ("fit-mg", [b]) => fit_mg(&ng, &root, b),
        ("probe-porta", [b, f, guess]) => {
            let (b, _) = build(b)?;
            print(&json!({"tau_s": porta(&ng, &root, b, num(f)?, num(guess)?)?}))
        }
        ("fit-porta", [b]) => fit_porta(&ng, &root, b),
        ("probe-pulse", [b, which, f, cv, guess]) => {
            let (b, _) = build(b)?;
            let (hz, duty) = pulse(
                &ng,
                &root,
                b,
                *which == "two",
                num(f)?,
                num(cv)?,
                num(guess)?,
            )?;
            print(&json!({"hz": hz, "narrow": duty}))
        }
        ("fit-pw", [b]) => fit_pw(&ng, &root, b),
        ("verify", [b, law]) => verify(&ng, &root, b, law),
        ("probe-pulse-measured", [b, which, f, cv, guess]) => {
            let (b, _) = build(b)?;
            let two = *which == "two";
            let (an, start) = r::pulse_analysis(num(guess)?, 12.0);
            let plot = r::run(&ng, &r::pulse_deck(b, two, num(f)?, num(cv)?)?, &an, &root)?;
            let (hz, direct, measured) = r::pulse_duty_as_measured(&plot, two, start)?;
            print(&json!({"hz": hz, "narrow": direct, "narrow_as_measured": measured}))
        }
        ("probe-eg", [b, time, f]) => {
            let (b, _) = build(b)?;
            let time = EgTime::ALL
                .into_iter()
                .find(|t| t.id() == *time)
                .ok_or("unknown EG time")?;
            print(&json!({"seconds": eg(&ng, &root, b, time, num(f)?)?}))
        }
        ("fit-eg", [b, only @ ..]) => fit_eg(&ng, &root, b, only),
        ("dump-eg", [b, time, f]) => {
            let (b, _) = build(b)?;
            let time = EgTime::ALL
                .into_iter()
                .find(|t| t.id() == *time)
                .ok_or("unknown EG time")?;
            let (deck, an, on, off) = r::eg_deck(b, time, num(f)?)?;
            let plot = r::run(&ng, &deck, &an, &root)?;
            let t = plot.get("time").ok_or("time")?;
            println!("on {on} off {off} names {:?}", plot.names);
            let step = (t.len() / 60).max(1);
            for i in (0..t.len()).step_by(step) {
                let row: Vec<String> = plot.real.iter().map(|v| format!("{:.5}", v[i])).collect();
                println!("{}", row.join(" "));
            }
            Ok(())
        }
        ("probe-eg2-levels", [b, attack, decay, hold]) => {
            let (b, _) = build(b)?;
            let (d, an, on) = r::eg2_levels_deck(b, num(attack)?, num(decay)?, num(hold)?)?;
            let plot = r::run(&ng, &d, &an, &root)?;
            let y = plot.get("eg2_vca").ok_or("missing eg2_vca")?;
            let (first, dip) = r::first_peak(&plot, on)?;
            print(&json!({
                "attack_end_v": r::attack_end(&plot, on)?,
                "peak_v": y.iter().copied().fold(f64::NEG_INFINITY, f64::max),
                "first_peak_v": first,
                "dip_v": dip,
                "held_v": y[y.len() - 1],
            }))
        }
        ("probe-lp-vca-load", [b, load]) => probe_lp_vca_load(&ng, &root, b, load),
        ("probe-hp-peak-readings", [b, peak_mark]) => {
            use ms20_lab::patches::{AudioLaw, Control};
            let (bb, trims) = build(b)?;
            let dial = |c: Control, m: f64| c.electrical_with(m, AudioLaw::GenericTwoDecades, bb);
            let panel = r::filter_panel(
                Filter::HighPass,
                dial(Control::HpCutoff, 6.0)?,
                dial(Control::HpPeak, num(peak_mark)?)?,
            );
            let open_panel = r::filter_panel(Filter::LowPass, 1.0, 0.0);
            let mut out = serde_json::Map::new();
            for (name, load) in [("unloaded", None), ("loaded", Some(bb.vca))] {
                let ac = |p: &ms20_circuit::Panel| -> Result<plugin_kit_spice::Plot, String> {
                    r::run(
                        &ng,
                        &(r::filter_bench_with(p, &trims, bb, "DC 0 AC 1", load)?
                            + ".save v(lp_out) v(hp_out)\n"),
                        r::FILTER_AC_ANALYSIS,
                        &root,
                    )
                };
                let (plot, open) = (ac(&panel)?, ac(&open_panel)?);
                let rel = |num: &str, den: &str| -> Result<Vec<(f64, f64)>, String> {
                    let f: Vec<f64> = plot
                        .complex_vec("frequency")
                        .ok_or("f")?
                        .iter()
                        .map(|c| c.0)
                        .collect();
                    let m = |p: &plugin_kit_spice::Plot, n: &str| -> Result<Vec<f64>, String> {
                        Ok(p.complex_vec(n)
                            .ok_or(format!("missing {n}"))?
                            .iter()
                            .map(|(a, b)| a.hypot(*b))
                            .collect())
                    };
                    let (h, o) = (m(&plot, num)?, m(&open, den)?);
                    Ok(f.into_iter()
                        .zip(h.iter().zip(&o))
                        .map(|(f, (h, o))| (f, 20.0 * (h / o).log10()))
                        .collect())
                };
                let mut row = serde_json::Map::new();
                for (label, n, d) in [
                    ("hp_out_over_open_lp_out", "hp_out", "lp_out"),
                    ("lp_out_over_open_lp_out", "lp_out", "lp_out"),
                    ("hp_out_over_open_hp_out", "hp_out", "hp_out"),
                ] {
                    let (hz, db) =
                        r::resonance_above_median(&rel(n, d)?, Filter::HighPass, 1264.3)?;
                    row.insert(label.into(), json!({"hz": hz, "db": db}));
                }
                out.insert(name.into(), Value::Object(row));
            }
            print(&Value::Object(out))
        }
        ("probe-hp-peak-offset", [b]) => probe_hp_peak_offset(&ng, &root, b),
        ("probe-hp-open-dial", [b, cutoff_mark, peak_mark]) => {
            // The high-pass peak with the open take's high-pass at fraction 0 (the bench) and at
            // the CUTOFF law's mark 0, where the clone's open take had its dial.
            use ms20_lab::patches::{AudioLaw, Control};
            let (bb, trims) = build(b)?;
            let dial = |c: Control, m: f64| c.electrical_with(m, AudioLaw::GenericTwoDecades, bb);
            let ac = |p: &ms20_circuit::Panel| -> Result<plugin_kit_spice::Plot, String> {
                r::run(
                    &ng,
                    &r::filter_ac_deck(p, &trims, bb)?,
                    r::FILTER_AC_ANALYSIS,
                    &root,
                )
            };
            let panel = r::filter_panel(
                Filter::HighPass,
                dial(Control::HpCutoff, num(cutoff_mark)?)?,
                dial(Control::HpPeak, num(peak_mark)?)?,
            );
            let plot = ac(&panel)?;
            let mut out = serde_json::Map::new();
            for (name, hp0) in [
                ("open_hp_fraction_0", 0.0),
                ("open_hp_dial_0", dial(Control::HpCutoff, 0.0)?),
            ] {
                let mut open_panel = r::filter_panel(Filter::LowPass, 1.0, 0.0);
                open_panel.high_pass.cutoff = hp0;
                let open = ac(&open_panel)?;
                let (hz, db) = r::resonance(
                    &r::relative_response(&plot, &open, Filter::HighPass)?,
                    Filter::HighPass,
                    1.0,
                )?;
                out.insert(
                    name.into(),
                    json!({"open_hp_fraction": hp0, "hz": hz, "db": db}),
                );
            }
            print(&Value::Object(out))
        }
        ("probe-hold-cv", [b, f, release, after]) => {
            let (b, _) = build(b)?;
            let (release, after) = (num(release)?, num(after)?);
            let plot = r::run(
                &ng,
                &r::hold_deck(b, num(f)?, release)?,
                &r::hold_analysis(release, after),
                &root,
            )?;
            let v = r::hold_readings(&plot, release, after)?;
            print(
                &json!({"before_v": v[0], "after_50ms_v": v[1], "after_0_5s_v": v[2],
                "after_end_v": v[3], "drift_end_mv": 1e3 * (v[3] - v[0])}),
            )
        }
        _ => Err("unknown command or arguments".into()),
    }
}

// ---------------------------------------------------------------------------------------------

/// The high-pass PEAK at CUTOFF 6 and PEAK marks 0 to 8 by the build's laws, under the readings
/// compared in the build report's part "High-pass PEAK reading", on the loaded bench:
/// - `round1`: `hp_out` over the open take's `lp_out`, less the median from eight times the
///   oscillation to 40 kHz (rounds 1 and 2 and the owner's answers);
/// - `consistent`: `hp_out` over the open take's `hp_out`, re the open take (0 dB), as the analysis
///   read every REV 1 high-pass take at CUTOFF 6 (the bench's reading now);
/// - `main`: `lp_out` over the open take's `lp_out` re the open take, the hardware's path;
/// - `own_median_40k`, `own_median_18k`: `hp_out` over the open `hp_out` less the median from eight
///   times the oscillation to 40 kHz or to 18 kHz;
/// - `open_lp_db`: the open low-pass (`lp_out` over `hp_out` in the open take) at the peak and its
///   median over round 1's passband, the term round 1's reading left in.
fn probe_hp_peak_offset(ng: &Ngspice, root: &Path, b: &str) -> Result<(), String> {
    use ms20_lab::patches::{AudioLaw, Control};
    let (bb, trims) = build(b)?;
    let corner = if bb.filters == circuit::Filters::Klm307 {
        ms20_lab::reference_2026_11_23_round2::SELF_HP_REV2[6]
    } else {
        1264.3
    };
    let dial = |c: Control, m: f64| c.electrical_with(m, AudioLaw::GenericTwoDecades, bb);
    let ac = |p: &ms20_circuit::Panel| -> Result<plugin_kit_spice::Plot, String> {
        r::run(
            ng,
            &r::filter_ac_deck(p, &trims, bb)?,
            r::FILTER_AC_ANALYSIS,
            root,
        )
    };
    let open = ac(&r::filter_panel(Filter::LowPass, 1.0, 0.0))?;
    let cutoff = dial(Control::HpCutoff, 6.0)?;
    let open_lp = r::relative_response_at(&open, "lp_out", &open, "hp_out")?;
    let median = |v: &[(f64, f64)], lo: f64, hi: f64| -> Result<f64, String> {
        let mut x: Vec<f64> = v
            .iter()
            .filter(|p| p.0 >= lo && p.0 <= hi)
            .map(|p| p.1)
            .collect();
        if x.len() < 5 {
            return Err(format!("no passband from {lo} to {hi} Hz"));
        }
        x.sort_by(f64::total_cmp);
        Ok(x[x.len() / 2])
    };
    let mut rows = Vec::new();
    for m in 0..=8 {
        let pf = dial(Control::HpPeak, m as f64)?;
        let plot = ac(&r::filter_panel(Filter::HighPass, cutoff, pf))?;
        let old = r::relative_response_at(&plot, "hp_out", &open, "lp_out")?;
        let own = r::relative_response_at(&plot, "hp_out", &open, "hp_out")?;
        let main = r::relative_response_at(&plot, "lp_out", &open, "lp_out")?;
        let (hz_old, db_old) = r::resonance_above_median(&old, Filter::HighPass, corner)?;
        let (hz, db) = r::resonance(&own, Filter::HighPass, corner)?;
        let (_, db_main) = r::resonance(&main, Filter::HighPass, corner)?;
        let at_peak = open_lp
            .iter()
            .min_by(|p, q| (p.0 / hz).ln().abs().total_cmp(&(q.0 / hz).ln().abs()))
            .ok_or("empty")?
            .1;
        rows.push(json!({
            "mark": m, "peak_fraction": pf,
            "round1": {"hz": hz_old, "db": db_old},
            "consistent": {"hz": hz, "db": db},
            "main": db_main,
            "own_median_40k": db - median(&own, 8.0 * corner, 40000.0)?,
            "own_median_18k": db - median(&own, 8.0 * corner, 18000.0)?,
            "offset_db": db - db_old,
            "open_lp_db": {"at_peak": at_peak, "median_over_round1_passband": median(&open_lp, 8.0 * corner, 40000.0)?},
        }));
    }
    print(
        &json!({"build": b, "cutoff_fraction": cutoff, "corner_hz": corner,
        "machine": ms20_lab::power::machine(), "rows": rows}),
    )
}

/// The low-pass's PEAK 10 self-oscillation at CUTOFF marks 0, 1, 2 and 6 and its PEAK 7 peak at
/// CUTOFF 6, by the build's laws, with LP OUT open (`none`) or loaded by a VCA (`early`, `klm307`)
/// held at SUSTAIN 10.
fn probe_lp_vca_load(ng: &Ngspice, root: &Path, b: &str, load: &str) -> Result<(), String> {
    use ms20_lab::patches::{AudioLaw, Control};
    let (bb, trims) = build(b)?;
    let vca = match load {
        "none" => None,
        "early" => Some(circuit::Vca::Early),
        "klm307" => Some(circuit::Vca::Klm307),
        _ => return Err("load: none, early or klm307".into()),
    };
    let dial = |c: Control, m: f64| c.electrical_with(m, AudioLaw::GenericTwoDecades, bb);
    let table = if bb.filters == circuit::Filters::Klm307 {
        r::SELF_LP_REV2
    } else {
        r::SELF_LP
    };
    let mut rows = Vec::new();
    for m in [0usize, 1, 2, 6] {
        let panel = r::filter_panel(Filter::LowPass, dial(Control::LpCutoff, m as f64)?, 1.0);
        let deck = r::filter_bench_with(&panel, &trims, bb, r::KICK, vca)? + ".save v(lp_out)\n";
        let mut hz = table[m].ok_or("no measured mark")?;
        for _ in 0..3 {
            let (an, start) = r::self_oscillation_analysis(hz);
            let got =
                r::self_oscillation_pitch(&r::run(ng, &deck, &an, root)?, Filter::LowPass, start)?;
            let done = (got / hz).log2().abs() < 0.5;
            hz = got;
            if done {
                break;
            }
        }
        rows.push(json!({"cutoff_mark": m, "self_osc_hz": hz,
            "cents_re_measured": 1200.0 * (hz / table[m].unwrap_or(hz)).log2()}));
    }
    let ac = |panel: &ms20_circuit::Panel| -> Result<String, String> {
        Ok(r::filter_bench_with(panel, &trims, bb, "DC 0 AC 1", vca)?
            + ".save v(lp_out) v(hp_out)\n")
    };
    let open = r::run(
        ng,
        &ac(&r::filter_panel(Filter::LowPass, 1.0, 0.0))?,
        r::FILTER_AC_ANALYSIS,
        root,
    )?;
    let panel = r::filter_panel(
        Filter::LowPass,
        dial(Control::LpCutoff, 6.0)?,
        dial(Control::LpPeak, 7.0)?,
    );
    let plot = r::run(ng, &ac(&panel)?, r::FILTER_AC_ANALYSIS, root)?;
    let (f, db) = r::resonance(
        &r::relative_response(&plot, &open, Filter::LowPass)?,
        Filter::LowPass,
        table[6].ok_or("no corner")?,
    )?;
    print(
        &json!({"build": b, "load": load, "self_oscillation": rows, "peak7_cutoff6": {"hz": f, "db": db}}),
    )
}

/// LEVEL through the voice: VCO 1's saw at LEVEL `mark` (by the build's law), the filters open
/// (HP CUTOFF 0, LP CUTOFF 10, PEAK 0) and the build's VCA at VOLUME 10 with EG2 held at SUSTAIN 10,
/// on the joined pitch side's default note; the fundamental at the mixer, LP OUT and SIGNAL OUT.
fn probe_level_voice(ng: &Ngspice, root: &Path, b: &str, mark: f64) -> Result<(), String> {
    use ms20_circuit::{
        Panel,
        panel::{WaveformOne, WaveformTwo},
        part::Section,
    };
    use ms20_lab::patches::{AudioLaw, Control};
    let (bb, trims) = build(b)?;
    let mut panel = Panel {
        waveform_one: WaveformOne::Saw,
        waveform_two: WaveformTwo::Saw,
        mixer_one: Control::MixerOne.electrical_with(mark, AudioLaw::GenericTwoDecades, bb)?,
        mixer_two: 0.0,
        volume: 1.0,
        ..Panel::default()
    };
    panel.high_pass.cutoff = 0.0;
    panel.high_pass.peak = 0.0;
    panel.low_pass.cutoff = 1.0;
    panel.low_pass.peak = 0.0;
    let deck = ms20_lab::filters::deck_with(
        &[Section::HighPass, Section::LowPass, Section::VcaOutput],
        true,
        &panel,
        &trims,
        bb,
    )?;
    let old = "v_fixture_vca_envelope eg2_vca 0 5\n";
    if deck.matches(old).count() != 1 {
        return Err("the VCA envelope fixture has changed".into());
    }
    let deck = deck.replace(
        old,
        &format!("v_fixture_vca_envelope eg2_vca 0 {}\n", r::SUSTAIN_TOP),
    ) + ".save v(mixed) v(lp_out) v(signal_output)\n";
    let plot = r::run(ng, &deck, "tran 4u 40m 0 4u", root)?;
    let t = plot.get("time").ok_or("time")?;
    let get = |n: &str| plot.get(n).ok_or(format!("missing {n}"));
    let hz = r::pitch(t, get("mixed")?, 0.02)?;
    let amp = |n: &str| -> Result<f64, String> { Ok(r::harmonics(t, get(n)?, hz, 0.02, 1)?[0]) };
    print(
        &json!({"build": b, "mark": mark, "hz": hz, "mixed_v": amp("mixed")?,
        "lp_out_v": amp("lp_out")?, "signal_output_v": amp("signal_output")?}),
    )
}

fn fit_vca(ng: &Ngspice, root: &Path, b: &str) -> Result<(), String> {
    let (b, _) = build(b)?;
    // envelopes.md section 5: EG2 volts as read (loaded) and gain over gain at SUSTAIN 10.
    let marks: [(f64, f64); 11] = [
        (-0.0002, 0.0001),
        (0.2746, 0.0073),
        (0.8358, 0.1709),
        (1.4247, 0.2987),
        (1.9477, 0.4050),
        (2.4377, 0.5023),
        (2.9312, 0.5992),
        (3.4840, 0.7065),
        (4.0479, 0.8152),
        (4.6882, 0.9380),
        (5.0122, 1.0),
    ];
    // EG2's buffer is the unloaded level: the readings × 1.0074 (the ES-6's 0.7 % load).
    let unload = 1.0074;
    let g = |v: f64| -> Result<f64, String> {
        r::vca_gain(&r::run(ng, &r::vca_deck(b, v)?, r::VCA_ANALYSIS, root)?)
    };
    let top = g(5.0122 * unload)?;
    let mut rows = Vec::new();
    for (v, measured) in marks {
        let x = g(v.max(0.0) * unload)? / top;
        rows.push(json!({
            "eg2_v_loaded": v, "eg2_v": v.max(0.0) * unload, "measured": measured, "circuit": x,
            "measured_db": 20.0 * measured.log10(), "circuit_db": 20.0 * x.max(1e-12).log10(),
        }));
    }
    let mut curve = Vec::new();
    for i in 0..=40 {
        let v = 0.15 * i as f64;
        curve.push(json!([v, g(v)? / top]));
    }
    print(&json!({"marks": rows, "curve": curve, "gain_at_top": top}))
}

fn fit_level(ng: &Ngspice, root: &Path, b: &str) -> Result<(), String> {
    let (b, _) = build(b)?;
    // oscillators.md, The mixer: amplitude re mark 10 for VCO 1 and VCO 2.
    let one = [
        0.0005, 0.0188, 0.0624, 0.1077, 0.1504, 0.1871, 0.2221, 0.4490, 0.6819, 0.9364, 1.0,
    ];
    let two = [
        0.0005, 0.0184, 0.0642, 0.1103, 0.1524, 0.1899, 0.2258, 0.4380, 0.6712, 0.9090, 1.0,
    ];
    let g = |second: bool, f: f64| -> Result<f64, String> {
        r::level_gain(&r::run(
            ng,
            &r::level_deck(b, second, f)?,
            r::LEVEL_ANALYSIS,
            root,
        )?)
    };
    let mut out = serde_json::Map::new();
    for (name, second, table) in [("vco1", false, one), ("vco2", true, two)] {
        let top = g(second, 1.0)?;
        let mut grid = Vec::new();
        for i in 0..=100 {
            let f = i as f64 / 100.0;
            grid.push((f, g(second, f)? / top));
        }
        let mut marks = Vec::new();
        for (m, target) in table.iter().enumerate() {
            let (f, got) = if m == 0 {
                (0.0, g(second, 0.0)? / top)
            } else if m == 10 {
                (1.0, 1.0)
            } else {
                let first =
                    invert(&grid, *target, true).ok_or(format!("{name} mark {m} out of range"))?;
                refine(first, *target, true, &grid, 1e-4, |f| {
                    Ok(g(second, f)? / top)
                })?
            };
            marks.push(
                json!({"mark": m, "measured": target, "fraction": f, "circuit": got,
                "residual_db": 20.0 * (got.max(1e-12) / target).log10()}),
            );
        }
        out.insert(name.into(), json!({"marks": marks, "grid": grid}));
    }
    print(&Value::Object(out))
}

fn selfosc(
    ng: &Ngspice,
    root: &Path,
    b: Build,
    trims: &Trims,
    filter: Filter,
    cutoff: f64,
    guess: f64,
) -> Result<f64, String> {
    let deck = r::self_oscillation_deck(filter, cutoff, trims, b)?;
    let mut hz = guess;
    // A second run when the guess was far off, so the window holds enough cycles at its step.
    for _ in 0..3 {
        let (an, start) = r::self_oscillation_analysis(hz);
        let plot = r::run(ng, &deck, &an, root)?;
        let got = r::self_oscillation_pitch(&plot, filter, start)?;
        if (got / hz).log2().abs() < 0.5 {
            return Ok(got);
        }
        hz = got;
    }
    Ok(hz)
}

fn fit_cutoff(ng: &Ngspice, root: &Path, b: &str, which: &str) -> Result<(), String> {
    let (bb, trims) = build(b)?;
    // filters.md section 1, PEAK 10 self-oscillation, Hz at marks 0 to 10 (None: not in band).
    let (filter, table): (Filter, [Option<f64>; 11]) = match which {
        "lp" => (
            Filter::LowPass,
            [
                Some(19.45),
                Some(22.37),
                Some(53.16),
                Some(132.4),
                Some(319.9),
                Some(705.3),
                Some(1535.9),
                Some(3510.9),
                Some(8696.0),
                Some(22995.0),
                None,
            ],
        ),
        "hp" => (
            Filter::HighPass,
            [
                Some(19.87),
                Some(25.59),
                Some(57.36),
                Some(134.0),
                Some(287.3),
                Some(598.7),
                Some(1264.3),
                Some(3046.9),
                Some(8202.4),
                Some(23050.0),
                None,
            ],
        ),
        "lp-rev2" => (
            Filter::LowPass,
            [
                Some(32.43),
                Some(35.06),
                Some(59.47),
                Some(119.9),
                Some(268.6),
                Some(560.8),
                Some(1147.8),
                Some(2465.1),
                Some(5922.9),
                Some(11512.6),
                Some(15417.8),
            ],
        ),
        _ => return Err("lp, hp or lp-rev2".into()),
    };
    let mut grid: Vec<(f64, f64)> = Vec::new();
    let mut guess = 20.0;
    let mut failures = Vec::new();
    for i in 0..=20 {
        let f = i as f64 / 20.0;
        match selfosc(ng, root, bb, &trims, filter, f, guess) {
            Ok(hz) => {
                grid.push((f, hz));
                guess = hz * 1.3;
            }
            Err(e) => failures.push(json!([f, e])),
        }
    }
    let mut marks = Vec::new();
    for (m, target) in table.iter().enumerate() {
        let Some(target) = target else {
            marks.push(json!({"mark": m, "measured_hz": null}));
            continue;
        };
        match invert(&grid, *target, true) {
            Some(f) => {
                // within a cent
                let (ff, got) = refine(f, *target, true, &grid, 0.0005, |x| {
                    selfosc(ng, root, bb, &trims, filter, x, *target)
                })?;
                marks.push(json!({"mark": m, "measured_hz": target, "fraction": ff,
                    "circuit_hz": got, "residual_cents": cents(got, *target), "interpolated": f}));
            }
            None => marks.push(json!({"mark": m, "measured_hz": target, "fraction": null,
                "reason": "outside the circuit's range over the whole track"})),
        }
    }
    print(
        &json!({"filter": which, "build": b, "grid": grid, "grid_failures": failures, "marks": marks}),
    )
}

fn peak(
    ng: &Ngspice,
    root: &Path,
    b: Build,
    trims: &Trims,
    filter: Filter,
    cutoff: f64,
    peak: f64,
) -> Result<(f64, f64), String> {
    let open = r::run(
        ng,
        &r::filter_ac_deck(&r::filter_panel(Filter::LowPass, 1.0, 0.0), trims, b)?,
        r::FILTER_AC_ANALYSIS,
        root,
    )?;
    let plot = r::run(
        ng,
        &r::filter_ac_deck(&r::filter_panel(filter, cutoff, peak), trims, b)?,
        r::FILTER_AC_ANALYSIS,
        root,
    )?;
    r::resonance(
        &r::relative_response(&plot, &open, filter)?,
        filter,
        corner(filter),
    )
}

fn fit_peak(ng: &Ngspice, root: &Path, b: &str, which: &str, cutoff: f64) -> Result<(), String> {
    let (bb, trims) = build(b)?;
    // filters.md, The PEAK law at CUTOFF 6: dB re passband at 0.3 V p-p, marks 0 to 8; 1/Q
    // reaches zero at 8.57 (LP) and 8.59 (HP).
    let (filter, table, onset): (Filter, [f64; 9], f64) = match which {
        "lp" => (
            Filter::LowPass,
            [0.1, 0.1, 0.3, 2.0, 3.9, 5.7, 8.0, 11.1, 15.7],
            8.57,
        ),
        "hp" => (
            Filter::HighPass,
            [-0.1, 0.0, 2.3, 5.0, 7.3, 9.2, 11.2, 13.1, 14.9],
            8.59,
        ),
        _ => return Err("lp or hp".into()),
    };
    let mut grid = Vec::new();
    for i in 0..=50 {
        let p = i as f64 / 50.0;
        let (hz, db) = peak(ng, root, bb, &trims, filter, cutoff, p)?;
        grid.push((p, db, hz));
    }
    // The onset: where the small-signal peak is largest over the grid's finest steps (the poles
    // cross the axis), refined on a finer grid around it.
    let i = (0..grid.len())
        .max_by(|a, b| grid[*a].1.total_cmp(&grid[*b].1))
        .ok_or("grid")?;
    let lo = grid[i.saturating_sub(1)].0;
    let hi = grid[(i + 1).min(grid.len() - 1)].0;
    let mut best = (grid[i].0, grid[i].1);
    for k in 0..=40 {
        let p = lo + (hi - lo) * k as f64 / 40.0;
        let (_, db) = peak(ng, root, bb, &trims, filter, cutoff, p)?;
        if db > best.1 {
            best = (p, db);
        }
    }
    let monotone: Vec<(f64, f64)> = grid
        .iter()
        .filter(|g| g.0 < best.0)
        .map(|g| (g.0, g.1))
        .collect();
    let mut marks = Vec::new();
    let mut fractions = [0.0; 11];
    for (m, target) in table.iter().enumerate() {
        if m == 0 {
            // PEAK 0 is the track's end.
            let (hz, got) = peak(ng, root, bb, &trims, filter, cutoff, 0.0)?;
            marks.push(
                json!({"mark": 0, "measured_db": target, "fraction": 0.0, "circuit_db": got,
                "circuit_hz": hz, "residual_db": got - target}),
            );
            continue;
        }
        let first = invert(&monotone, *target, false).ok_or(format!("mark {m} out of range"))?;
        let (f, got) = refine(first, *target, false, &monotone, 0.02, |x| {
            Ok(peak(ng, root, bb, &trims, filter, cutoff, x)?.1)
        })?;
        let (hz, _) = peak(ng, root, bb, &trims, filter, cutoff, f)?;
        fractions[m] = f;
        marks.push(
            json!({"mark": m, "measured_db": target, "fraction": f, "circuit_db": got,
            "circuit_hz": hz, "residual_db": got - target}),
        );
    }
    // Marks 9 and 10 oscillate: mark 9 is placed so the dial crosses the circuit's onset at the
    // measured 1/Q zero (8.57 or 8.59), and mark 10 is the track's end.
    let nine = fractions[8] + (best.0 - fractions[8]) / (onset - 8.0);
    marks.push(json!({"mark": 9, "fraction": nine, "rule": "onset at the measured mark"}));
    marks.push(json!({"mark": 10, "fraction": 1.0, "rule": "the track's end"}));
    print(
        &json!({"filter": which, "build": b, "cutoff_fraction": cutoff, "onset_mark": onset,
        "onset_fraction": best.0, "onset_peak_db": best.1, "grid": grid, "marks": marks}),
    )
}

fn mg(ng: &Ngspice, root: &Path, b: Build, f: f64, guess: f64) -> Result<f64, String> {
    let deck = r::mg_deck(b, f)?;
    let mut hz = guess;
    for _ in 0..4 {
        let (an, start) = r::mg_analysis(hz, 4.0);
        match r::mg_frequency(&r::run(ng, &deck, &an, root)?, start) {
            Ok(got) if (got / hz).log2().abs() < 0.3 => return Ok(got),
            Ok(got) => hz = got,
            // Slower than the guess: too few cycles in the window.
            Err(_) => hz /= 2.0,
        }
    }
    Err(format!("MG at {f}: no steady frequency"))
}

fn fit_mg(ng: &Ngspice, root: &Path, b: &str) -> Result<(), String> {
    let (bb, _) = build(b)?;
    let table = [
        0.0930, 0.9694, 3.277, 5.757, 7.911, 10.077, 12.084, 14.262, 16.608, 18.901, 20.505,
    ];
    let mut grid = Vec::new();
    let mut guess = 0.1;
    for f in [
        0.0, 0.01, 0.02, 0.05, 0.1, 0.15, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1.0,
    ] {
        let hz = mg(ng, root, bb, f, guess)?;
        grid.push((f, hz));
        guess = hz * 1.5;
    }
    let mut marks = Vec::new();
    for (m, target) in table.iter().enumerate() {
        match invert(&grid, *target, true) {
            Some(first) => {
                let (f, got) = refine(first, *target, true, &grid, 0.001, |x| {
                    mg(ng, root, bb, x, *target)
                })?;
                marks.push(
                    json!({"mark": m, "measured_hz": target, "fraction": f, "circuit_hz": got,
                    "residual_pct": 100.0 * (got / target - 1.0)}),
                );
            }
            None => marks.push(json!({"mark": m, "measured_hz": target, "fraction": null})),
        }
    }
    print(&json!({"build": b, "grid": grid, "marks": marks}))
}

fn porta(ng: &Ngspice, root: &Path, b: Build, f: f64, guess: f64) -> Result<f64, String> {
    let deck = r::portamento_deck(b, f)?;
    let mut tau = guess;
    for _ in 0..3 {
        let got = r::portamento_tau(&r::run(ng, &deck, &r::portamento_analysis(tau), root)?)?;
        if (got / tau).log2().abs() < 0.5 {
            return Ok(got);
        }
        tau = got;
    }
    Ok(tau)
}

fn fit_porta(ng: &Ngspice, root: &Path, b: &str) -> Result<(), String> {
    let (bb, _) = build(b)?;
    // oscillators.md, Portamento: up τ in seconds at marks 0 to 10 (mark 0 is a 1.2 ms slew).
    let table = [
        0.5e-3, 8.8e-3, 25.3e-3, 39.8e-3, 54.6e-3, 61.7e-3, 74.2e-3, 175.2e-3, 302.3e-3, 432.6e-3,
        473.6e-3,
    ];
    let mut grid = Vec::new();
    let mut guess = 1e-3;
    for f in [0.0, 0.01, 0.02, 0.05, 0.1, 0.2, 0.35, 0.5, 0.7, 0.85, 1.0] {
        let tau = porta(ng, root, bb, f, guess)?;
        grid.push((f, tau));
        guess = tau * 1.5;
    }
    let mut marks = Vec::new();
    for (m, target) in table.iter().enumerate() {
        match invert(&grid, *target, true) {
            Some(first) => {
                let (f, got) = refine(first, *target, true, &grid, 0.002, |x| {
                    porta(ng, root, bb, x, *target)
                })?;
                marks.push(
                    json!({"mark": m, "measured_s": target, "fraction": f, "circuit_s": got,
                    "residual_pct": 100.0 * (got / target - 1.0)}),
                );
            }
            None => marks.push(json!({"mark": m, "measured_s": target, "fraction": null})),
        }
    }
    print(&json!({"build": b, "grid": grid, "marks": marks}))
}

#[allow(clippy::too_many_arguments)]
fn pulse(
    ng: &Ngspice,
    root: &Path,
    b: Build,
    two: bool,
    f: f64,
    cv: f64,
    guess: f64,
) -> Result<(f64, f64), String> {
    let (an, start) = r::pulse_analysis(guess, 12.0);
    r::pulse_duty(
        &r::run(ng, &r::pulse_deck(b, two, f, cv)?, &an, root)?,
        two,
        start,
    )
}

fn fit_pw(ng: &Ngspice, root: &Path, b: &str) -> Result<(), String> {
    let (bb, _) = build(b)?;
    // oscillators.md, Pulse width: the narrow duty at marks 0 to 8 (none at 9 and 10), MIDI 48.
    let table = [
        0.498, 0.472, 0.406, 0.348, 0.285, 0.230, 0.172, 0.114, 0.054,
    ];
    let cv = 1.0;
    let mut grid = Vec::new();
    let mut gone = Vec::new();
    for f in [0.0, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1.0] {
        match pulse(ng, root, bb, false, f, cv, 130.0) {
            Ok((hz, d)) => grid.push((f, d, hz)),
            Err(e) => gone.push(json!([f, e])),
        }
    }
    let curve: Vec<(f64, f64)> = grid.iter().map(|g| (g.0, g.1)).collect();
    let mut marks = Vec::new();
    for (m, target) in table.iter().enumerate() {
        match invert(&curve, *target, false) {
            Some(first) => {
                let (f, got) = refine(first, *target, false, &curve, 0.001, |x| {
                    Ok(pulse(ng, root, bb, false, x, cv, 130.0)?.1)
                })?;
                let (hz, _) = pulse(ng, root, bb, false, f, cv, 130.0)?;
                marks.push(
                    json!({"mark": m, "measured": target, "fraction": f, "circuit": got, "hz": hz,
                    "residual_points": 100.0 * (got - target)}),
                );
            }
            None => marks.push(json!({"mark": m, "measured": target, "fraction": null})),
        }
    }
    print(&json!({"build": b, "grid": grid, "no_pulse": gone, "marks": marks}))
}

fn eg(ng: &Ngspice, root: &Path, b: Build, time: EgTime, f: f64) -> Result<f64, String> {
    let (deck, an, on, off) = r::eg_deck(b, time, f)?;
    r::eg_time(&r::run(ng, &deck, &an, root)?, time, on, off)
}

fn fit_eg(ng: &Ngspice, root: &Path, b: &str, only: &[&str]) -> Result<(), String> {
    let (bb, _) = build(b)?;
    let fractions = [0.0, 0.02, 0.06, 0.1, 0.15, 0.2, 0.35, 0.65, 0.9, 1.0];
    let mut out = serde_json::Map::new();
    for time in EgTime::ALL
        .into_iter()
        .filter(|t| only.is_empty() || only.contains(&t.id()))
    {
        let mut grid = Vec::new();
        for f in fractions {
            match eg(ng, root, bb, time, f) {
                Ok(s) => grid.push(json!([f, s])),
                Err(e) => grid.push(json!([f, null, e])),
            }
        }
        out.insert(time.id().into(), json!(grid));
        eprintln!("{} done", time.id());
    }
    print(&json!({"build": b, "grid": out}))
}

/// The filters' oscillation at CUTOFF 6 (filters.md section 1), the PEAK law's corner.
fn corner(filter: Filter) -> f64 {
    match filter {
        Filter::LowPass => 1535.9,
        Filter::HighPass => 1264.3,
    }
}

/// Every mark of one law on build `b`, the knob set by its dial mark through the build's taper,
/// against the measurement: the evidence the report's tables give.
fn verify(ng: &Ngspice, root: &Path, b: &str, law: &str) -> Result<(), String> {
    let (bb, trims) = build(b)?;
    let mut rows = Vec::new();
    match law {
        "level" => {
            for (two, table) in [(false, r::LEVEL_ONE), (true, r::LEVEL_TWO)] {
                for (m, measured) in table.iter().enumerate() {
                    let got = r::level_at(ng, root, bb, two, m as f64)?;
                    rows.push(json!({"pot": if two {"VR14"} else {"VR13"}, "mark": m, "measured": measured,
                        "circuit": got, "residual_db": 20.0 * (got.max(1e-12) / measured).log10()}));
                }
            }
        }
        "pw" => {
            for m in 0..=10 {
                let got = r::pw_at(ng, root, bb, m as f64)?;
                let measured = r::PW_NARROW.get(m).copied();
                rows.push(json!({"mark": m, "measured": measured, "circuit": got,
                    "residual_points": match (got, measured) { (Some(g), Some(x)) => json!(100.0 * (g - x)), _ => Value::Null }}));
            }
        }
        "portamento" => {
            for (m, measured) in r::PORTAMENTO_TAU.iter().enumerate() {
                let got = r::portamento_at(ng, root, bb, m as f64, *measured)?;
                rows.push(json!({"mark": m, "measured_s": measured, "circuit_s": got,
                    "residual_pct": 100.0 * (got / measured - 1.0)}));
            }
        }
        "mg" => {
            for (m, measured) in r::MG_HZ.iter().enumerate() {
                let got = r::mg_at(ng, root, bb, m as f64, *measured)?;
                rows.push(json!({"mark": m, "measured_hz": measured, "circuit_hz": got,
                    "residual_pct": 100.0 * (got / measured - 1.0)}));
            }
        }
        "peak-lp" | "peak-hp" => {
            let (filter, table) = if law == "peak-lp" { (Filter::LowPass, r::PEAK_LP_DB) } else { (Filter::HighPass, r::PEAK_HP_DB) };
            for (m, measured) in table.iter().enumerate() {
                let (hz, got) = r::peak_at(ng, root, bb, &trims, filter, 6.0, m as f64)?;
                rows.push(json!({"cutoff": 6, "mark": m, "measured_db": measured, "circuit_db": got,
                    "circuit_hz": hz, "residual_db": got - measured}));
            }
        }
        "peak7" => {
            // A cross-check outside the fit: PEAK 7 at other CUTOFF marks (filters.md, PEAK 7 at
            // 0.3 V p-p): (mark, LP Hz, LP dB, HP Hz, HP dB). The high-pass is read re the open
            // take as the bench reads it (`SW-HPmm-pk7`, `peak.re_open_db`; filters.md's 13.0 dB at
            // CUTOFF 4 is re a median over 1119 to 4475 Hz standing 0.25 dB above the open take).
            let table = [(2, 56.9, 11.8, 59.5, 14.95), (4, 322.0, 11.4, 313.0, 13.29), (6, 1467.0, 11.1, 1345.0, 13.12), (8, 7948.0, 12.2, 7722.0, 12.9)];
            for (m, lph, lpd, hph, hpd) in table {
                for (filter, hz, db) in [(Filter::LowPass, lph, lpd), (Filter::HighPass, hph, hpd)] {
                    match r::peak_at(ng, root, bb, &trims, filter, m as f64, 7.0) {
                        Ok((f, got)) => rows.push(json!({"filter": format!("{filter:?}"), "cutoff": m, "measured_hz": hz,
                            "measured_db": db, "circuit_hz": f, "circuit_db": got, "residual_db": got - db,
                            "residual_cents": cents(f, hz)})),
                        Err(e) => rows.push(json!({"filter": format!("{filter:?}"), "cutoff": m, "error": e})),
                    }
                }
            }
        }
        "cutoff-lp" | "cutoff-hp" | "cutoff-lp-rev2" => {
            let (filter, table) = match law {
                "cutoff-lp" => (Filter::LowPass, r::SELF_LP),
                "cutoff-hp" => (Filter::HighPass, r::SELF_HP),
                _ => (Filter::LowPass, r::SELF_LP_REV2),
            };
            for (m, measured) in table.iter().enumerate() {
                let got = r::self_oscillation_at(ng, root, bb, &trims, filter, m as f64, measured.unwrap_or(40000.0))?;
                rows.push(json!({"mark": m, "measured_hz": measured, "circuit_hz": got,
                    "residual_cents": measured.map(|x| cents(got, x))}));
            }
        }
        "eg" => {
            for (i, time) in EgTime::ALL.into_iter().enumerate() {
                for m in 0..=10 {
                    let got = r::eg_at(ng, root, bb, time, m as f64)?;
                    let measured = r::EG_SECONDS[i][m];
                    rows.push(json!({"time": time.id(), "mark": m, "measured_s": if measured.is_nan() { Value::Null } else { json!(measured) }, "circuit_s": got}));
                }
            }
        }
        _ => return Err("level, pw, portamento, mg, peak-lp, peak-hp, cutoff-lp, cutoff-hp, cutoff-lp-rev2 or eg".into()),
    }
    print(&json!({"build": b, "law": law, "machine": ms20_lab::power::machine(), "rows": rows}))
}
