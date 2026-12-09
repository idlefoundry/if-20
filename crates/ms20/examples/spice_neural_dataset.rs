//! The SPICE-to-neural calibration's dataset (`docs/spice-neural.md`): ngspice 47 runs of the
//! lab's own benches beside the real-time HI model fed the same 48 kHz stimulus, for three
//! blocks:
//!
//! - `rev1`: FILTER TYPE REV 1 (the Korg35 high-pass and low-pass) and the VCA, SIGNAL OUT, at
//!   the plug-in's default calibration (`Calibration::REFERENCE_2026_11_23`);
//! - `rev2`: FILTER TYPE REV 2 (the KLM-307's LM13600 filters), the same calibration with
//!   `Filters::Klm307`;
//! - `esp`: the external signal processor's AMP OUT and band-pass OUT (`hi::esp`), whose
//!   pre-amplifier clips.
//!
//! Each corner's stimulus is a 48 kHz sequence; ngspice gets it as a PWL through the same
//! samples, the real-time model gets the samples themselves. Every corner is in `train` or in
//! the frozen `holdout` (unseen knob settings, unseen stimulus frequencies, levels and noise
//! seeds), and the holdout manifest's SHA-256 is printed and written. Writes, per corner,
//! little-endian f64 files: the stimulus (`.x`), the real-time model's output(s) (`.rt`,
//! `.rt2`), and ngspice's time and output(s) (`.st`, `.sy`, `.sy2`), plus `manifest.json`.
//!
//!     cargo run -p ms20 --release --example spice_neural_dataset -- OUT_DIR [--jobs N] [--blocks rev1,rev2,esp] [--split train|holdout|smoke|all]
use ms20::calibration::Calibration;
use ms20::hi::esp::{C5, Esp};
use ms20::hi::rev1::{Controls, Options, Rate, Read};
use ms20::hi::{rev1, rev2};
use ms20_circuit::circuit::Filters;
use ms20_circuit::{Panel, part::Section};
use plugin_kit_spice::Ngspice;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const RATE: f64 = 48_000.0;
/// Silence before the stimulus starts, s: the benches start at their operating point.
const LEAD: f64 = 0.020;
/// The stimulus's fade-in, s.
const FADE: f64 = 0.004;

#[derive(Clone, Debug)]
enum Stim {
    /// A band-limited sawtooth at `f` Hz.
    Saw(f64),
    /// A band-limited square at `f` Hz.
    Square(f64),
    /// Three band-limited sawtooths (a minor triad from `f`).
    Chord(f64),
    /// Low-passed white noise from a seed.
    Noise(u64),
    /// A logarithmic sine sweep from 40 Hz to 12 kHz over the clip.
    Sweep,
    /// A 2 ms raised-cosine click then silence: the filters' ringing and self-oscillation.
    Kick,
}

impl Stim {
    fn tag(&self) -> String {
        match self {
            Stim::Saw(f) => format!("saw{f:.0}"),
            Stim::Square(f) => format!("sq{f:.0}"),
            Stim::Chord(f) => format!("chord{f:.0}"),
            Stim::Noise(s) => format!("noise{:x}", s & 0xffff),
            Stim::Sweep => "sweep".into(),
            Stim::Kick => "kick".into(),
        }
    }
}

#[derive(Clone, Debug)]
struct Corner {
    block: &'static str,
    split: &'static str,
    name: String,
    /// rev1/rev2: hp cutoff, hp peak, lp cutoff, lp peak. esp: gain, low cut, high cut, unused.
    knobs: [f64; 4],
    stim: Stim,
    amp: f64,
    seconds: f64,
}

fn saw_bl(f: f64, t: f64) -> f64 {
    let k_max = (18_000.0 / f).floor().max(1.0) as usize;
    let mut s = 0.0;
    for k in 1..=k_max {
        let sign = if k % 2 == 1 { 1.0 } else { -1.0 };
        s += sign * (std::f64::consts::TAU * k as f64 * f * t).sin() / k as f64;
    }
    s * 2.0 / std::f64::consts::PI
}

