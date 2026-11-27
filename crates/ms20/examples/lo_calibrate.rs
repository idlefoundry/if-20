//! Fits LO's filter tables (`ms20::lo::cal`) to HI on `Calibration::REFERENCE_2026_11_23`:
//! the cutoff laws (the resonant peak's frequency at PEAK 0.7 against the control voltage),
//! PEAK (the gain at the resonance relative to the open path, below self-oscillation; the
//! oscillation's level above it) and the clippers' levels. Prints the fitted constants and the
//! residuals. `MODE` = `law`, `peak`, `osc` or `check` (default: all).
#![allow(
    clippy::unwrap_used,
    clippy::needless_range_loop,
    clippy::field_reassign_with_default,
    clippy::too_many_arguments
)]
use ms20::calibration::Calibration;
use ms20::hi::{rev1, rev2};
use ms20::lo::{
    cal::{self, RevParams},
    filter::{ControlLaw, LoFilter, Revision},
};
use ms20_circuit::{Panel, circuit::Filters};

const RATE: f64 = 48_000.0;

trait Path {
    fn run(&mut self, x: f64) -> f64;
    fn pots(&mut self, p: &Panel);
    fn law(&self) -> ControlLaw;
}

struct Hi1(rev1::Path, rev1::Controls);
struct Hi2(rev2::Path, rev1::Controls);

impl Path for Hi1 {
    fn run(&mut self, x: f64) -> f64 {
        self.0.process(x)
    }
    fn pots(&mut self, p: &Panel) {
        self.0.set_panel_realtime(p).unwrap();
        self.0.set_controls(self.1).unwrap();
    }
    fn law(&self) -> ControlLaw {
        self.0.model.fc_coefficients()
    }
}
impl Path for Hi2 {
    fn run(&mut self, x: f64) -> f64 {
        self.0.process(x)
    }
    fn pots(&mut self, p: &Panel) {
        self.0.set_panel_realtime(p).unwrap();
        self.0.set_controls(self.1).unwrap();
    }
    fn law(&self) -> ControlLaw {
        let t = self.0.model.thevenins();
        [
            [t[0].v0, t[0].k_eg, t[0].k_mg],
            [t[1].v0, t[1].k_eg, t[1].k_mg],
        ]
    }
}

struct Lo<'a> {
    f: LoFilter,
    hi: &'a mut dyn Path,
    c: rev1::Controls,
    raw: Option<[f64; 2]>,
}
impl Path for Lo<'_> {
    fn run(&mut self, x: f64) -> f64 {
        self.f.process(
            x,
            self.c.eg2_vcf,
            self.c.eg2_vcf,
            self.c.to_vcf,
            self.c.eg2_vca,
        )
    }
    fn pots(&mut self, p: &Panel) {
        self.hi.pots(p);
        self.f
            .set_pots(p.high_pass.peak, p.low_pass.peak, p.volume, self.hi.law());
        if let Some([a, b]) = self.raw {
            self.f.set_peak_raw(a, b);
        }
        self.f.clear();
    }
    fn law(&self) -> ControlLaw {
        self.hi.law()
    }
}

fn base() -> Panel {
    let mut p = Panel::default();
    p.high_pass.cutoff = 0.0;
    p.high_pass.peak = 0.0;
    p.low_pass.cutoff = 1.0;
    p.low_pass.peak = 0.0;
    p.volume = 1.0;
    p
}

fn panel(k: usize, cutoff: f64, peak: f64) -> Panel {
    let mut p = base();
    if k == 0 {
        p.high_pass.cutoff = cutoff;
        p.high_pass.peak = peak;
    } else {
        p.low_pass.cutoff = cutoff;
        p.low_pass.peak = peak;
    }
    p
}

fn impulse(p: &mut dyn Path, settle: usize) -> Vec<f64> {
    let mut dc = 0.0;
    for _ in 0..settle {
        dc = p.run(0.0);
    }
    let amp = 0.02;
    (0..16_384)
        .map(|k| (p.run(if k == 0 { amp } else { 0.0 }) - dc) / amp)
        .collect()
}

