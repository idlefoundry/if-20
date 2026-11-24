//! Round 2's fits on `REFERENCE_2026_11_23` (docs/work/reference-2026-11-23-build-report.md, part
//! "Round 2"): each block in ngspice 47 (through plugin-kit-spice's slots and lock) against
//! `docs/calibration/reference-2026-11-23/round2-*`. Runs are cached under CACHE (deleted after).
//!
//!     cargo run -p ms20-lab --example reference_2026_11_23_round2_fit -- CACHE COMMAND [ARGS]
//!
//! `probe-*` commands print measurements; `fit-*` commands print a JSON record of a fit.
use ms20_circuit::{Trims, circuit::Build};
use ms20_lab::reference_2026_11_23 as r1;
use ms20_lab::reference_2026_11_23_round2::{self as r2, FmSource};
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

fn build(name: &str) -> Result<(Build, Trims), String> {
    Ok(match name {
        "drawing" => (Build::DRAWING, Trims::FACTORY),
        "ref" => (Build::REFERENCE_2026_11_23, Trims::REFERENCE_2026_11_23),
        "ref-rev2" => (
            Build::REFERENCE_2026_11_23_REV2,
            Trims::REFERENCE_2026_11_23,
        ),
        // The reference build with the drawing's R55 (75 kΩ), to see what R55 moves.
        "ref-r55-drawn" => (
            Build {
                pitch_sum: ms20_circuit::circuit::PitchSum::Drawing,
                ..Build::REFERENCE_2026_11_23
            },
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

fn cents(a: f64, b: f64) -> f64 {
    1200.0 * (a / b).log2()
}

fn filter(name: &str) -> Result<r1::Filter, String> {
    match name {
        "lp" => Ok(r1::Filter::LowPass),
        "hp" => Ok(r1::Filter::HighPass),
        _ => Err("lp or hp".into()),
    }
}

fn execute() -> Result<(), String> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.len() < 2 {
        return Err("usage: reference_2026_11_23_round2_fit CACHE COMMAND [ARGS]".into());
    }
    let root = PathBuf::from(&a[0]);
    let ng = Ngspice::find().map_err(|e| e.to_string())?;
    if ng.version != plugin_kit_spice::REFERENCE {
        return Err(format!("need ngspice 47, found {}", ng.version));
    }
    let rest: Vec<&str> = a[2..].iter().map(String::as_str).collect();
    match (a[1].as_str(), rest.as_slice()) {
        ("probe-eg-outputs", [b]) => probe_eg_outputs(&ng, &root, b),
        ("probe-fm", [b, mg, eg, src, v]) => {
            let (bb, _) = build(b)?;
            let source = match *src {
                "mg" => FmSource::Mg(num(v)?),
                "eg1" => FmSource::Eg1(num(v)?),
                _ => return Err("mg or eg1".into()),
            };
            let (f1, f2) = r2::fm_hz(&ng, &root, bb, num(mg)?, num(eg)?, source)?;
            print(&json!({"vco1_hz": f1, "vco2_hz": f2}))
        }
        ("probe-filter-mod", [b, which, cutoff, eg, mg, vcf, tovcf]) => {
            let (bb, trims) = build(b)?;
            let hz = r2::filter_mod_pitch(
                &ng,
                &root,
                filter(which)?,
                num(cutoff)?,
                num(eg)?,
                num(mg)?,
                num(vcf)?,
                num(tovcf)?,
                &trims,
                bb,
                100.0,
            )?;
            print(&json!({"hz": hz}))
        }
        ("probe-eg2-filter", [b, which, cutoff, eg, sustain]) => {
            let (bb, trims) = build(b)?;
            let f = filter(which)?;
            let deck = r2::eg2_filter_deck(f, num(cutoff)?, num(eg)?, num(sustain)?, &trims, bb)?;
            let plot = r1::run(&ng, &deck, "tran 10u 850m 0 10u", &root)?;
            let t = plot.get("time").ok_or("time")?;
            let y = plot.get(f.output()).ok_or("output")?;
            let rest = r2::pitch_between(t, y, 0.15, 0.29);
            let held = r2::pitch_between(t, y, 0.6, 0.85);
            print(&json!({
                "rest_hz": rest.as_ref().ok(), "rest_err": rest.as_ref().err(),
                "held_hz": held.as_ref().ok(), "held_err": held.as_ref().err(),
                "eg2_vca_rest": r2::value_at(&plot, "eg2_vca", 0.29)?,
                "eg2_vca_held": r2::value_at(&plot, "eg2_vca", 0.8)?,
                "eg2_vcf_rest": r2::value_at(&plot, "eg2_vcf", 0.29)?,
                "eg2_vcf_held": r2::value_at(&plot, "eg2_vcf", 0.8)?,
            }))
        }
        ("probe-fm-depth", [b, pot, f]) => {
            let (bb, _) = build(b)?;
            let v = r2::fm_cents_per_volt(&ng, &root, bb, fm_pot(pot)?, num(f)?)?;
            print(&json!({"cents_per_volt": v}))
        }
        ("fit-fm", [b]) => fit_fm(&ng, &root, b),
        ("probe-pitch2", [b, f]) => {
            let (bb, _) = build(b)?;
            let hz = r2::pitch2_hz(&ng, &root, bb, num(f)?)?;
            let centre = r2::pitch2_hz(&ng, &root, bb, 0.5)?;
            print(&json!({"hz": hz, "cents": cents(hz, centre)}))
        }
        ("probe-filter-depth", [b, which, depth, f]) => {
            let (bb, trims) = build(b)?;
            let fl = filter(which)?;
            let v = r2::filter_depth(
                &ng,
                &root,
                bb,
                &trims,
                fl,
                depth_of(depth)?,
                num(f)?,
                cutoff2(fl),
            )?;
            print(&json!({"oct_per_volt": v}))
        }
        ("fit-pitch2", [b]) => fit_pitch2(&ng, &root, b),
        ("verify", [b, law]) => verify(&ng, &root, b, law),
        ("probe-pwm", [b]) => probe_pwm(&ng, &root, b),
        ("probe-pwm-share", [b, f, v]) => {
            let (bb, _) = build(b)?;
            let high = r2::pwm_high_share(&ng, &root, bb, num(f)?, num(v)?)?;
            print(&json!({"build": b, "fraction": num(f)?, "volts": num(v)?, "high": high}))
        }
        ("probe-pw-closing", [b]) => probe_pw_closing(&ng, &root, b),
        ("probe-limiter", [b, which, cutoff, peak, x03, x2]) => probe_limiter(
            &ng,
            &root,
            b,
            which,
            num(cutoff)?,
            num(peak)?,
            num(x03)?,
            num(x2)?,
        ),
        ("probe-hold", [b, mark]) => {
            let (bb, _) = build(b)?;
            let s = r1::eg_at(&ng, &root, bb, r1::EgTime::Eg2Hold, num(mark)?)?;
            print(&json!({"mark": num(mark)?, "seconds_from_gate_on": s}))
        }
        ("fit-cutoff-hp-rev2", [b]) => fit_cutoff_hp_rev2(&ng, &root, b),
        ("fit-peak-rev2", [b, which, cutoff]) => fit_peak_rev2(&ng, &root, b, which, num(cutoff)?),
        ("probe-peak-rev2", [b, which, cutoff, p]) => {
            let (bb, trims) = build(b)?;
            let (hz, db) = r2::peak_rev2(
                &ng,
                &root,
                bb,
                &trims,
                filter(which)?,
                num(cutoff)?,
                num(p)?,
            )?;
            print(&json!({"hz": hz, "db": db}))
        }
        ("fit-filter-depth", [b, which, depth]) => fit_filter_depth(&ng, &root, b, which, depth),
        _ => Err("unknown command or arguments".into()),
    }
}

fn probe_eg_outputs(ng: &Ngspice, root: &Path, b: &str) -> Result<(), String> {
    let (bb, _) = build(b)?;
    let (deck, an) = r2::eg1_outputs_deck(bb)?;
    let p1 = r1::run(ng, &deck, &an, root)?;
    let mut eg1 = serde_json::Map::new();
    for name in ["eg1_vco", "eg1_j12", "eg1_reverse", "eg1_buffer"] {
        eg1.insert(
            name.into(),
            json!({"rest": r2::value_at(&p1, name, 0.009)?, "full": r2::value_at(&p1, name, 0.245)?}),
        );
    }
    let mut eg2 = serde_json::Map::new();
    for sustain in [1.0, 0.5] {
        let (deck, an) = r2::eg2_outputs_deck(bb, sustain)?;
        let p2 = r1::run(ng, &deck, &an, root)?;
        let mut m = serde_json::Map::new();
        for name in ["eg2_vca", "eg2_vcf", "eg2_reverse"] {
            m.insert(
                name.into(),
                json!({"rest": r2::value_at(&p2, name, 0.009)?, "held": r2::value_at(&p2, name, 0.39)?}),
            );
        }
        eg2.insert(format!("sustain {sustain}"), Value::Object(m));
    }
    print(&json!({"eg1": eg1, "eg2": eg2}))
}

fn fm_pot(s: &str) -> Result<r2::FmPot, String> {
    match s {
        "mg" => Ok(r2::FmPot::Mg),
        "eg1" => Ok(r2::FmPot::Eg1),
        _ => Err("mg or eg1".into()),
    }
}

fn depth_of(s: &str) -> Result<r2::Depth, String> {
    match s {
        "eg2" => Ok(r2::Depth::Eg2),
        "mg" => Ok(r2::Depth::Mg),
        _ => Err("eg2 or mg".into()),
    }
}

/// CUTOFF 2 on the reference build: the fitted REV 1 CUTOFF law's mark 2 (the depth takes' setting).
fn cutoff2(f: r1::Filter) -> f64 {
    use ms20_circuit::part::MeasuredLaw;
    match f {
        r1::Filter::LowPass => MeasuredLaw::LpCutoff.marks()[2],
        r1::Filter::HighPass => MeasuredLaw::HpCutoff.marks()[2],
    }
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
/// the best (fraction, measure). As the round-1 fits' `refine`.
fn refine(
    first: f64,
    target: f64,
    log: bool,
    grid: &[(f64, f64)],
    tol: f64,
    eval: &dyn Fn(f64) -> Result<f64, String>,
) -> Result<(f64, f64), String> {
    let g = |v: f64| if log { v.max(1e-300).ln() } else { v };
    let tt = g(target);
    let mut pts: Vec<(f64, f64)> = vec![(first, eval(first)?)];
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
        if g(ny) != g(y) {
            slope = (g(ny) - g(y)) / (nx - x);
        }
        pts.push((nx, ny));
    }
    Ok(pts
        .into_iter()
        .min_by(|a, b| (g(a.1) - tt).abs().total_cmp(&(g(b.1) - tt).abs()))
        .expect("one point"))
}

/// The marks' records and the grid (fraction, measure).
type Fitted = (Vec<Value>, Vec<(f64, f64)>);

/// Each measured mark inverted from a grid of the pot and refined; a mark beyond the track's
/// reach sits at the track's end with its residual. Returns the marks' records and the grid.
fn fit_marks(
    grid_fractions: &[f64],
    targets: &[(usize, f64)],
    log: bool,
    tol: f64,
    eval: &dyn Fn(f64) -> Result<f64, String>,
) -> Result<Fitted, String> {
    let mut grid = Vec::new();
    for &f in grid_fractions {
        let v = eval(f)?;
        eprintln!("grid {f}: {v}");
        grid.push((f, v));
    }
    let mut marks = Vec::new();
    for &(m, target) in targets {
        let (fraction, got) = match invert(&grid, target, log) {
            Some(first) => refine(first, target, log, &grid, tol, eval)?,
            None => {
                let end = grid[grid.len() - 1];
                if (target - end.1).abs() < (target - grid[0].1).abs() {
                    end
                } else {
                    grid[0]
                }
            }
        };
        let residual = if log {
            got / target - 1.0
        } else {
            got - target
        };
        eprintln!("mark {m}: {fraction} gives {got} against {target}");
        marks.push(
            json!({"mark": m, "measured": target, "fraction": fraction, "circuit": got,
            "residual": residual}),
        );
    }
    Ok((marks, grid))
}

const DEPTH_GRID: [f64; 13] = [
    0.01, 0.02, 0.035, 0.05, 0.08, 0.12, 0.17, 0.25, 0.35, 0.5, 0.7, 0.85, 1.0,
];

fn fit_fm(ng: &Ngspice, root: &Path, b: &str) -> Result<(), String> {
    let (bb, _) = build(b)?;
    let mg = [
        (1, 16.4525),
        (2, 57.944),
        (4, 133.077),
        (6, 197.337),
        (8, 678.252),
        (10, 1322.54),
    ];
    let eg = [
        (1, 18.1722),
        (2, 59.014),
        (4, 132.243),
        (6, 194.685),
        (8, 659.374),
        (10, 1310.02),
    ];
    let mut out = serde_json::Map::new();
    for (pot, targets, name) in [(r2::FmPot::Mg, mg, "fm_mg"), (r2::FmPot::Eg1, eg, "fm_eg1")] {
        let eval = |f: f64| r2::fm_cents_per_volt(ng, root, bb, pot, f);
        let (marks, grid) = fit_marks(&DEPTH_GRID, &targets, true, 1e-3, &eval)?;
        out.insert(name.into(), json!({"marks": marks, "grid": grid}));
    }
    print(&Value::Object(out))
}

fn fit_filter_depth(
    ng: &Ngspice,
    root: &Path,
    b: &str,
    which: &str,
    depth: &str,
) -> Result<(), String> {
    let (bb, trims) = build(b)?;
    let f = filter(which)?;
    let d = depth_of(depth)?;
    let targets: [(usize, f64); 5] = match (f, d) {
        (r1::Filter::LowPass, r2::Depth::Eg2) => [
            (2, 0.08621),
            (4, 0.18475),
            (6, 0.27471),
            (8, 1.05101),
            (10, 1.86972),
        ],
        (r1::Filter::LowPass, r2::Depth::Mg) => [
            (2, 0.07237),
            (4, 0.17059),
            (6, 0.25608),
            (8, 0.91907),
            (10, 1.75804),
        ],
        (r1::Filter::HighPass, r2::Depth::Eg2) => [
            (2, 0.08296),
            (4, 0.1817),
            (6, 0.27855),
            (8, 1.01531),
            (10, 1.84408),
        ],
        (r1::Filter::HighPass, r2::Depth::Mg) => [
            (2, 0.07921),
            (4, 0.17048),
            (6, 0.2507),
            (8, 0.92696),
            (10, 1.72824),
        ],
    };
    let eval = |x: f64| r2::filter_depth(ng, root, bb, &trims, f, d, x, cutoff2(f));
    let (marks, grid) = fit_marks(&DEPTH_GRID, &targets, true, 1e-3, &eval)?;
    print(&json!({"filter": which, "depth": depth, "marks": marks, "grid": grid}))
}

/// VCO 2 PITCH at MIDI 60 against its centre (`round2-oscillators.md`, VCO 2 PITCH law), marks 0
/// to 10; mark 5 is the centre by construction.
pub const PITCH2_CENTS: [f64; 11] = [
    -2633.73, -2452.49, -1776.49, -1210.77, -591.091, 0.0, 557.103, 1197.6, 1821.75, 2564.48,
    2769.14,
];

fn fit_pitch2(ng: &Ngspice, root: &Path, b: &str) -> Result<(), String> {
    let (bb, _) = build(b)?;
    let targets: Vec<(usize, f64)> = (0..11)
        .filter(|m| *m != 5)
        .map(|m| (m, PITCH2_CENTS[m]))
        .collect();
    let eval = |f: f64| r2::pitch2_cents(ng, root, bb, f);
    let grid = [
        0.0, 0.05, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 0.95, 1.0,
    ];
    let (marks, grid) = fit_marks(&grid, &targets, false, 0.3, &eval)?;
    print(&json!({"marks": marks, "grid": grid}))
}

fn selfosc(
    ng: &Ngspice,
    root: &Path,
    b: Build,
    trims: &Trims,
    f: r1::Filter,
    cutoff: f64,
    guess: f64,
) -> Result<f64, String> {
    let deck = r1::self_oscillation_deck(f, cutoff, trims, b)?;
    let mut hz = guess;
    for _ in 0..3 {
        let (an, start) = r1::self_oscillation_analysis(hz);
        let got = r1::self_oscillation_pitch(&r1::run(ng, &deck, &an, root)?, f, start)?;
        if (got / hz).log2().abs() < 0.5 {
            return Ok(got);
        }
        hz = got;
    }
    Ok(hz)
}

/// REV 2's high-pass CUTOFF from its PEAK 10 self-oscillation, as the round-1 fits' `fit-cutoff`.
fn fit_cutoff_hp_rev2(ng: &Ngspice, root: &Path, b: &str) -> Result<(), String> {
    let (bb, trims) = build(b)?;
    let f = r1::Filter::HighPass;
    let mut grid: Vec<(f64, f64)> = Vec::new();
    let mut guess = 20.0;
    let mut failures = Vec::new();
    for i in 0..=20 {
        let x = i as f64 / 20.0;
        match selfosc(ng, root, bb, &trims, f, x, guess) {
            Ok(hz) => {
                eprintln!("grid {x}: {hz}");
                grid.push((x, hz));
                guess = hz * 1.3;
            }
            Err(e) => failures.push(json!([x, e])),
        }
    }
    let mut marks = Vec::new();
    for (m, target) in r2::SELF_HP_REV2.iter().enumerate() {
        match invert(&grid, *target, true) {
            Some(first) => {
                let eval = |x: f64| selfosc(ng, root, bb, &trims, f, x, *target);
                let (x, got) = refine(first, *target, true, &grid, 0.0005, &eval)?;
                eprintln!("mark {m}: {x} gives {got}");
                marks.push(json!({"mark": m, "measured_hz": target, "fraction": x,
                    "circuit_hz": got, "residual_cents": cents(got, *target)}));
            }
            None => marks.push(json!({"mark": m, "measured_hz": target, "fraction": null,
                "reason": "outside the circuit's range over the whole track"})),
        }
    }
    print(
        &json!({"filter": "hp-rev2", "build": b, "grid": grid, "grid_failures": failures, "marks": marks}),
    )
}

/// A REV 2 PEAK law at CUTOFF `cutoff` (fraction), as the round-1 fits' `fit-peak`: the marks
/// whose 0.3 V peak height is 0.5 dB or more fitted to it; the marks under that (the analysis's
/// ripple floor, where a peak can't be told from ripple) spaced linearly from mark 0 (the track's
/// end) to the first fitted mark; the first mark past the onset placed so the dial crosses the
/// circuit's onset at the measured 1/Q zero, or at the track's end if that lies beyond it; any mark
/// between that and mark 10 halfway; mark 10 the track's end.
fn fit_peak_rev2(
    ng: &Ngspice,
    root: &Path,
    b: &str,
    which: &str,
    cutoff: f64,
) -> Result<(), String> {
    let (bb, trims) = build(b)?;
    let f = filter(which)?;
    let (table, onset): (Vec<f64>, f64) = match f {
        r1::Filter::HighPass => (r2::PEAK_HP_REV2_DB.to_vec(), r2::ONSET_HP_REV2),
        r1::Filter::LowPass => (r2::PEAK_LP_REV2_DB.to_vec(), r2::ONSET_LP_REV2),
    };
    let pk = |x: f64| r2::peak_rev2(ng, root, bb, &trims, f, cutoff, x);
    let mut grid = Vec::new();
    for i in 0..=50 {
        let x = i as f64 / 50.0;
        let (hz, db) = pk(x)?;
        grid.push((x, db, hz));
    }
    let i = (0..grid.len())
        .max_by(|a, b| grid[*a].1.total_cmp(&grid[*b].1))
        .ok_or("grid")?;
    let lo = grid[i.saturating_sub(1)].0;
    let hi = grid[(i + 1).min(grid.len() - 1)].0;
    let mut best = (grid[i].0, grid[i].1);
    for k in 0..=40 {
        let x = lo + (hi - lo) * k as f64 / 40.0;
        let (_, db) = pk(x)?;
        if db > best.1 {
            best = (x, db);
        }
    }
    let monotone: Vec<(f64, f64)> = grid
        .iter()
        .filter(|g| g.0 < best.0)
        .map(|g| (g.0, g.1))
        .collect();
    let floor = 0.5;
    let first_fitted = table
        .iter()
        .position(|t| *t >= floor)
        .ok_or("no mark above the floor")?;
    let mut fractions = vec![0.0; table.len()];
    let mut rules = vec!["fitted to the 0.3 V peak height"; table.len()];
    for m in first_fitted..table.len() {
        let target = table[m];
        let first = invert(&monotone, target, false).ok_or(format!("mark {m} out of range"))?;
        let eval = |x: f64| Ok(pk(x)?.1);
        let (x, got) = refine(first, target, false, &monotone, 0.02, &eval)?;
        eprintln!("mark {m}: {x} gives {got} dB");
        fractions[m] = x;
    }
    rules[0] = "the track's end";
    for m in 1..first_fitted {
        fractions[m] = fractions[first_fitted] * m as f64 / first_fitted as f64;
        rules[m] = "under the ripple floor: spaced linearly to the first fitted mark";
    }
    let mut marks = Vec::new();
    for (m, target) in table.iter().enumerate() {
        let (hz, got) = pk(fractions[m])?;
        marks.push(
            json!({"mark": m, "measured_db": target, "fraction": fractions[m], "circuit_db": got,
            "circuit_hz": hz, "residual_db": got - target, "rule": rules[m]}),
        );
    }
    let last = table.len() - 1;
    let wanted = fractions[last] + (best.0 - fractions[last]) / (onset - last as f64);
    let next = wanted.min(1.0);
    let onset_at = last as f64 + (best.0 - fractions[last]) / (next - fractions[last]);
    marks.push(json!({"mark": last + 1, "fraction": next, "onset_at_mark": onset_at,
        "rule": if wanted > 1.0 { "the track's end (the onset rule asks for more)" } else { "onset at the measured 1/Q zero" }}));
    if last + 2 < 10 {
        marks.push(json!({"mark": last + 2, "fraction": 0.5 * (next + 1.0), "rule": "halfway to the track's end (oscillates; not measured as a peak)"}));
    }
    marks.push(json!({"mark": 10, "fraction": 1.0, "rule": "the track's end"}));
    print(
        &json!({"filter": which, "build": b, "cutoff_fraction": cutoff, "onset_mark": onset,
        "onset_fraction": best.0, "onset_peak_db": best.1, "grid": grid, "marks": marks}),
    )
}

/// The PEAK limiter at (cutoff, peak) fractions: the drive at the filter's input is set so its
/// output at the small-signal peak stands `x03` dB re the circuit's own PEAK 10 oscillation at that
/// CUTOFF, as the 0.3 V p-p take's does re the clone's; then 2 V p-p is that drive times 2 / 0.3
/// (the path to the filter taken as linear). Prints the 2 V output re the oscillation against the
/// take's `x2`, and the compression, 2 V over 0.3 V less 20 log (2 / 0.3).
#[allow(clippy::too_many_arguments)]
fn probe_limiter(
    ng: &Ngspice,
    root: &Path,
    b: &str,
    which: &str,
    cutoff: f64,
    peak: f64,
    x03: f64,
    x2: f64,
) -> Result<(), String> {
    let (bb, trims) = build(b)?;
    let f = filter(which)?;
    let (osc_hz, osc) = r2::oscillation(ng, root, f, cutoff, &trims, bb, 1000.0)?;
    let open = r1::run(
        ng,
        &r1::filter_ac_deck(&r1::open_panel(bb)?, &trims, bb)?,
        r1::FILTER_AC_ANALYSIS,
        root,
    )?;
    let ac = r1::run(
        ng,
        &r1::filter_ac_deck(&r1::filter_panel(bb, f, cutoff, peak)?, &trims, bb)?,
        r1::FILTER_AC_ANALYSIS,
        root,
    )?;
    let (fp, peak_db) = r1::resonance(&r1::relative_response(&ac, &open, f)?, f, osc_hz)?;
    let out = |a: f64| r2::driven_amplitude(ng, root, f, cutoff, peak, a, fp, &trims, bb);
    let target = osc * 10f64.powf(x03 / 20.0);
    let a0 = 1e-3;
    let g = out(a0)? / a0;
    let mut pts = vec![(target / g, out(target / g)?)];
    let ln = |v: f64| v.ln();
    let mut slope = 1.0;
    for _ in 0..5 {
        let (a, y) = pts[pts.len() - 1];
        if (ln(y) - ln(target)).abs() < 0.002 {
            break;
        }
        let na = (ln(a) + (ln(target) - ln(y)) / slope).exp();
        let ny = out(na)?;
        if ny != y {
            slope = (ln(ny) - ln(y)) / (ln(na) - ln(a));
        }
        pts.push((na, ny));
    }
    let (a03, y03) = *pts
        .iter()
        .min_by(|p, q| {
            (ln(p.1) - ln(target))
                .abs()
                .total_cmp(&(ln(q.1) - ln(target)).abs())
        })
        .expect("one");
    let y2 = out(a03 * 2.0 / 0.3)?;
    let db = |v: f64| 20.0 * v.log10();
    print(&json!({
        "filter": which, "build": b, "cutoff_fraction": cutoff, "peak_fraction": peak,
        "oscillation_hz": osc_hz, "oscillation_peak_v": osc, "small_signal_peak_hz": fp,
        "small_signal_peak_db": peak_db, "small_signal_gain_at_peak": g,
        "drive_0p3_peak_v": a03, "out_0p3_re_osc_db": db(y03 / osc), "measured_0p3_re_osc_db": x03,
        "out_0p3_compression_db": db(y03 / (g * a03)),
        "out_2_re_osc_db": db(y2 / osc), "measured_2_re_osc_db": x2,
        "compression_db": db(y2 / y03) - db(2.0 / 0.3), "measured_compression_db": x2 - x03 - db(2.0 / 0.3),
    }))
}

/// PWM IN as the proposal would carry it: the slope of the high share in points per volt at VR9's
/// top (0 V and +1 V) at PW 2 to 10 on the build's PW law, and the drawn normal's own level.
fn probe_pwm(ng: &Ngspice, root: &Path, b: &str) -> Result<(), String> {
    use ms20_lab::patches::{AudioLaw, Control};
    let (bb, _) = build(b)?;
    let mut rows = Vec::new();
    for m in [2.0, 4.0, 6.0, 8.0, 9.0, 10.0] {
        let f = Control::PulseWidth.electrical_with(m, AudioLaw::GenericTwoDecades, bb)?;
        let zero = r2::pwm_high_share(ng, root, bb, f, 0.0)?;
        let one = r2::pwm_high_share(ng, root, bb, f, 1.0)?;
        rows.push(
            json!({"mark": m, "fraction": f, "high_at_0v": zero, "high_at_1v": one,
            "points_per_volt": match (zero, one) { (Some(a), Some(b)) => Some(b - a), _ => None }}),
        );
    }
    print(&json!({"build": b, "rows": rows}))
}

/// The PW fraction where VCO 1's static pulse (the build's own normal, no cable) closes, by bisection
/// to 0.0005 between 0.6 (a pulse) and 1 (none on a build whose normal reaches the saw's top).
fn probe_pw_closing(ng: &Ngspice, root: &Path, b: &str) -> Result<(), String> {
    let (bb, _) = build(b)?;
    let has = |f: f64| -> Result<bool, String> {
        let (an, start) = r1::pulse_analysis(130.0, 12.0);
        match r1::pulse_duty(
            &r1::run(ng, &r1::pulse_deck(bb, false, f, 1.0)?, &an, root)?,
            false,
            start,
        ) {
            Ok(_) => Ok(true),
            Err(e) if e.starts_with("no pulse") || e == "too few pulse edges" => Ok(false),
            Err(e) => Err(e),
        }
    };
    let (mut lo, mut hi) = (0.6, 1.0);
    if has(hi)? {
        return print(&json!({"build": b, "closing_fraction": null, "pulse_at_1": true}));
    }
    while hi - lo > 0.0005 {
        let mid = 0.5 * (lo + hi);
        if has(mid)? {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    print(&json!({"build": b, "last_pulse": lo, "first_silent": hi}))
}

/// Every measured mark of one round-2 law on build `b`, the knob set by its dial mark through the
/// build's taper, against the measurement: the evidence the report's tables give.
fn verify(ng: &Ngspice, root: &Path, b: &str, law: &str) -> Result<(), String> {
    let (bb, trims) = build(b)?;
    let mut rows = Vec::new();
    let mut row = |mark: usize, measured: f64, circuit: f64, log: bool| {
        let residual = if log {
            circuit / measured - 1.0
        } else {
            circuit - measured
        };
        eprintln!("{law} mark {mark}: {circuit} against {measured} ({residual})");
        rows.push(
            json!({"mark": mark, "measured": measured, "circuit": circuit, "residual": residual}),
        );
    };
    let fm_mg = [
        (1, 16.4525),
        (2, 57.944),
        (4, 133.077),
        (6, 197.337),
        (8, 678.252),
        (10, 1322.54),
    ];
    let fm_eg = [
        (1, 18.1722),
        (2, 59.014),
        (4, 132.243),
        (6, 194.685),
        (8, 659.374),
        (10, 1310.02),
    ];
    let depth = |w: r1::Filter, d: r2::Depth| -> [(usize, f64); 5] {
        match (w, d) {
            (r1::Filter::LowPass, r2::Depth::Eg2) => [
                (2, 0.08621),
                (4, 0.18475),
                (6, 0.27471),
                (8, 1.05101),
                (10, 1.86972),
            ],
            (r1::Filter::LowPass, r2::Depth::Mg) => [
                (2, 0.07237),
                (4, 0.17059),
                (6, 0.25608),
                (8, 0.91907),
                (10, 1.75804),
            ],
            (r1::Filter::HighPass, r2::Depth::Eg2) => [
                (2, 0.08296),
                (4, 0.1817),
                (6, 0.27855),
                (8, 1.01531),
                (10, 1.84408),
            ],
            (r1::Filter::HighPass, r2::Depth::Mg) => [
                (2, 0.07921),
                (4, 0.17048),
                (6, 0.2507),
                (8, 0.92696),
                (10, 1.72824),
            ],
        }
    };
    match law {
        "fm-mg" | "fm-eg1" => {
            let (pot, table) = if law == "fm-mg" {
                (r2::FmPot::Mg, fm_mg)
            } else {
                (r2::FmPot::Eg1, fm_eg)
            };
            for (m, v) in table {
                row(m, v, r2::fm_at(ng, root, bb, pot, m as f64)?, true);
            }
        }
        "depth-lp-eg2" | "depth-lp-mg" | "depth-hp-eg2" | "depth-hp-mg" => {
            let w = if law.contains("-lp-") {
                r1::Filter::LowPass
            } else {
                r1::Filter::HighPass
            };
            let d = if law.ends_with("eg2") {
                r2::Depth::Eg2
            } else {
                r2::Depth::Mg
            };
            for (m, v) in depth(w, d) {
                row(
                    m,
                    v,
                    r2::filter_depth_at(ng, root, bb, &trims, w, d, m as f64)?,
                    true,
                );
            }
        }
        "pwm" => {
            // PWM IN's depth (points per volt) and its 0 V square at PW 2 to 10, then where the
            // pulse closes at PW 6, 8 and 10 on each side (round2-oscillators.md, PWM IN law).
            let mut out = Vec::new();
            for (m, slope, span) in r2::PWM_SLOPE {
                let (got, square) = r2::pwm_slope_at(ng, root, bb, m as f64, span)?;
                eprintln!("{law} PW {m}: {got} points per volt against {slope}, {square} % at 0 V");
                out.push(
                    json!({"mark": m, "measured_slope": slope, "circuit_slope": got,
                    "residual": got / slope - 1.0, "span_v": span, "high_at_0v": square}),
                );
            }
            for (m, pos, neg) in r2::PWM_SILENT {
                let p = r2::pwm_closing_at(ng, root, bb, m as f64, 6.0, 0.01)?;
                let n = r2::pwm_closing_at(ng, root, bb, m as f64, -6.0, 0.01)?;
                eprintln!("{law} PW {m}: closes at {p} and {n} V against {pos} and {neg}");
                out.push(json!({"mark": m, "measured_closing_v": [pos, neg],
                    "circuit_closing_v": [p, n]}));
            }
            return print(&json!({"law": law, "build": b, "rows": out}));
        }
        "pitch2" => {
            for m in (0..11).filter(|m| *m != 5) {
                row(
                    m,
                    PITCH2_CENTS[m],
                    r2::pitch2_at(ng, root, bb, m as f64)?,
                    false,
                );
            }
        }
        "cutoff-hp-rev2" => {
            for (m, v) in r2::SELF_HP_REV2.iter().enumerate() {
                let hz = r1::self_oscillation_at(
                    ng,
                    root,
                    bb,
                    &trims,
                    r1::Filter::HighPass,
                    m as f64,
                    *v,
                )?;
                row(m, *v, hz, true);
            }
        }
        "peak-rev2-lp" | "peak-rev2-hp" => {
            let (f, table) = if law == "peak-rev2-lp" {
                (r1::Filter::LowPass, r2::PEAK_LP_REV2_DB.to_vec())
            } else {
                (r1::Filter::HighPass, r2::PEAK_HP_REV2_DB.to_vec())
            };
            for (m, v) in table.iter().enumerate() {
                row(
                    m,
                    *v,
                    r2::peak_rev2_at(ng, root, bb, &trims, f, m as f64)?.1,
                    false,
                );
            }
        }
        "peak7-rev2-hp" => {
            // A cross-check outside the fit: REV 2's high-pass at PEAK 7 and CUTOFF 0 to 10
            // (`R2-SW-HPmm-pk7`, `peak.hz` and `peak.re_open_db`), read re the open take as the
            // bench reads it: (mark, Hz, dB).
            use ms20_lab::patches::{AudioLaw, Control};
            let table = [
                (0, 33.4, 14.59),
                (2, 62.1, 14.40),
                (4, 241.3, 14.39),
                (6, 1037.5, 14.62),
                (8, 5701.8, 14.75),
                (10, 15443.3, 14.91),
            ];
            let dial = |c: Control, m: f64| c.electrical_with(m, AudioLaw::GenericTwoDecades, bb);
            let mut out = Vec::new();
            for (m, hz, db) in table {
                let (f, got) = r2::peak_rev2(
                    ng,
                    root,
                    bb,
                    &trims,
                    r1::Filter::HighPass,
                    dial(Control::HpCutoff, m as f64)?,
                    dial(Control::HpPeak, 7.0)?,
                )?;
                eprintln!("{law} CUTOFF {m}: {got} dB at {f} Hz against {db} dB at {hz} Hz");
                out.push(json!({"cutoff": m, "measured_hz": hz, "measured_db": db,
                    "circuit_hz": f, "circuit_db": got, "residual_db": got - db,
                    "residual_cents": 1200.0 * (f / hz).log2()}));
            }
            return print(&json!({"law": law, "build": b, "rows": out}));
        }
        _ => return Err("unknown law".into()),
    }
    print(&json!({"law": law, "build": b, "rows": rows}))
}
