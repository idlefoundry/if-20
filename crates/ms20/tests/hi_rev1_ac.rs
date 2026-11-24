//! The REV 1 filters and VCA at HI against ngspice 47's small-signal analysis of the lab's
//! bench: each filter's resonance (or corner) at CUTOFF marks 0, 2, 4, 6, 8 and 10 and PEAK
//! 0, 7 and 10, and the VCA's gain law. The model's response is its own discrete-time
//! linearisation (`Rev1::small_signal`), so the trapezoidal rule's warping counts against it.
//! The four-times model (the higher quality) and HI at twice the rate each have their ceilings.
mod common;

use common::*;
use ms20::calibration::Calibration;
use ms20::hi::rev1::{self, Controls, Quality, Rev1, models_vca};
use ms20_circuit::Panel;
use ms20_circuit::controls::{AudioLaw, Control};
use plugin_kit_spice::Ngspice;

fn native() -> f64 {
    std::env::var("MS20_HI_NATIVE")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(192_000.0)
}

/// HI's rate on a 48 kHz host.
const HI: f64 = 48_000.0 * Quality::Hi.factor() as f64;

/// A rate's ceilings by (low-pass, mark, PEAK): the feature's cents, then its level's dB, and the
/// band's largest difference, dB. Mark 10's features are not held.
struct Ceilings(fn(bool, f64, f64) -> (f64, f64, f64));

fn db(c: (f64, f64)) -> f64 {
    20.0 * c.0.hypot(c.1).log10()
}

/// ngspice's AC response of `vector` (or, as `a/b`, of one vector over another) from the
/// high-pass input over `sweep`, as (Hz, dB), with
/// the shared rail (C25's node) held at `rail` volts: the model's linearisation holds it still
/// (its stepping does not), and its motion moves a 50 Hz peak half a cent.
fn ac(
    ng: &Ngspice,
    cal: Calibration,
    panel: &Panel,
    rail: f64,
    sweep: &str,
    vectors: &[&str],
) -> Vec<Vec<(f64, f64)>> {
    let saves: Vec<&str> = vectors.iter().flat_map(|v| v.split('/')).collect();
    let deck = deck(cal, panel, "DC 0 AC 1", "", &saves);
    let (r110, c25) = (
        "r_hp_r110 vn filter_negative 4.7e2 $ R110",
        "c_hp_c25 0 filter_negative 2.2e-4 $ C25",
    );
    assert!(
        deck.contains(r110) && deck.contains(c25),
        "the rail's parts changed"
    );
    let deck = deck
        .replace(
            r110,
            &format!("v_rail_held filter_negative 0 DC {rail:.12e}"),
        )
        .replace(c25, "");
    // One AC run at a time in this process: the four-times and HI tests run the same decks, and
    // two simulations of one deck at once write the same cache entry (`power::run_cached`) and
    // one reads the other's half-written plot.
    static AC: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let plots = {
        let _one = AC.lock().unwrap_or_else(|e| e.into_inner());
        ms20_lab::power::run_cached(ng, &deck, &[sweep], &cache()).expect("ngspice AC")
    };
    let f = plots[0].get("frequency").expect("frequency").to_vec();
    vectors
        .iter()
        .map(|v| {
            let get = |v: &str| {
                let c = plots[0].complex_vec(v).unwrap_or_else(|| panic!("no {v}"));
                assert_eq!(c.len(), f.len());
                c.to_vec()
            };
            let c: Vec<(f64, f64)> = match v.split_once('/') {
                None => get(v),
                Some((a, b)) => get(a)
                    .iter()
                    .zip(get(b))
                    .map(|(a, b)| {
                        let d = b.0 * b.0 + b.1 * b.1;
                        ((a.0 * b.0 + a.1 * b.1) / d, (a.1 * b.0 - a.0 * b.1) / d)
                    })
                    .collect(),
            };
            f.iter().zip(c).map(|(&f, c)| (f, db(c))).collect()
        })
        .collect()
}