fn square_bl(f: f64, t: f64) -> f64 {
    let k_max = (18_000.0 / f).floor().max(1.0) as usize;
    let mut s = 0.0;
    let mut k = 1;
    while k <= k_max {
        s += (std::f64::consts::TAU * k as f64 * f * t).sin() / k as f64;
        k += 2;
    }
    s * 4.0 / std::f64::consts::PI
}

/// xorshift64* uniform in (0, 1).
fn uniform(state: &mut u64) -> f64 {
    *state ^= *state >> 12;
    *state ^= *state << 25;
    *state ^= *state >> 27;
    let v = state.wrapping_mul(0x2545_f491_4f6c_dd1d);
    ((v >> 11) as f64 + 0.5) / (1u64 << 53) as f64
}

fn stimulus(c: &Corner) -> Vec<f64> {
    let n = (c.seconds * RATE).round() as usize;
    let mut x = vec![0.0; n];
    let lead = (LEAD * RATE) as usize;
    let mut rng = match c.stim {
        Stim::Noise(s) => s | 1,
        _ => 1,
    };
    let mut lp = 0.0;
    let a_lp = 1.0 - (-std::f64::consts::TAU * 9_000.0 / RATE).exp();
    let dur = (n - lead) as f64 / RATE;
    for (i, xi) in x.iter_mut().enumerate().skip(lead) {
        let t = (i - lead) as f64 / RATE;
        let v = match c.stim {
            Stim::Saw(f) => saw_bl(f, t),
            Stim::Square(f) => 0.8 * square_bl(f, t),
            Stim::Chord(f) => {
                (saw_bl(f, t) + saw_bl(f * 1.189_207, t) + saw_bl(f * 1.498_307, t)) / 2.2
            }
            Stim::Noise(_) => {
                // Box-Muller, then a one-pole low-pass at 9 kHz.
                let (u1, u2) = (uniform(&mut rng), uniform(&mut rng));
                let g = (-2.0 * u1.ln()).sqrt() * (std::f64::consts::TAU * u2).cos();
                lp += a_lp * (0.45 * g - lp);
                lp
            }
            Stim::Sweep => {
                let (f0, f1) = (40.0_f64, 12_000.0_f64);
                let k = (f1 / f0).ln() / dur;
                (std::f64::consts::TAU * f0 * ((k * t).exp() - 1.0) / k).sin()
            }
            Stim::Kick => {
                let w = 0.002;
                if t < w {
                    0.5 * (1.0 - (std::f64::consts::TAU * t / w).cos())
                } else {
                    0.0
                }
            }
        };
        let fade = if matches!(c.stim, Stim::Kick) {
            1.0
        } else {
            (t / FADE).min(1.0)
        };
        *xi = c.amp * fade * v;
    }
    x
}

fn pwl(x: &[f64]) -> String {
    let mut s = String::from("PWL(");
    for (i, v) in x.iter().enumerate() {
        write!(s, "\n+ {:.12e} {:.9e}", i as f64 / RATE, v).expect("string");
    }
    s.push_str("\n+ r=0)");
    s
}

fn cal_for(block: &str) -> Calibration {
    match block {
        "rev2" => Calibration::REFERENCE_2026_11_23.with_filters(Filters::Klm307),
        _ => Calibration::REFERENCE_2026_11_23,
    }
}

fn filter_panel(k: [f64; 4]) -> Panel {
    let mut p = Panel::default();
    (p.high_pass.cutoff, p.high_pass.peak) = (k[0], k[1]);
    (p.low_pass.cutoff, p.low_pass.peak) = (k[2], k[3]);
    p.volume = 1.0;
    p
}

fn esp_panel(k: [f64; 4]) -> Panel {
    Panel {
        esp_gain: k[0],
        esp_low_cut: k[1],
        esp_high_cut: k[2],
        ..Panel::default()
    }
}