fn mag(y: &[f64], hz: f64) -> f64 {
    let w = std::f64::consts::TAU * hz / RATE;
    let (mut re, mut im) = (0.0, 0.0);
    let (c, s) = (w.cos(), w.sin());
    let (mut cr, mut ci) = (1.0, 0.0);
    for &v in y {
        re += v * cr;
        im -= v * ci;
        let t = cr * c - ci * s;
        ci = cr * s + ci * c;
        cr = t;
    }
    (re * re + im * im).sqrt()
}

fn peak_freq(y: &[f64]) -> f64 {
    let mut fs = Vec::new();
    let mut f = 30.0;
    while f < 21_000.0 {
        fs.push(f);
        f *= 1.02;
    }
    let g: Vec<f64> = fs.iter().map(|&f| mag(y, f)).collect();
    let mut i = 0;
    for n in 0..g.len() {
        if g[n] > g[i] {
            i = n;
        }
    }
    if i == 0 || i + 1 == g.len() {
        return fs[i];
    }
    let (a, b, c) = (g[i - 1].ln(), g[i].ln(), g[i + 1].ln());
    fs[i] * 1.02f64.powf(0.5 * (a - c) / (a - 2.0 * b + c))
}

fn selfosc(p: &mut dyn Path) -> f64 {
    selfosc_f(p).0
}

/// The free output after a kick: (rms, frequency by zero crossings).
fn selfosc_f(p: &mut dyn Path) -> (f64, f64) {
    for k in 0..48_000 {
        p.run(if k < 4 { 0.5 } else { 0.0 });
    }
    let y: Vec<f64> = (0..9600).map(|_| p.run(0.0)).collect();
    let m = y.iter().sum::<f64>() / y.len() as f64;
    let rms = (y.iter().map(|v| (v - m) * (v - m)).sum::<f64>() / y.len() as f64).sqrt();
    let (mut n, mut first, mut last) = (0usize, 0.0, 0.0);
    for k in 1..y.len() {
        let (a, b) = (y[k - 1] - m, y[k] - m);
        if a < 0.0 && b >= 0.0 {
            let t = (k - 1) as f64 + a / (a - b);
            if n == 0 {
                first = t;
            }
            last = t;
            n += 1;
        }
    }
    (
        rms,
        if n > 2 {
            (n - 1) as f64 * RATE / (last - first)
        } else {
            0.0
        },
    )
}

/// Least-squares cubic through (u, y).
fn cubic(pts: &[(f64, f64)]) -> [f64; 4] {
    let mut a = [[0.0; 5]; 4];
    for &(u, y) in pts {
        let p = [1.0, u, u * u, u * u * u];
        for i in 0..4 {
            for j in 0..4 {
                a[i][j] += p[i] * p[j];
            }
            a[i][4] += p[i] * y;
        }
    }
    for i in 0..4 {
        let piv = a[i][i];
        for j in i..5 {
            a[i][j] /= piv;
        }
        for r in 0..4 {
            if r != i {
                let f = a[r][i];
                for j in i..5 {
                    a[r][j] -= f * a[i][j];
                }
            }
        }
    }
    [a[0][4], a[1][4], a[2][4], a[3][4]]
}