#[derive(Debug, Clone, Copy)]
enum Feature {
    /// A resonant peak (Hz, dB).
    Peak(f64, f64),
    /// No peak: the -3 dB corner, and the largest level.
    Corner(f64, f64),
    None,
}

/// The feature of a sampled response (Hz, dB) between 20 Hz and 20 kHz, by the model's own
/// rule (`rev1::feature`): a peak refined by a parabola in log frequency, or the -3 dB corner by
/// linear interpolation.
fn feature(all: &[(f64, f64)], low_pass: bool) -> Feature {
    let c: Vec<(f64, f64)> = all
        .iter()
        .copied()
        .filter(|(f, _)| (20.0..=20_000.0).contains(f))
        .collect();
    let levels: Vec<f64> = c.iter().map(|x| x.1).collect();
    let top = levels.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    match rev1::feature(&levels, low_pass) {
        rev1::Feature::Peak(i) => {
            let (x0, x1, x2) = (c[i - 1].0.ln(), c[i].0.ln(), c[i + 1].0.ln());
            let (y0, y1, y2) = (c[i - 1].1, c[i].1, c[i + 1].1);
            let d = (x0 - x1) * (x0 - x2) * (x1 - x2);
            let a = (x2 * (y1 - y0) + x1 * (y0 - y2) + x0 * (y2 - y1)) / d;
            let b = (x2 * x2 * (y0 - y1) + x1 * x1 * (y2 - y0) + x0 * x0 * (y1 - y2)) / d;
            let cc =
                (x1 * x2 * (x1 - x2) * y0 + x2 * x0 * (x2 - x0) * y1 + x0 * x1 * (x0 - x1) * y2)
                    / d;
            let x = -b / (2.0 * a);
            Feature::Peak(x.exp(), a * x * x + b * x + cc)
        }
        rev1::Feature::Corner(i) => {
            let (a, b) = (c[i], c[i + 1]);
            let target = top - 3.0;
            let t = (target - a.1) / (b.1 - a.1);
            Feature::Corner((a.0.ln() + t * (b.0.ln() - a.0.ln())).exp(), top)
        }
        rev1::Feature::None => Feature::None,
    }
}

/// The -3 dB corner of a sampled response from its largest level in the band, falling away
/// from the passband, whatever its peak.
fn corner(all: &[(f64, f64)], low_pass: bool) -> Feature {
    let c: Vec<(f64, f64)> = all
        .iter()
        .copied()
        .filter(|(f, _)| (20.0..=20_000.0).contains(f))
        .collect();
    let (imax, top) = c
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.1.total_cmp(&b.1.1))
        .map(|(i, x)| (i, x.1))
        .expect("band");
    let target = top - 3.0;
    let idx: Vec<usize> = if low_pass {
        (imax..c.len() - 1).collect()
    } else {
        (1..=imax).rev().map(|i| i - 1).collect()
    };
    for i in idx {
        let (a, b) = (c[i], c[i + 1]);
        if (a.1 - target) * (b.1 - target) <= 0.0 {
            let t = (target - a.1) / (b.1 - a.1);
            return Feature::Corner((a.0.ln() + t * (b.0.ln() - a.0.ln())).exp(), top);
        }
    }
    Feature::None
}

#[test]
fn resonance_at_every_cutoff_and_peak_mark_matches_ngspice() {
    // Ceilings a little above the figures found (docs/realtime/fidelity.md): marks 0 to 8, every
    // in-band feature; mark 10's resonances lie above the band and the prewarping, and only its
    // band is held. At PEAK 10 a filter oscillates by itself and is prewarped at its
    // oscillation, not its small-signal feature: mark 8's corner then lies 3.3 cents (low-pass)
    // and 1.4 (high-pass) from ngspice's.
    resonance(OLD, false, native(), NATIVE_CEILINGS);
}