fn corners() -> Vec<Corner> {
    let mut out = Vec::new();
    let s_a = 0x1f2e_3d4c_5b6a_7988u64;
    let s_b = 0x9e37_79b9_7f4a_7c15u64;
    // Never used in training.
    let s_hold = 0xc0ff_ee12_3456_789bu64;
    for block in ["rev1", "rev2"] {
        let mut push = |split: &'static str, name: String, k: [f64; 4], stim: Stim, amp: f64| {
            let seconds = 0.20;
            out.push(Corner {
                block,
                split,
                name: format!("{block}_{name}"),
                knobs: k,
                stim,
                amp,
                seconds,
            });
        };
        push(
            "smoke",
            "smoke".into(),
            [0.0, 0.0, 0.7, 0.7],
            Stim::Saw(110.0),
            0.5,
        );
        // Training: the low-pass over its travel and PEAK up to self-oscillation, at four drives.
        let stims_tr = [
            Stim::Saw(110.0),
            Stim::Chord(220.0),
            Stim::Noise(s_a),
            Stim::Square(82.4),
            Stim::Sweep,
            Stim::Saw(55.0),
            Stim::Noise(s_b),
            Stim::Saw(440.0),
        ];
        let amps = [0.25, 0.5, 1.0, 2.0];
        let mut i = 0usize;
        for &lc in &[0.25, 0.55, 0.85] {
            for &lpk in &[0.0, 0.6, 0.85, 1.0] {
                let stim = stims_tr[i % stims_tr.len()].clone();
                let amp = amps[(i / 2) % amps.len()];
                push(
                    "train",
                    format!("tr_lp{:02}", i + 1),
                    [0.0, 0.0, lc, lpk],
                    stim,
                    amp,
                );
                i += 1;
            }
        }
        // The high-pass over its travel with the low-pass open.
        for &(hc, hpk, ref stim, amp) in &[
            (0.2, 0.9, Stim::Noise(s_a), 1.0),
            (0.5, 0.5, Stim::Chord(110.0), 1.0),
            (0.5, 0.95, Stim::Sweep, 0.5),
            (0.8, 0.7, Stim::Saw(220.0), 2.0),
        ] {
            push(
                "train",
                format!("tr_hp{:02}", i + 1),
                [hc, hpk, 1.0, 0.0],
                stim.clone(),
                amp,
            );
            i += 1;
        }
        // Both resonant, self-oscillation from a click, the hottest drives.
        for &(k, ref stim, amp) in &[
            ([0.3, 0.7, 0.6, 0.7], Stim::Saw(110.0), 2.0),
            ([0.0, 0.0, 0.5, 1.0], Stim::Kick, 1.0),
            ([0.4, 0.8, 0.8, 0.6], Stim::Noise(s_b), 1.0),
            ([0.0, 0.0, 0.7, 0.9], Stim::Chord(146.8), 2.0),
        ] {
            push("train", format!("tr_mix{:02}", i + 1), k, stim.clone(), amp);
            i += 1;
        }
        // The frozen holdout: unseen knob settings, frequencies, levels and a noise seed.
        for &(name, k, ref stim, amp) in &[
            (
                "hold_lp_mid_res",
                [0.0, 0.0, 0.58, 0.62],
                Stim::Saw(98.0),
                0.7,
            ),
            (
                "hold_lp_scream",
                [0.0, 0.0, 0.66, 0.93],
                Stim::Saw(73.4),
                1.6,
            ),
            (
                "hold_lp_selfosc_click",
                [0.0, 0.0, 0.40, 1.0],
                Stim::Kick,
                0.8,
            ),
            (
                "hold_lp_dark_hot",
                [0.0, 0.0, 0.33, 0.35],
                Stim::Chord(130.8),
                1.8,
            ),
            (
                "hold_hp_peak",
                [0.62, 0.85, 1.0, 0.0],
                Stim::Saw(164.8),
                0.6,
            ),
            (
                "hold_dual_res_noise",
                [0.35, 0.75, 0.72, 0.75],
                Stim::Noise(s_hold),
                0.9,
            ),
        ] {
            push("holdout", name.into(), k, stim.clone(), amp);
        }
    }

    // ESP: GAIN up into the pre-amplifier's clipping, both cuts, four drives.
    let mut push = |split: &'static str, name: String, k: [f64; 4], stim: Stim, amp: f64| {
        out.push(Corner {
            block: "esp",
            split,
            name: format!("esp_{name}"),
            knobs: k,
            stim,
            amp,
            seconds: 0.20,
        });
    };
    push(
        "smoke",
        "smoke".into(),
        [0.5, 0.5, 0.5, 0.0],
        Stim::Saw(110.0),
        0.2,
    );
    let stims = [
        Stim::Saw(110.0),
        Stim::Chord(196.0),
        Stim::Noise(s_a),
        Stim::Sweep,
        Stim::Square(82.4),
    ];
    let mut i = 0usize;
    for &g in &[0.3, 0.65, 1.0] {
        for &amp in &[0.05, 0.25, 0.7] {
            let lc = [0.0, 0.5, 1.0][i % 3];
            let hc = [1.0, 0.5, 0.75, 0.25][i % 4];
            push(
                "train",
                format!("tr_{:02}", i + 1),
                [g, lc, hc, 0.0],
                stims[i % stims.len()].clone(),
                amp,
            );
            i += 1;
        }
    }
    for &(k, ref stim, amp) in &[
        ([1.0, 0.0, 1.0, 0.0], Stim::Saw(55.0), 1.0),
        ([0.9, 0.3, 0.9, 0.0], Stim::Noise(s_b), 0.4),
        ([0.35, 0.2, 0.4, 0.0], Stim::Saw(330.0), 1.0),
    ] {
        push("train", format!("tr_{:02}", i + 1), k, stim.clone(), amp);
        i += 1;
    }
    for &(name, k, ref stim, amp) in &[
        ("hold_default", [0.5, 0.5, 0.5, 0.0], Stim::Saw(146.8), 0.15),
        (
            "hold_clip_hot",
            [0.88, 0.15, 0.85, 0.0],
            Stim::Saw(73.4),
            0.7,
        ),
        (
            "hold_clip_noise",
            [0.95, 0.4, 0.7, 0.0],
            Stim::Noise(s_hold),
            0.5,
        ),
        ("hold_mid_sweep", [0.62, 0.35, 0.55, 0.0], Stim::Sweep, 0.3),
        (
            "hold_dark_square",
            [0.7, 0.05, 0.3, 0.0],
            Stim::Square(110.0),
            0.25,
        ),
    ] {
        push("holdout", name.into(), k, stim.clone(), amp);
    }
    out
}

