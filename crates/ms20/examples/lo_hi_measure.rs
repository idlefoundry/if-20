//! HI filter + VCA measurements on `Calibration::REFERENCE_2026_11_23` (the LO path's targets).
#![allow(
    clippy::unwrap_used,
    clippy::needless_range_loop,
    clippy::field_reassign_with_default,
    clippy::too_many_arguments
)]
use ms20::calibration::Calibration;
use ms20::hi::{rev1, rev2, voice::Voice};
use ms20_circuit::{Panel, circuit::Filters};

const RATE: f64 = 48_000.0;

trait P {
    fn run(&mut self, x: f64) -> f64;
    fn pots(&mut self, p: &Panel);
    fn ctl(&mut self, c: rev1::Controls);
    fn u(&self) -> [f64; 2];
}
impl P for rev1::Path {
    fn run(&mut self, x: f64) -> f64 {
        self.process(x)
    }
    fn pots(&mut self, p: &Panel) {
        self.set_panel_realtime(p).unwrap()
    }
    fn ctl(&mut self, c: rev1::Controls) {
        self.set_controls(c).unwrap()
    }
    fn u(&self) -> [f64; 2] {
        self.model.fc()
    }
}
impl P for rev2::Path {
    fn run(&mut self, x: f64) -> f64 {
        self.process(x)
    }
    fn pots(&mut self, p: &Panel) {
        self.set_panel_realtime(p).unwrap()
    }
    fn ctl(&mut self, c: rev1::Controls) {
        self.set_controls(c).unwrap()
    }
    fn u(&self) -> [f64; 2] {
        let t = self.model.thevenins();
        let c = rev1::Controls {
            eg2_vcf: 0.0,
            to_vcf: 0.0,
            eg2_vca: 0.0,
        };
        let _ = c;
        [t[0].v0, t[1].v0]
    }
}

fn dft_mag(y: &[f64], hz: f64) -> f64 {
    let w = std::f64::consts::TAU * hz / RATE;
    let (mut re, mut im) = (0.0, 0.0);
    for (n, &v) in y.iter().enumerate() {
        let a = w * n as f64;
        re += v * a.cos();
        im -= v * a.sin();
    }
    (re * re + im * im).sqrt()
}

/// Impulse response magnitude (relative to the impulse area) at log-spaced frequencies.
fn response(p: &mut dyn P, amp: f64) -> Vec<(f64, f64)> {
    let mut dc = 0.0;
    for _ in 0..48_000 {
        dc = p.run(0.0);
    }
    let n = 16_384;
    let mut y = vec![0.0; n];
    for (k, v) in y.iter_mut().enumerate() {
        *v = p.run(if k == 0 { amp } else { 0.0 }) - dc;
    }
    let mut out = Vec::new();
    let mut f = 20.0;
    while f < 20_000.0 {
        out.push((f, dft_mag(&y, f) / amp));
        f *= 1.03;
    }
    out
}

fn summary(r: &[(f64, f64)]) -> (f64, f64, f64) {
    let (mut fpk, mut gpk) = (0.0, 0.0);
    for &(f, g) in r {
        if g > gpk {
            gpk = g;
            fpk = f;
        }
    }
    let g100 = r
        .iter()
        .min_by(|a, b| {
            (a.0 - 100.0)
                .abs()
                .partial_cmp(&(b.0 - 100.0).abs())
                .unwrap()
        })
        .unwrap()
        .1;
    (fpk, gpk, g100)
}