const NATIVE_CEILINGS: Ceilings = Ceilings(|lp, m, pk| {
    let cents = if pk > 0.9 && m > 0.7 { 3.5 } else { 0.6 };
    let band = if m > 0.9 {
        0.4
    } else if lp {
        0.7
    } else {
        0.18
    };
    (cents, 0.007, band)
});

const HI_CEILINGS: Ceilings = Ceilings(|lp, m, pk| {
    let cents = if pk > 0.9 && m > 0.7 { 16.0 } else { 0.6 };
    let band = if m > 0.9 {
        2.2
    } else if lp {
        3.0
    } else {
        0.75
    };
    (cents, 0.007, band)
});

/// The same on the 2026-11-23 calibration, at its own CUTOFF marks 0, 2, 4, 6, 8 and 10 and PEAK
/// marks 0, 7 and 10 through its measured laws (the drawn build's marks are its fractions); the
/// low-pass at LP OUT solved with the KLM-307's VCA, which loads it. 2026-11-06's ceilings but
/// one, which is not the low-pass's: the high-pass's mark 8
/// (fraction 0.808, against 0.8) at PEAK 7 (0.526) puts its band near 20 kHz 0.210 dB (four
/// times) and 0.906 dB (HI) from ngspice's, where the same high-pass at 2026-11-06's fractions
/// keeps 0.127 and 0.525: the trapezoidal rule's warping at a higher resonance, not the build.
const NEW_NATIVE_CEILINGS: Ceilings = Ceilings(|lp, m, pk| {
    let (cents, db, band) = (NATIVE_CEILINGS.0)(lp, m, pk);
    if lp {
        (cents, db, band)
    } else if m < 0.9 {
        (cents, db, band.max(0.23))
    } else {
        (cents, db, band)
    }
});

const NEW_HI_CEILINGS: Ceilings = Ceilings(|lp, m, pk| {
    let (cents, db, band) = (HI_CEILINGS.0)(lp, m, pk);
    if lp {
        (cents, db, band)
    } else if m < 0.9 {
        (cents, db, band.max(0.95))
    } else {
        (cents, db, band)
    }
});

#[test]
fn ref23_resonance_at_every_cutoff_and_peak_mark_matches_ngspice() {
    resonance(NEW, true, native(), NEW_NATIVE_CEILINGS);
}

#[test]
fn ref23_hi_resonance_at_every_cutoff_and_peak_mark_matches_ngspice() {
    resonance(NEW, true, HI, NEW_HI_CEILINGS);
}

#[test]
fn hi_resonance_at_every_cutoff_and_peak_mark_matches_ngspice() {
    // HI's, a little above its figures: features within 0.52 cent and 0.005 dB but at mark 8
    // PEAK 10 (14.3 cents low-pass, 7.0 high-pass); the band near 20 kHz, warped at twice the
    // rate, up to 2.9 dB low-pass (mark 8), 0.72 high-pass and 2.1 at mark 10.
    resonance(OLD, false, HI, HI_CEILINGS);
}