fn write_f64(path: &Path, v: &[f64]) -> Result<(), String> {
    let mut b = Vec::with_capacity(v.len() * 8);
    for x in v {
        b.extend_from_slice(&x.to_le_bytes());
    }
    std::fs::write(path, b).map_err(|e| format!("{}: {e}", path.display()))
}

fn sha256_hex(b: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(b)
        .iter()
        .map(|x| format!("{x:02x}"))
        .collect()
}

struct Done {
    json: String,
    holdout_line: Option<String>,
}

/// RT output, second RT output, latency, ngspice time, output, second output.
type Traces = (Vec<f64>, Vec<f64>, f64, Vec<f64>, Vec<f64>, Vec<f64>);

fn run_one(ng: &Ngspice, c: &Corner, out: &Path, cache: &Path) -> Result<Done, String> {
    let x = stimulus(c);
    let n = x.len();
    let dir = out.join(c.block).join(c.split);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let base = dir.join(&c.name);
    let t_stop = n as f64 / RATE - 1.0 / RATE;
    let (rt, rt2, latency, st, sy, sy2): Traces = if c.block == "esp" {
        let panel = esp_panel(c.knobs);
        let cal = Calibration::REFERENCE_2026_11_23;
        let mut esp = Esp::with_c5(&panel, &cal, RATE, C5::Drawing)?;
        let (mut a, mut b) = (Vec::with_capacity(n), Vec::with_capacity(n));
        for &v in &x {
            let o = esp.step(v);
            a.push(o.amp_out);
            b.push(o.bpf_out);
        }
        let src = format!("v_fixture_signal esp_input 0 {}", pwl(&x));
        let deck = ms20_lab::esp::transient_deck(&panel, C5::Drawing, &src)?;
        let tran = format!("tran 2u {t_stop:.9} 0 2u");
        let mut plots = ms20_lab::aux::run_esp_cached(ng, &deck, &[tran.as_str()], cache)?;
        let p = plots.remove(0);
        let get = |k: &str| -> Result<Vec<f64>, String> {
            p.get(k)
                .or_else(|| p.get(&format!("v({k})")))
                .map(<[f64]>::to_vec)
                .ok_or_else(|| format!("missing {k}: {:?}", p.names))
        };
        (
            a,
            b,
            0.0,
            get("time")?,
            get("esp_amplifier_out")?,
            get("esp_filter_out")?,
        )
    } else {
        let cal = cal_for(c.block);
        let panel = filter_panel(c.knobs);
        let ctl = Controls::default();
        let mut ys = Vec::with_capacity(n);
        let latency = if c.block == "rev2" {
            let mut p = rev2::Path::on(
                cal,
                Read::SignalOut,
                RATE,
                Rate::Hi,
                &panel,
                ctl,
                Options::DEFAULT,
            )?;
            for &v in &x {
                ys.push(p.process(v));
            }
            p.latency()
        } else {
            let mut p = rev1::Path::on(
                cal,
                Read::SignalOut,
                RATE,
                Rate::Hi,
                &panel,
                ctl,
                Options::DEFAULT,
            )?;
            for &v in &x {
                ys.push(p.process(v));
            }
            p.latency()
        };
        let base_deck = ms20_lab::filters::deck_with(
            &[Section::HighPass, Section::LowPass, Section::VcaOutput],
            false,
            &panel,
            &cal.trims,
            cal.build,
        )?;
        let bench = "v_fixture_high_pass mixed 0 SIN(0 .001 500)";
        if base_deck.matches(bench).count() != 1 {
            return Err("the bench's source has changed".into());
        }
        let mut deck =
            base_deck.replace(bench, &format!("v_fixture_high_pass mixed 0 {}", pwl(&x)));
        deck.push_str(".save v(mixed) v(lp_out) v(signal_output)\n");
        let tran = format!("tran 1u {t_stop:.9} 0 1u");
        let mut plots = ms20_lab::power::run_cached(ng, &deck, &[tran.as_str()], cache)?;
        let p = plots.remove(0);
        let get = |k: &str| -> Result<Vec<f64>, String> {
            p.get(k)
                .or_else(|| p.get(&format!("v({k})")))
                .map(<[f64]>::to_vec)
                .ok_or_else(|| format!("missing {k}: {:?}", p.names))
        };
        (
            ys,
            Vec::new(),
            latency,
            get("time")?,
            get("signal_output")?,
            get("lp_out")?,
        )
    };
    for v in [&rt, &rt2, &st, &sy, &sy2] {
        if v.iter().any(|x| !x.is_finite()) {
            return Err(format!("{}: non-finite output", c.name));
        }
    }
    if st.len() < 100 || *st.last().expect("time") < t_stop - 1e-6 {
        return Err(format!("{}: short transient", c.name));
    }
    write_f64(&base.with_extension("x"), &x)?;
    write_f64(&base.with_extension("rt"), &rt)?;
    if !rt2.is_empty() {
        write_f64(&base.with_extension("rt2"), &rt2)?;
    }
    write_f64(&base.with_extension("st"), &st)?;
    write_f64(&base.with_extension("sy"), &sy)?;
    write_f64(&base.with_extension("sy2"), &sy2)?;
    let mut hash = Vec::new();
    for v in [&x, &sy] {
        for f in v.iter() {
            hash.extend_from_slice(&f.to_le_bytes());
        }
    }
    let digest = sha256_hex(&hash);
    let rel = format!("{}/{}/{}", c.block, c.split, c.name);
    let json = format!(
        "{{\"name\":\"{}\",\"block\":\"{}\",\"split\":\"{}\",\"knobs\":[{},{},{},{}],\"stim\":\"{}\",\"amp\":{},\"samples\":{},\"latency\":{},\"base\":\"{}\",\"sha256\":\"{}\",\"spice_points\":{}}}",
        c.name,
        c.block,
        c.split,
        c.knobs[0],
        c.knobs[1],
        c.knobs[2],
        c.knobs[3],
        c.stim.tag(),
        c.amp,
        n,
        latency,
        rel,
        digest,
        st.len()
    );
    let holdout_line = (c.split == "holdout").then(|| format!("{}:{digest}", c.name));
    Ok(Done { json, holdout_line })
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = PathBuf::from(
        args.first()
            .ok_or("usage: OUT_DIR [--jobs N] [--blocks ..] [--split ..]")?,
    );
    let opt = |f: &str| {
        args.iter()
            .position(|a| a == f)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let jobs: usize = opt("--jobs")
        .and_then(|s| s.parse().ok())
        .unwrap_or(2)
        .clamp(1, 4);
    let blocks: Vec<String> = opt("--blocks")
        .unwrap_or_else(|| "rev1,rev2,esp".into())
        .split(',')
        .map(str::to_string)
        .collect();
    let split = opt("--split").unwrap_or_else(|| "all".into());
    let ng = Ngspice::find().map_err(|e| e.to_string())?;
    let cache = out.join("cache");
    std::fs::create_dir_all(&cache).map_err(|e| e.to_string())?;
    let todo: Vec<Corner> = corners()
        .into_iter()
        .filter(|c| blocks.iter().any(|b| b == c.block))
        .filter(|c| {
            if split == "all" {
                c.split != "smoke"
            } else {
                c.split == split
            }
        })
        .collect();
    let total = todo.len();
    eprintln!(
        "ngspice {} | {total} corners | {jobs} workers -> {}",
        ng.version,
        out.display()
    );
    let queue = Mutex::new(todo.into_iter());
    let done = Mutex::new(Vec::<Done>::new());
    let t0 = std::time::Instant::now();
    std::thread::scope(|s| {
        for _ in 0..jobs {
            s.spawn(|| {
                loop {
                    let Some(c) = queue.lock().expect("queue").next() else {
                        break;
                    };
                    let ts = std::time::Instant::now();
                    match run_one(&ng, &c, &out, &cache) {
                        Ok(d) => {
                            let mut g = done.lock().expect("done");
                            g.push(d);
                            eprintln!(
                                "[{:3}/{total}] {} ({:.1}s)",
                                g.len(),
                                c.name,
                                ts.elapsed().as_secs_f64()
                            );
                        }
                        Err(e) => panic!("{}: {e}", c.name),
                    }
                }
            });
        }
    });
    let mut done = done.into_inner().expect("done");
    done.sort_by(|a, b| a.json.cmp(&b.json));
    let mut holdout: Vec<String> = done.iter().filter_map(|d| d.holdout_line.clone()).collect();
    holdout.sort();
    let holdout_sha = sha256_hex(holdout.join("\n").as_bytes());
    let entries: Vec<&str> = done.iter().map(|d| d.json.as_str()).collect();
    let manifest = format!(
        "{{\"ngspice\":\"{}\",\"rate\":{RATE},\"holdout_sha256\":\"{holdout_sha}\",\"entries\":[\n{}\n]}}\n",
        ng.version,
        entries.join(",\n")
    );
    let name = if split == "all" {
        "manifest.json".to_string()
    } else {
        format!("manifest-{split}.json")
    };
    std::fs::write(out.join(name), manifest).map_err(|e| e.to_string())?;
    eprintln!(
        "done in {:.1}s; holdout SHA-256 {holdout_sha}",
        t0.elapsed().as_secs_f64()
    );
    Ok(())
}