/// (rms over the last 0.1 s, frequency) of the free output after a kick: self-oscillation.
fn selfosc(p: &mut dyn P) -> (f64, f64) {
    for k in 0..48_000 {
        p.run(if k < 4 { 0.5 } else { 0.0 });
    }
    let y: Vec<f64> = (0..4800).map(|_| p.run(0.0)).collect();
    let m = y.iter().sum::<f64>() / y.len() as f64;
    let rms = (y.iter().map(|v| (v - m) * (v - m)).sum::<f64>() / y.len() as f64).sqrt();
    let mut crossings = 0;
    let (mut first, mut last) = (0, 0);
    for k in 1..y.len() {
        if y[k - 1] - m < 0.0 && y[k] - m >= 0.0 {
            if crossings == 0 {
                first = k;
            }
            last = k;
            crossings += 1;
        }
    }
    let f = if crossings > 2 {
        (crossings - 1) as f64 * RATE / (last - first) as f64
    } else {
        0.0
    };
    (rms, f)
}

fn main() -> Result<(), String> {
    let cal = Calibration::REFERENCE_2026_11_23;
    let mode = std::env::var("MODE").unwrap_or_default();
    // A. Controls in a playing voice.
    if mode.is_empty() || mode == "controls" {
        for sus in [1.0, 0.5, 0.0] {
            let mut p = Panel::default();
            p.eg2.sustain = sus;
            p.eg2.attack = 0.0;
            let mut v = Voice::new(&p, &cal, RATE)?;
            let mut buf = vec![0.0; 4800];
            v.process_block(&mut buf)?;
            println!("rest: {:?}", v.controls_now());
            v.note_on(60);
            v.process_block(&mut buf)?;
            v.process_block(&mut buf)?;
            println!("sustain {sus}: held {:?}", v.controls_now());
        }
        println!("default panel: {:?}", Panel::default());
    }
    let base = || {
        let mut p = Panel::default();
        p.high_pass.cutoff = 0.0;
        p.high_pass.peak = 0.0;
        p.low_pass.cutoff = 1.0;
        p.low_pass.peak = 0.0;
        p.volume = 1.0;
        p
    };
    let c_on = rev1::Controls {
        eg2_vcf: 0.0,
        to_vcf: 0.0,
        eg2_vca: 5.07,
    };
    let mut paths: Vec<(&str, Box<dyn P>)> = Vec::new();
    {
        let p = base();
        let mut a = rev1::Path::on(
            cal,
            rev1::Read::SignalOut,
            RATE,
            rev1::Rate::Hi,
            &p,
            c_on,
            rev1::Options::DEFAULT,
        )?;
        a.enable_realtime_pots(&p)?;
        paths.push(("REV1", Box::new(a)));
        let mut b = rev2::Path::on(
            cal.with_filters(Filters::Klm307),
            rev1::Read::SignalOut,
            RATE,
            rev1::Rate::Hi,
            &p,
            c_on,
            rev1::Options::DEFAULT,
        )?;
        b.enable_realtime_pots(&p)?;
        paths.push(("REV2", Box::new(b)));
    }
    for (name, path) in paths.iter_mut() {
        let path = path.as_mut();
        if mode == "law" {
            for k in 0..2usize {
                for j in 0..=20 {
                    let cutoff = j as f64 * 0.05;
                    let mut p = base();
                    let pk = 0.7;
                    if k == 0 {
                        p.high_pass.cutoff = cutoff;
                        p.high_pass.peak = pk;
                    } else {
                        p.low_pass.cutoff = cutoff;
                        p.low_pass.peak = pk;
                    }
                    path.pots(&p);
                    path.ctl(c_on);
                    let r = response(path, 0.02);
                    let (mut i, mut g) = (0, 0.0);
                    for (n, &(f, v)) in r.iter().enumerate() {
                        if f > 30.0 && v > g {
                            g = v;
                            i = n;
                        }
                    }
                    let f = if i > 0 && i + 1 < r.len() {
                        let (a, b, c) = (r[i - 1].1.ln(), r[i].1.ln(), r[i + 1].1.ln());
                        let d = 0.5 * (a - c) / (a - 2.0 * b + c);
                        r[i].0 * 1.03f64.powf(d)
                    } else {
                        r[i].0
                    };
                    println!("LAW {name} {k} {cutoff:.2} {:+.6} {f:.2}", path.u()[k]);
                }
            }
            continue;
        }
        if mode == "curve" {
            for (k, cutoff, peak) in [
                (0usize, 0.3, 0.0),
                (0, 0.3, 0.5),
                (0, 0.0, 0.0),
                (1, 0.5, 0.0),
                (1, 0.5, 0.5),
                (1, 1.0, 0.0),
            ] {
                let mut p = base();
                if k == 0 {
                    p.high_pass.cutoff = cutoff;
                    p.high_pass.peak = peak;
                } else {
                    p.low_pass.cutoff = cutoff;
                    p.low_pass.peak = peak;
                }
                path.pots(&p);
                path.ctl(c_on);
                let r = response(path, 0.02);
                let s: Vec<String> = r
                    .iter()
                    .step_by(8)
                    .map(|(f, g)| format!("{f:.0}:{g:.3}"))
                    .collect();
                println!(
                    "{name} k{k} cutoff {cutoff} peak {peak} u {:+.4}: {}",
                    path.u()[k],
                    s.join(" ")
                );
            }
            continue;
        }
        if mode.is_empty() || mode == "vca" {
            for vca in [
                0.0, 0.25, 0.5, 0.75, 1.0, 1.5, 2.0, 2.5, 3.0, 3.5, 4.0, 4.5, 5.07, 6.0, 8.0, 10.0,
            ] {
                path.pots(&base());
                path.ctl(rev1::Controls {
                    eg2_vca: vca,
                    ..c_on
                });
                let r = response(path, 0.05);
                println!("{name} vca {vca:.2}: g100 {:.5}", summary(&r).2);
            }
            for vol in [0.0, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1.0] {
                let mut p = base();
                p.volume = vol;
                path.pots(&p);
                path.ctl(c_on);
                let r = response(path, 0.05);
                println!("{name} volume {vol:.2}: g100 {:.5}", summary(&r).2);
            }
        }
        for (k, fname) in [(0usize, "HP"), (1, "LP")] {
            if !(mode.is_empty() || mode == "peak" || mode == "law" || mode == "osc") {
                continue;
            }
            for cutoff in [0.3, 0.5, 0.7] {
                if mode.is_empty() || mode == "peak" {
                    for peak in [0.0, 0.2, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9] {
                        let mut p = base();
                        if k == 0 {
                            p.high_pass.cutoff = cutoff;
                            p.high_pass.peak = peak;
                        } else {
                            p.low_pass.cutoff = cutoff;
                            p.low_pass.peak = peak;
                        }
                        path.pots(&p);
                        path.ctl(c_on);
                        let r = response(path, 0.02);
                        let (fpk, gpk, g100) = summary(&r);
                        let pass = if k == 0 {
                            r.iter().rev().take(10).map(|x| x.1).sum::<f64>() / 10.0
                        } else {
                            g100
                        };
                        println!(
                            "{name} {fname} cutoff {cutoff:.2} peak {peak:.2} u {:+.4}: peak {fpk:.1} Hz gain {gpk:.4} pass {pass:.4} ({:+.2} dB)",
                            path.u()[k],
                            20.0 * (gpk / pass).log10()
                        );
                    }
                }
                if mode.is_empty() || mode == "osc" {
                    for peak in [0.8, 0.85, 0.9, 0.95, 1.0] {
                        let mut p = base();
                        if k == 0 {
                            p.high_pass.cutoff = cutoff;
                            p.high_pass.peak = peak;
                        } else {
                            p.low_pass.cutoff = cutoff;
                            p.low_pass.peak = peak;
                        }
                        path.pots(&p);
                        path.ctl(c_on);
                        let (rms, f) = selfosc(path);
                        println!(
                            "{name} {fname} cutoff {cutoff:.2} peak {peak:.2} u {:+.4}: osc rms {rms:.4} f {f:.1}",
                            path.u()[k]
                        );
                    }
                }
            }
        }
    }
    Ok(())
}