/// Each filter's resonance or corner at CUTOFF and PEAK marks (`by_marks`: through `cal`'s
/// tapers; otherwise the marks are the electrical fractions, as the drawn tapers give).
fn resonance(cal: Calibration, by_marks: bool, rate: f64, ceilings: Ceilings) {
    let Some(ng) = ngspice() else { return };
    let marks = [0.0, 0.2, 0.4, 0.6, 0.8, 1.0];
    let peaks = [0.0, 0.7, 1.0];
    let mut cases = Vec::new();
    for lp in [false, true] {
        for &m in &marks {
            for &pk in &peaks {
                cases.push((lp, m, pk));
            }
        }
    }
    let failed = std::sync::Mutex::new(Vec::new());
    let ceilings = &ceilings;
    let results: Vec<String> = std::thread::scope(|s| {
        let handles: Vec<_> = cases
            .chunks(cases.len().div_ceil(4))
            .map(|chunk| {
                let (ng, failed) = (&ng, &failed);
                s.spawn(move || {
                    let mut out = Vec::new();
                    for &(lp, m, pk) in chunk {
                        let mut p = Panel::default();
                        // The electrical fraction at a mark (0 to 1 here, a tenth of the dial).
                        let at = |c: Control, mark: f64| {
                            if by_marks {
                                c.electrical_with(10.0 * mark, AudioLaw::GenericTwoDecades, cal.build)
                                    .expect("dial")
                            } else {
                                mark
                            }
                        };
                        if lp {
                            (p.high_pass.cutoff, p.high_pass.peak) = (0.0, 0.0);
                            (p.low_pass.cutoff, p.low_pass.peak) =
                                (at(Control::LpCutoff, m), at(Control::LpPeak, pk));
                        } else {
                            (p.high_pass.cutoff, p.high_pass.peak) =
                                (at(Control::HpCutoff, m), at(Control::HpPeak, pk));
                        }
                        p.volume = 1.0;
                        // Each filter's own response: the low-pass's from its input.
                        let v = if lp { "v(lp_out)/v(hp_out)" } else { "v(hp_out)" };
                        // Linearised where it starts, at the circuit's operating point (at PEAK 10 a
                        // filter may oscillate away from it once stepped).
                        let mut model = Rev1::on(cal, rate, None, &p, Controls::default(), true, 0.0, options()).expect("model");
                        let rail = model.fneg;
                        let coarse = ac(ng, cal, &p, rail, "ac dec 400 5 60000", &[v]).remove(0);
                        let own = |m: &mut Rev1, f: f64| {
                            let r = m.small_signal(f);
                            if lp {
                                let (a, b) = (r[1], r[0]);
                                let d = b.0 * b.0 + b.1 * b.1;
                                ((a.0 * b.0 + a.1 * b.1) / d, (a.1 * b.0 - a.0 * b.1) / d)
                            } else {
                                r[0]
                            }
                        };
                        let f_ng = feature(&coarse, lp);
                        // ngspice refined: a fine linear sweep about the feature.
                        let f_ng = match f_ng {
                            Feature::Peak(f, _) | Feature::Corner(f, _) if f.is_finite() => {
                                let fine = ac(ng, cal, &p, rail, &format!("ac lin 401 {} {}", f * 0.98, f * 1.02), &[v]).remove(0);
                                match (f_ng, feature(&fine, lp)) {
                                    (Feature::Peak(..), Feature::Peak(f, l)) => Feature::Peak(f, l),
                                    _ => f_ng,
                                }
                            }
                            _ => f_ng,
                        };
                        let curve: Vec<(f64, f64)> = coarse
                            .iter()
                            .map(|&(f, _)| (f, db(own(&mut model, f))))
                            .collect();
                        // The model's feature of the kind ngspice's is (near a rule's edge the
                        // two may classify differently).
                        let f_m = match f_ng {
                            Feature::Peak(..) => {
                                let band: Vec<&(f64, f64)> = curve
                                    .iter()
                                    .filter(|(f, _)| (20.0..=20_000.0).contains(f))
                                    .collect();
                                let f = band
                                    .iter()
                                    .max_by(|a, b| a.1.total_cmp(&b.1))
                                    .expect("band")
                                    .0;
                                // The model's peak by golden section in log frequency.
                                let mut g = |x: f64| -db(own(&mut model, x.exp()));
                                let (mut a, mut b) = ((f * 0.98).ln(), (f * 1.02).ln());
                                let r = 0.618_033_988_749_894_9;
                                for _ in 0..60 {
                                    let (c, d) = (b - r * (b - a), a + r * (b - a));
                                    if g(c) < g(d) { b = d } else { a = c }
                                }
                                let x = 0.5 * (a + b);
                                Feature::Peak(x.exp(), -g(x))
                            }
                            Feature::Corner(..) => match feature(&curve, lp) {
                                c @ Feature::Corner(..) => c,
                                _ => corner(&curve, lp),
                            },
                            Feature::None => Feature::None,
                        };
                        // In the band the filter passes (within 20 dB of its largest level).
                        let top = coarse
                            .iter()
                            .filter(|(f, _)| (20.0..=20_000.0).contains(f))
                            .map(|c| c.1)
                            .fold(f64::NEG_INFINITY, f64::max);
                        let (worst_db_in_band, at) = coarse
                            .iter()
                            .filter(|(f, d)| (20.0..=20_000.0).contains(f) && *d > top - 20.0)
                            .map(|&(f, d)| ((db(own(&mut model, f)) - d).abs(), f))
                            .fold((0.0, 0.0), |a, b| if b.0 > a.0 { b } else { a });
                        let worst = format!("{worst_db_in_band:.3} at {at:.0} Hz");
                        let (fc, fp) = if lp {
                            (p.low_pass.cutoff, p.low_pass.peak)
                        } else {
                            (p.high_pass.cutoff, p.high_pass.peak)
                        };
                        let worst = format!("{worst} | {fc:.5}, {fp:.5}");
                        let largest = worst_db_in_band;
                        let (cents_max, db_max, band_max) = (ceilings.0)(lp, m, pk);
                        let feature_ok = match (f_m, f_ng) {
                            (Feature::Peak(fm, lm), Feature::Peak(fg, lg))
                            | (Feature::Corner(fm, lm), Feature::Corner(fg, lg)) => {
                                m > 0.9
                                    || (1200.0 * (fm / fg).log2()).abs() <= cents_max
                                        && (lm - lg).abs() <= db_max
                            }
                            (Feature::None, Feature::None) => true,
                            _ => false,
                        };
                        let band_ok = largest <= band_max;
                        if !feature_ok || !band_ok {
                            failed.lock().expect("lock").push((lp, m, pk));
                        }
                        let row = match (f_m, f_ng) {
                            (Feature::Peak(fm, lm), Feature::Peak(fg, lg)) => format!(
                                "| {} | {:.0} | {:.0} | peak | {fg:.2} | {:+.3} | {:+.3} | {worst} |",
                                if lp { "LP" } else { "HP" }, m * 10.0, pk * 10.0,
                                1200.0 * (fm / fg).log2(), lm - lg
                            ),
                            (Feature::Corner(fm, lm), Feature::Corner(fg, lg)) => format!(
                                "| {} | {:.0} | {:.0} | corner | {fg:.2} | {:+.3} | {:+.3} | {worst} |",
                                if lp { "LP" } else { "HP" }, m * 10.0, pk * 10.0,
                                1200.0 * (fm / fg).log2(), lm - lg
                            ),
                            (a, b) => format!("| {} | {:.0} | {:.0} | differ: {a:?} {b:?} | | | | {worst} |", if lp { "LP" } else { "HP" }, m * 10.0, pk * 10.0),
                        };
                        assert_eq!(model.total().capped, 0);
                        out.push(row);
                    }
                    out
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|h| h.join().expect("chunk"))
            .collect()
    });
    eprintln!(
        "{} {rate} Hz\n| Filter | CUTOFF | PEAK | Feature | ngspice Hz | cents | dB | largest dB, 20 Hz to 20 kHz | fractions |",
        if cal == NEW {
            "2026-11-23"
        } else {
            "2026-11-06"
        }
    );
    for r in &results {
        eprintln!("{r}");
    }
    let failed = failed.into_inner().expect("lock");
    assert!(failed.is_empty(), "beyond their ceilings: {failed:?}");
}

#[test]
fn small_signal_matches_a_small_sine() {
    small_signal(OLD, 192_000.0);
}

#[test]
fn hi_small_signal_matches_a_small_sine() {
    small_signal(OLD, HI);
}

/// The same on the 2026-11-23 calibration (HP OUT, LP OUT and SIGNAL OUT through the joined
/// block).
#[test]
fn ref23_small_signal_matches_a_small_sine() {
    small_signal(NEW, 192_000.0);
}

#[test]
fn ref23_hi_small_signal_matches_a_small_sine() {
    small_signal(NEW, HI);
}

fn small_signal(cal: Calibration, rate: f64) {
    let mut p = Panel::default();
    (p.low_pass.cutoff, p.low_pass.peak) = (0.6, 0.7);
    p.volume = 1.0;
    let mut m = Rev1::on(
        cal,
        rate,
        None,
        &p,
        Controls::default(),
        true,
        0.0,
        options(),
    )
    .expect("model");
    for _ in 0..64 {
        m.step(0.0);
    }
    // 1250 Hz: the last 0.1 s holds 125 whole cycles.
    let f = 1250.0;
    let want = m.small_signal(f);
    let amp = 1e-5;
    let n = (0.5 * rate) as usize;
    let mut rows = Vec::new();
    for i in 0..n {
        let t = i as f64 / rate;
        let y = m.step(amp * (std::f64::consts::TAU * f * t).sin());
        if i >= n - (0.1 * rate) as usize {
            rows.push((t, y));
        }
    }
    // A sine, a cosine, a constant and a slope fitted by least squares to each output.
    for k in 0..if models_vca(&cal) { 3 } else { 2 } {
        let mut ata = [[0.0; 4]; 4];
        let mut atb = [0.0; 4];
        let t0 = rows[0].0;
        for (t, y) in &rows {
            let (s, c) = (std::f64::consts::TAU * f * t).sin_cos();
            let b = [s, c, 1.0, t - t0];
            for i in 0..4 {
                for j in 0..4 {
                    ata[i][j] += b[i] * b[j];
                }
                atb[i] += b[i] * y[k];
            }
        }
        let m4 = plugin_kit_circuit::la::Mat {
            rows: 4,
            cols: 4,
            a: ata.iter().flatten().copied().collect(),
        };
        let x = plugin_kit_circuit::la::Lu::new(&m4).solve(&atb);
        let measured = x[0].hypot(x[1]) / amp;
        let model = want[k].0.hypot(want[k].1);
        let rel = (measured / model - 1.0).abs();
        eprintln!("output {k}: stepped {measured:.6e}, linearised {model:.6e} ({rel:.2e})");
        assert!(rel < 1e-4, "output {k}: {measured} against {model}");
    }
}

/// The VCA's small-signal gain from LP OUT to SIGNAL OUT at 1 kHz against EG2's voltage at
/// eg2_vca, against ngspice's AC analysis at each voltage's operating point.
#[test]
fn vca_law_matches_ngspice() {
    if let Some((worst, _)) = vca_law(OLD, &OLD_VOLTS, native()) {
        assert!(worst < 2e-4, "{worst}");
    }
}

#[test]
fn hi_vca_law_matches_ngspice() {
    // Found 9.7e-5 dB.
    if let Some((worst, _)) = vca_law(OLD, &OLD_VOLTS, HI) {
        assert!(worst < 1.2e-4, "{worst}");
    }
}

/// The early VCA's law's voltages.
const OLD_VOLTS: [f64; 9] = [0.5, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 8.0, 10.0];
/// The KLM-307 VCA's: EG2 from 0 to 5 V, below 1.5 V included (the measured sustain marks' 0.28,
/// 0.84 and 1.44 V among them), and its 5.07 V top at SUSTAIN 10.
const NEW_VOLTS: [f64; 14] = [
    0.0, 0.28, 0.5, 0.84, 1.0, 1.2, 1.44, 1.96, 2.46, 2.95, 3.51, 4.08, 4.72, 5.07,
];

/// The KLM-307's VCA, solved with the low-pass, on 2026-11-23: its gain from LP OUT to SIGNAL OUT
/// against EG2 (0 to 5 V) at 1 kHz against ngspice's AC analysis at each operating point. Found
/// 1.3e-4 dB above 0 V (at 0.28 V) and 1.5e-3 dB at the gate-off level, 0 V (-119.9 dB).
#[test]
fn ref23_vca_law_matches_ngspice() {
    if let Some((worst, off)) = vca_law(NEW, &NEW_VOLTS, native()) {
        assert!(worst < 1.6e-4 && off < 1.8e-3, "{worst} {off}");
    }
}

/// HI's: found 5.3e-4 dB above 0 V and 6.0e-3 dB at 0 V, the trapezoidal rule's warping of the
/// VCA's network at twice the rate.
#[test]
fn ref23_hi_vca_law_matches_ngspice() {
    if let Some((worst, off)) = vca_law(NEW, &NEW_VOLTS, HI) {
        assert!(worst < 6e-4 && off < 7e-3, "{worst} {off}");
    }
}

/// The largest difference, dB: above 0 V, and at 0 V (the gate-off level, 0 where `volts` leaves
/// it out).
fn vca_law(cal: Calibration, volts: &[f64], rate: f64) -> Option<(f64, f64)> {
    let ng = ngspice()?;
    let p = Panel::default();
    let rows: Vec<(f64, f64, f64)> = std::thread::scope(|s| {
        let hs: Vec<_> = volts
            .iter()
            .map(|&v| {
                let (ng, p) = (&ng, &p);
                s.spawn(move || {
                    let base = deck(cal, p, "DC 0 AC 1", "", &["v(lp_out)", "v(signal_output)"]);
                    let fixture = "v_fixture_vca_envelope eg2_vca 0 5";
                    assert_eq!(base.matches(fixture).count(), 1);
                    let deck =
                        base.replace(fixture, &format!("v_fixture_vca_envelope eg2_vca 0 {v}"));
                    let plots =
                        ms20_lab::power::run_cached(ng, &deck, &["ac lin 1 1000 1000"], &cache())
                            .expect("ngspice AC");
                    let get = |n: &str| plots[0].complex_vec(n).expect("vector")[0];
                    let (a, b) = (get("v(signal_output)"), get("v(lp_out)"));
                    let ng_db = db(a) - db(b);
                    let controls = Controls {
                        eg2_vca: v,
                        ..Controls::default()
                    };
                    let mut m = Rev1::on(cal, rate, None, p, controls, true, 0.0, options())
                        .expect("model");
                    let r = m.small_signal(1000.0);
                    assert!(r.iter().all(|c| c.0.is_finite() && c.1.is_finite()));
                    (v, ng_db, db(r[2]) - db(r[1]))
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().expect("case")).collect()
    });
    assert_eq!(rows.len(), volts.len());
    let (mut worst, mut off) = (0.0f64, 0.0f64);
    for (v, g, m) in &rows {
        eprintln!("| {v} | {g:.4} | {m:.4} | {:+.6} |", m - g);
        assert!(g.is_finite() && m.is_finite(), "{v} V: {g} {m}");
        if *v > 0.0 {
            worst = worst.max((m - g).abs());
        } else {
            off = off.max((m - g).abs());
        }
    }
    eprintln!(
        "{} VCA law at {rate} Hz: largest difference {worst:.6} dB above 0 V, {off:.6} dB at 0 V",
        if cal == NEW {
            "2026-11-23"
        } else {
            "2026-11-06"
        }
    );
    Some((worst, off))
}

/// The KLM-307's VCA's response from LP OUT to SIGNAL OUT, 10 Hz to 20 kHz (ten points a
/// decade), at EG2 1.44 V and 5.07 V, against ngspice's AC analysis: the largest differences in
/// level (dB) and phase (degrees), to 8 kHz and to 20 kHz. Above about 5 kHz the difference is
/// the trapezoidal rule's warping of the VCA's roll-off (it grows as the frequency squared, and
/// four times as fast at twice the rate as at four times); the VCA's capacitors are not
/// prewarped, since its low-frequency corners would move instead.
fn vca_response(rate: f64) -> Option<[f64; 4]> {
    let ng = ngspice()?;
    let p = Panel::default();
    let rows: Vec<[f64; 4]> = std::thread::scope(|s| {
        let hs: Vec<_> = [1.44, 5.07]
            .iter()
            .map(|&v| {
                let (ng, p) = (&ng, &p);
                s.spawn(move || {
                    let base = deck(NEW, p, "DC 0 AC 1", "", &["v(lp_out)", "v(signal_output)"]);
                    let fixture = "v_fixture_vca_envelope eg2_vca 0 5";
                    assert_eq!(base.matches(fixture).count(), 1);
                    let deck =
                        base.replace(fixture, &format!("v_fixture_vca_envelope eg2_vca 0 {v}"));
                    let plots =
                        ms20_lab::power::run_cached(ng, &deck, &["ac dec 10 10 20000"], &cache())
                            .expect("ngspice AC");
                    let hz: Vec<f64> = plots[0]
                        .complex_vec("frequency")
                        .expect("frequency")
                        .iter()
                        .map(|c| c.0)
                        .collect();
                    let a = plots[0].complex_vec("v(signal_output)").expect("vector");
                    let b = plots[0].complex_vec("v(lp_out)").expect("vector");
                    assert!(hz.len() >= 33 && a.len() == hz.len() && b.len() == hz.len());
                    let controls = Controls {
                        eg2_vca: v,
                        ..Controls::default()
                    };
                    let mut m = Rev1::on(NEW, rate, None, p, controls, true, 0.0, options())
                        .expect("model");
                    let ratio = |x: (f64, f64), y: (f64, f64)| {
                        let d = y.0 * y.0 + y.1 * y.1;
                        ((x.0 * y.0 + x.1 * y.1) / d, (x.1 * y.0 - x.0 * y.1) / d)
                    };
                    let mut w = [0.0f64; 4];
                    for (i, &f) in hz.iter().enumerate() {
                        let g = ratio(a[i], b[i]);
                        let r = m.small_signal(f);
                        let h = ratio(r[2], r[1]);
                        let dd = db(h) - db(g);
                        let dp = ((h.1.atan2(h.0) - g.1.atan2(g.0) + 3.0 * std::f64::consts::PI)
                            % std::f64::consts::TAU
                            - std::f64::consts::PI)
                            .to_degrees();
                        assert!(dd.is_finite() && dp.is_finite(), "{v} V at {f} Hz");
                        if std::env::var_os("MS20_HI_DETAIL").is_some() {
                            eprintln!("  {v} V {f:.1} Hz: {:+.4} dB, {dd:+.5} dB, {dp:+.4} deg", db(g));
                        }
                        if f <= 8_000.0 {
                            w[0] = w[0].max(dd.abs());
                            w[1] = w[1].max(dp.abs());
                        }
                        w[2] = w[2].max(dd.abs());
                        w[3] = w[3].max(dp.abs());
                    }
                    eprintln!(
                        "2026-11-23 VCA response at {rate} Hz, EG2 {v} V: within {:.5} dB and {:.4} degrees to 8 kHz, {:.5} dB and {:.4} degrees to 20 kHz",
                        w[0], w[1], w[2], w[3]
                    );
                    w
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().expect("case")).collect()
    });
    assert_eq!(rows.len(), 2);
    Some(std::array::from_fn(|k| {
        rows.iter().map(|r| r[k]).fold(0.0, f64::max)
    }))
}

/// Found 0.0037 dB and 0.080 degrees to 8 kHz (within the brief's 0.01 dB and 0.1 degree),
/// 0.109 dB and 0.98 degrees at 20 kHz.
#[test]
fn ref23_vca_response_matches_ngspice() {
    if let Some(w) = vca_response(native()) {
        assert!(
            w[0] < 0.0045 && w[1] < 0.095 && w[2] < 0.12 && w[3] < 1.1,
            "{w:?}"
        );
    }
}

/// HI's: found 0.0154 dB and 0.325 degrees to 8 kHz, 0.514 dB and 4.33 degrees at 20 kHz.
#[test]
fn ref23_hi_vca_response_matches_ngspice() {
    if let Some(w) = vca_response(HI) {
        assert!(
            w[0] < 0.017 && w[1] < 0.36 && w[2] < 0.56 && w[3] < 4.7,
            "{w:?}"
        );
    }
}