fn main() -> Result<(), String> {
    let cal = Calibration::REFERENCE_2026_11_23;
    let mode = std::env::var("MODE").unwrap_or_default();
    let all = mode.is_empty();
    let c_on = rev1::Controls {
        eg2_vcf: 0.0,
        to_vcf: 0.0,
        eg2_vca: 5.07,
    };
    let b = base();
    let mut h1 = rev1::Path::on(
        cal,
        rev1::Read::SignalOut,
        RATE,
        rev1::Rate::Hi,
        &b,
        c_on,
        rev1::Options::DEFAULT,
    )?;
    h1.enable_realtime_pots(&b)?;
    let mut h2 = rev2::Path::on(
        cal.with_filters(Filters::Klm307),
        rev1::Read::SignalOut,
        RATE,
        rev1::Rate::Hi,
        &b,
        c_on,
        rev1::Options::DEFAULT,
    )?;
    h2.enable_realtime_pots(&b)?;
    let mut hi1 = Hi1(h1, c_on);
    let mut hi2 = Hi2(h2, c_on);
    for (rev, params) in [(Revision::Korg35, cal::REV1), (Revision::Klm307, cal::REV2)] {
        let hi: &mut dyn Path = if rev == Revision::Korg35 {
            &mut hi1
        } else {
            &mut hi2
        };
        let name = if rev == Revision::Korg35 {
            "REV1"
        } else {
            "REV2"
        };
        let mut p: RevParams = params;
        for k in 0..2usize {
            let fname = ["HP", "LP"][k];
            // 1. The law.
            if all || mode == "law" {
                let mut pts = Vec::new();
                for j in 4..=17 {
                    let cutoff = j as f64 * 0.05;
                    let pn = panel(k, cutoff, 0.7);
                    hi.pots(&pn);
                    let f_hi = peak_freq(&impulse(hi, 48_000));
                    let u = {
                        let l = hi.law()[k];
                        l[0] + l[1] * c_on.eg2_vcf + l[2] * c_on.to_vcf
                    };
                    let mut lo = Lo {
                        f: LoFilter::with_params(rev, RATE, p),
                        hi: &mut *hi,
                        c: c_on,
                        raw: None,
                    };
                    lo.pots(&pn);
                    let f_lo = peak_freq(&impulse(&mut lo, 4_800));
                    let ln_now = p.law[k].hz(u).ln();
                    pts.push((u, ln_now + (f_hi / f_lo).ln()));
                    println!(
                        "{name} {fname} law cutoff {cutoff:.2} u {u:+.5}: HI {f_hi:.1} Hz, LO {f_lo:.1} Hz ({:+.2}%)",
                        100.0 * (f_lo / f_hi - 1.0)
                    );
                }
                let c = cubic(&pts);
                p.law[k].c = c;
                p.law[k].lo = pts.first().unwrap().0;
                p.law[k].hi = pts.last().unwrap().0;
                println!(
                    "{name} {fname} LAW lo {:.6} hi {:.6} c {:?}",
                    p.law[k].lo, p.law[k].hi, c
                );
            }
            // 2. PEAK below self-oscillation: gain at f0 relative to the open path.
            if all || mode == "peak" {
                let cutoff = 0.5;
                hi.pots(&panel(k, cutoff, 0.7));
                let f0 = peak_freq(&impulse(hi, 48_000));
                hi.pots(&base());
                let open_hi = mag(&impulse(hi, 48_000), f0);
                let mut lo = Lo {
                    f: LoFilter::with_params(rev, RATE, p),
                    hi: &mut *hi,
                    c: c_on,
                    raw: Some([0.0, 0.0]),
                };
                lo.raw = Some(if rev == Revision::Korg35 {
                    [0.0, 0.0]
                } else {
                    [1.0, 1.0]
                });
                lo.pots(&base());
                let open_lo = mag(&impulse(&mut lo, 4_800), f0);
                let mut table = p.peak[k].y;
                for (i, &pk) in cal::PEAK_X.iter().enumerate() {
                    lo.hi.pots(&panel(k, cutoff, pk));
                    let osc = selfosc(lo.hi);
                    if osc > 1e-3 {
                        println!("{name} {fname} peak {pk:.2}: HI oscillates ({osc:.4} V)");
                        break;
                    }
                    let t_hi = mag(&impulse(lo.hi, 48_000), f0) / open_hi;
                    let (mut a, mut bnd) = if rev == Revision::Korg35 {
                        (0.0, 2.0)
                    } else {
                        (0.0, 1.5)
                    };
                    for _ in 0..40 {
                        let m = 0.5 * (a + bnd);
                        lo.raw = Some(if k == 0 {
                            [m, if rev == Revision::Korg35 { 0.0 } else { 1.0 }]
                        } else {
                            [if rev == Revision::Korg35 { 0.0 } else { 1.0 }, m]
                        });
                        lo.pots(&panel(k, cutoff, pk));
                        let t_lo = mag(&impulse(&mut lo, 4_800), f0) / open_lo;
                        // Korg35: gain grows with K; SVF: gain falls as R grows.
                        let grow = if rev == Revision::Korg35 {
                            t_lo < t_hi
                        } else {
                            t_lo > t_hi
                        };
                        if grow { a = m } else { bnd = m }
                    }
                    table[i] = 0.5 * (a + bnd);
                    println!(
                        "{name} {fname} peak {pk:.2}: HI {:+.2} dB at {f0:.1} Hz -> {} {:.5}",
                        20.0 * t_hi.log10(),
                        if rev == Revision::Korg35 { "K" } else { "R" },
                        table[i]
                    );
                }
                p.peak[k].y = table;
            }
            // 2b. The cutoff's movement with PEAK.
            if all || mode == "tune" {
                let cutoff = 0.5;
                let mut lo = Lo {
                    f: LoFilter::with_params(rev, RATE, p),
                    hi: &mut *hi,
                    c: c_on,
                    raw: None,
                };
                let mut tune = [1.0; 21];
                for (i, &pk) in cal::PEAK_X.iter().enumerate() {
                    if pk < 0.4 {
                        continue;
                    }
                    let pn = panel(k, cutoff, pk);
                    lo.hi.pots(&pn);
                    let (o_hi, f_osc_hi) = selfosc_f(lo.hi);
                    let f_hi = if o_hi > 1e-3 {
                        f_osc_hi
                    } else {
                        peak_freq(&impulse(lo.hi, 48_000))
                    };
                    let mut pf = p;
                    pf.tune[k] = cal::FLAT;
                    lo.f = LoFilter::with_params(rev, RATE, pf);
                    lo.pots(&pn);
                    let (o_lo, f_osc_lo) = selfosc_f(&mut lo);
                    let f_lo = if o_lo > 1e-3 {
                        f_osc_lo
                    } else {
                        lo.pots(&pn);
                        peak_freq(&impulse(&mut lo, 4_800))
                    };
                    tune[i] = f_hi / f_lo;
                    println!(
                        "{name} {fname} tune peak {pk:.2}: HI {f_hi:.1} Hz ({}), LO {f_lo:.1} Hz ({}) -> {:.5}",
                        if o_hi > 1e-3 { "osc" } else { "res" },
                        if o_lo > 1e-3 { "osc" } else { "res" },
                        tune[i]
                    );
                }
                let at4 = tune[8];
                for t in tune.iter_mut().take(8) {
                    *t = at4;
                }
                p.tune[k].y = tune;
            }
            // 3. Above the threshold: the oscillation's level.
            if all || mode == "osc" {
                let cutoff = 0.5;
                let mut lo = Lo {
                    f: LoFilter::with_params(rev, RATE, p),
                    hi: &mut *hi,
                    c: c_on,
                    raw: None,
                };
                for &pk in &[0.75, 0.8, 0.85, 0.9, 0.95, 1.0] {
                    lo.hi.pots(&panel(k, cutoff, pk));
                    let o_hi = selfosc(lo.hi);
                    lo.f = LoFilter::with_params(rev, RATE, p);
                    lo.pots(&panel(k, cutoff, pk));
                    let o_lo = selfosc(&mut lo);
                    println!(
                        "{name} {fname} osc peak {pk:.2}: HI {o_hi:.4} V, LO {o_lo:.4} V (table {:.4})",
                        p.peak[k].at(pk)
                    );
                }
            }
        }
        println!("{name} PARAMS {p:#?}");
    }
    Ok(())
}
