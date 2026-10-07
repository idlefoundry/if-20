//! Isolated device qualification at the cached sheets' own test conditions.
//! Published minima/maxima are hard bounds. Typical-only anchors use the explicitly
//! documented numerical reproduction budget, never a fabricated manufacturing tolerance.

use ms20_circuit::devices::{self as dv, Bjt, Cmos, CmosKind, Jfet, OpAmp};
use ms20_lab::models;
use plugin_kit_spice::{Ngspice, Plot};
use sha2::{Digest, Sha256};
use std::path::PathBuf;

fn bounded(label: &str, value: f64, low: f64, high: f64) {
    assert!(value.is_finite() && low.is_finite() && high.is_finite());
    assert!(
        value >= low && value <= high,
        "{label}: {value:e} outside [{low:e}, {high:e}]"
    );
    eprintln!("{label}: {value:e}");
}

fn typical(label: &str, value: f64, target: f64, fraction: f64) {
    bounded(
        label,
        value,
        target * (1.0 - fraction),
        target * (1.0 + fraction),
    );
}

fn validate(plots: &[Plot], analyses: usize) {
    assert_eq!(plots.len(), analyses, "missing analysis");
    for p in plots {
        assert!(!p.names.is_empty(), "empty plot");
        if !p.real.is_empty() {
            assert_eq!(p.real.len(), p.names.len());
            let n = p.real[0].len();
            assert!(n > 0, "empty samples");
            for v in &p.real {
                assert_eq!(v.len(), n, "short vector");
                assert!(v.iter().all(|x| x.is_finite()), "nonfinite result");
            }
        } else {
            assert_eq!(p.complex.len(), p.names.len());
            let n = p.complex[0].len();
            assert!(n > 0, "empty samples");
            for v in &p.complex {
                assert_eq!(v.len(), n, "short complex vector");
                assert!(
                    v.iter().all(|(re, im)| re.is_finite() && im.is_finite()),
                    "nonfinite result"
                );
            }
        }
    }
}

// A cache is optional and named by the caller; every run is independently keyed by its
// complete netlist, analysis commands, simulator version and machine. The runner owns slots.
fn run(ng: &Ngspice, body: &str, analyses: &[&str]) -> Vec<Plot> {
    let net = format!(
        "MS-20 isolated device test\n.temp 25\n{}\n{body}\n",
        models::library()
    );
    let machine =
        std::fs::read_to_string("/etc/hostname").unwrap_or_else(|_| std::env::consts::OS.into());
    let key: String = Sha256::digest(format!("{}\n{machine}\n{net}\n{analyses:?}", ng.version))
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let temp = tempfile::tempdir().expect("temporary run directory");
    let cache = std::env::var_os("MS20_DEVICES_CACHE").map(|p| PathBuf::from(p).join(key));
    let work = cache.as_deref().unwrap_or(temp.path());
    let plots = if work.join("complete").is_file() {
        (0..analyses.len())
            .map(|i| {
                let bytes =
                    std::fs::read(work.join(format!("plot{i}.raw"))).expect("cached rawfile");
                let mut ps = plugin_kit_spice::parse_raw(&bytes).expect("parse cached rawfile");
                assert_eq!(ps.len(), 1);
                ps.remove(0)
            })
            .collect()
    } else {
        let plots = ng
            .run(&net, analyses, work)
            .unwrap_or_else(|e| panic!("{e}; run directory {}", work.display()));
        validate(&plots, analyses.len());
        if cache.is_some() {
            std::fs::write(
                work.join("complete"),
                format!("{} on {}", ng.version, machine.trim()),
            )
            .expect("cache marker");
        }
        plots
    };
    validate(&plots, analyses.len());
    plots
}

fn scalar(p: &Plot, name: &str) -> f64 {
    let v = p.vec(name);
    assert_eq!(v.len(), 1, "expected operating point");
    assert!(v[0].is_finite());
    v[0]
}

fn complex(p: &Plot, name: &str, n: usize) -> Vec<(f64, f64)> {
    let v = p
        .complex_vec(name)
        .unwrap_or_else(|| panic!("missing complex vector {name}: {:?}", p.names));
    assert_eq!(v.len(), n, "short AC plot");
    assert!(v.iter().all(|(r, i)| r.is_finite() && i.is_finite()));
    v.to_vec()
}

fn at(p: &Plot, axis: &str, signal: &str, x: f64) -> f64 {
    let t = p.vec(axis);
    let y = p.vec(signal);
    assert_eq!(t.len(), y.len());
    assert!(t.len() >= 2);
    // ngspice's decimal-to-binary endpoint can differ by one representable value.
    // Eight machine epsilons cover that conversion, not a missing time step.
    let roundoff = 8.0 * f64::EPSILON * x.abs().max(t[t.len() - 1].abs());
    assert!(
        t[0] <= x + roundoff && t[t.len() - 1] >= x - roundoff,
        "short plot ends at {}, needs {x}",
        t[t.len() - 1]
    );
    let x = x.clamp(t[0], t[t.len() - 1]);
    assert!(t.windows(2).all(|w| w[1] > w[0]), "nonmonotonic axis");
    let i = t.partition_point(|v| *v < x).clamp(1, t.len() - 1);
    y[i - 1] + (y[i] - y[i - 1]) * (x - t[i - 1]) / (t[i] - t[i - 1])
}

fn crossing(p: &Plot, axis: &str, signal: &str, level: f64, after: f64, rising: bool) -> f64 {
    let t = p.vec(axis);
    let y = p.vec(signal);
    assert_eq!(t.len(), y.len());
    assert!(t.len() >= 2);
    for i in 1..t.len() {
        if t[i - 1] < after {
            continue;
        }
        if (rising && y[i - 1] < level && y[i] >= level)
            || (!rising && y[i - 1] > level && y[i] <= level)
        {
            let x = t[i - 1] + (t[i] - t[i - 1]) * (level - y[i - 1]) / (y[i] - y[i - 1]);
            assert!(x.is_finite());
            return x;
        }
    }
    panic!("no {signal} crossing of {level} after {after}");
}

fn bjt_dc(ng: &Ngspice, q: &Bjt, current: f64, vce: f64) -> (f64, f64) {
    let s = if q.pnp { -1.0 } else { 1.0 };
    let body = format!(
        "Vref ref 0 {}\nIforce 0 c {}\nEservo drive 0 ref c 100k\nVsense drive b 0\nQtest c b 0 {}",
        s * vce,
        s * current,
        q.name
    );
    let p = run(ng, &body, &["op"]).remove(0);
    typical("enforced VCE", s * scalar(&p, "c"), vce, 1e-4);
    let beta = s * current / scalar(&p, "i(vsense)");
    (beta, s * scalar(&p, "b"))
}

fn bjt_cob(ng: &Ngspice, q: &Bjt, vcb: f64) -> f64 {
    let sign = if q.pnp { -1.0 } else { 1.0 };
    let body = format!(
        "Vc c 0 DC {} AC 1\nQtest c 0 e {}\nRanchor e 0 1e15",
        sign * vcb,
        q.name
    );
    let p = run(ng, &body, &["ac lin 1 1Meg 1Meg"]).remove(0);
    -complex(&p, "i(vc)", 1)[0].1 / (2.0 * std::f64::consts::PI * 1e6)
}

#[test]
fn q2sc945_gain_vbe_and_cob() {
    let Some(ng) = plugin_kit_spice::for_test("q2sc945") else {
        return;
    };
    let (gain, vbe) = bjt_dc(&ng, &dv::Q2SC945, 1e-3, 6.0);
    bounded("2SC945 P hFE", gain, 200.0, 400.0);
    bounded("2SC945 curve VBE at 1 mA", vbe, 0.60, 0.64);
    typical(
        "2SC945 Cob at VCB 6 V",
        bjt_cob(&ng, &dv::Q2SC945, 6.0),
        3e-12,
        0.02,
    );
}

#[test]
fn q2sc1583_gain_vbe_cob_and_pair_matching() {
    let Some(ng) = plugin_kit_spice::for_test("q2sc1583") else {
        return;
    };
    let (gain, vbe) = bjt_dc(&ng, &dv::Q2SC1583, 1e-3, 6.0);
    bounded("2SC1583 G hFE", gain, 400.0, 800.0);
    bounded("2SC1583 curve VBE at 1 mA", vbe, 0.58, 0.62);
    typical(
        "2SC1583 Cob at VCB 6 V",
        bjt_cob(&ng, &dv::Q2SC1583, 6.0),
        2.5e-12,
        0.02,
    );
    let p=run(&ng,"Vref ref 0 6\nI1 0 c1 1m\nI2 0 c2 1m\nE1 d1 0 ref c1 100k\nE2 d2 0 ref c2 100k\nVb1 d1 b1 0\nVb2 d2 b2 0\nXpair b1 c1 0 c2 b2 Q2SC1583PAIR",&["op"]).remove(0);
    bounded(
        "pair VBE mismatch",
        (scalar(&p, "b1") - scalar(&p, "b2")).abs(),
        0.0,
        10e-3,
    );
    bounded(
        "pair gain ratio",
        scalar(&p, "i(vb1)") / scalar(&p, "i(vb2)"),
        0.8,
        1.0,
    );
}

#[test]
fn q2sc1685s_rank_vbe_assumption_and_cob() {
    let Some(ng) = plugin_kit_spice::for_test("q2sc1685s") else {
        return;
    };
    let (gain, _) = bjt_dc(&ng, &dv::Q2SC1685S, 2e-3, 10.0);
    bounded("2SC1685 S hFE", gain, 290.0, 460.0);
    let (_, vbe) = bjt_dc(&ng, &dv::Q2SC1685S, 1e-3, 10.0);
    bounded(
        "2SC1685 assumed VBE (not specified in sheet)",
        vbe,
        0.60,
        0.70,
    );
    typical(
        "2SC1685 Cob at VCB 10 V",
        bjt_cob(&ng, &dv::Q2SC1685S, 10.0),
        3.5e-12,
        0.02,
    );
}

#[test]
fn q2sa564s_rank_vbe_assumption_and_cob() {
    let Some(ng) = plugin_kit_spice::for_test("q2sa564s") else {
        return;
    };
    let (gain, _) = bjt_dc(&ng, &dv::Q2SA564S, 2e-3, 5.0);
    bounded("2SA564 S hFE", gain, 260.0, 520.0);
    let (_, vbe) = bjt_dc(&ng, &dv::Q2SA564S, 1e-3, 5.0);
    bounded(
        "2SA564 assumed VBE (curve too coarse at 1 mA)",
        vbe,
        0.60,
        0.70,
    );
    typical(
        "2SA564 Cob at VCB -10 V",
        bjt_cob(&ng, &dv::Q2SA564S, 10.0),
        3.5e-12,
        0.02,
    );
}

fn generic_bjt(q: &Bjt) {
    let Some(ng) = plugin_kit_spice::for_test(q.name) else {
        return;
    };
    let (gain, vbe) = bjt_dc(&ng, q, 1e-3, 6.0);
    bounded("generic forward gain assumption", gain, 140.0, 230.0);
    bounded("generic VBE assumption", vbe, 0.60, 0.70);
    bounded("generic Cob assumption", bjt_cob(&ng, q, 6.0), 1e-12, 3e-12);
    // BR 4 must be retained for Korg35's reverse operation; this checks the law, not a sheet.
    let sign = if q.pnp { -1.0 } else { 1.0 };
    let p = run(
        &ng,
        &format!(
            "Ve e 0 {}\nVbase b 0 {}\nQtest 0 b e {}",
            6.0 * sign,
            0.65 * sign,
            q.name
        ),
        &["op"],
    )
    .remove(0);
    typical(
        "generic reverse beta assumption",
        scalar(&p, "i(ve)") / scalar(&p, "i(vbase)"),
        4.0,
        0.02,
    );
}
#[test]
fn q2sc1623_generic_assumptions() {
    generic_bjt(&dv::Q2SC1623);
}
#[test]
fn q2sa812_generic_assumptions() {
    generic_bjt(&dv::Q2SA812);
}
#[test]
fn q2sc644r_generic_assumptions() {
    generic_bjt(&dv::Q2SC644R);
}

fn jfet_figures(
    j: &Jfet,
    rank: (f64, f64),
    cutoff_current: f64,
    cutoff: (f64, f64),
    cap_bias: (f64, f64),
    ciss: f64,
    crss: f64,
) {
    let Some(ng) = plugin_kit_spice::for_test(j.name) else {
        return;
    };
    let body = format!("Vd d 0 DC 10\nVg g 0 DC 0 AC 1\nJtest d g 0 {}", j.name);
    let plots = run(&ng, &body, &["op", "ac lin 1 1k 1k", "dc Vg 0 -5 -.001"]);
    bounded(
        "JFET IDSS rank",
        -scalar(&plots[0], "i(vd)"),
        rank.0,
        rank.1,
    );
    let gm = -complex(&plots[1], "i(vd)", 1)[0].0;
    bounded(
        "JFET yfs at zero VGS",
        gm,
        if j.name == "J2SK94" { 4e-3 } else { 1.2e-3 },
        1.0,
    );
    // DC gate sweep is decreasing; find ID crossing directly without at's ascending axis.
    let g = plots[2].vec("v-sweep");
    let d = plots[2].vec("i(vd)");
    assert_eq!(g.len(), 5001);
    assert_eq!(d.len(), g.len());
    let i = (1..d.len())
        .find(|i| -d[*i] <= cutoff_current)
        .expect("no pinch-off measurement");
    let off = g[i - 1] + (g[i] - g[i - 1]) * (cutoff_current + d[i - 1]) / (-d[i] + d[i - 1]);
    bounded("JFET VGS(off) magnitude", -off, cutoff.0, cutoff.1);
    let (vds, vgs) = cap_bias;
    let p = run(
        &ng,
        &format!(
            "Vd d 0 DC {vds}\nVs s 0 0\nVg g 0 DC {vgs} AC 1\nJtest d g s {}",
            j.name
        ),
        &["ac lin 1 1Meg 1Meg"],
    )
    .remove(0);
    let w = 2.0 * std::f64::consts::PI * 1e6;
    typical(
        "JFET Ciss at sheet bias",
        -complex(&p, "i(vg)", 1)[0].1 / w,
        ciss,
        0.02,
    );
    let (cd, cg) = if j.name == "J2SK94" {
        (10.0, -0.1)
    } else {
        (0.0, -10.0)
    };
    let p = run(
        &ng,
        &format!(
            "Vd d 0 DC {cd}\nVs s 0 0\nVg g 0 DC {cg} AC 1\nJtest d g s {}",
            j.name
        ),
        &["ac lin 1 1Meg 1Meg"],
    )
    .remove(0);
    typical(
        "JFET Crss at sheet bias",
        complex(&p, "i(vd)", 1)[0].1 / w,
        crss,
        0.02,
    );
    if j.name == "J2SK94" {
        let index = (1..d.len())
            .find(|i| -d[*i] <= 0.5e-3)
            .expect("no 0.5 mA measurement");
        let vgs = g[index - 1]
            + (g[index] - g[index - 1]) * (-0.5e-3 - d[index - 1]) / (d[index] - d[index - 1]);
        let p = run(
            &ng,
            &format!("Vd d 0 10\nVg g 0 DC {vgs} AC 1\nJtest d g 0 {}", j.name),
            &["ac lin 1 1k 1k"],
        )
        .remove(0);
        bounded(
            "2SK94 yfs at ID 0.5 mA",
            -complex(&p, "i(vd)", 1)[0].0,
            4e-3,
            1.0,
        );
    }
}
#[test]
fn j2sk30ao_rank_admittance_and_capacitances() {
    jfet_figures(
        &dv::J2SK30AO,
        (0.6e-3, 1.4e-3),
        0.1e-6,
        (0.4, 5.0),
        (0.0, 0.0),
        8.2e-12,
        2.6e-12,
    );
}
#[test]
fn j2sk30agr_rank_admittance_and_capacitances() {
    jfet_figures(
        &dv::J2SK30AGR,
        (2.6e-3, 6.5e-3),
        0.1e-6,
        (0.4, 5.0),
        (0.0, 0.0),
        8.2e-12,
        2.6e-12,
    );
}
#[test]
fn j2sk94_rank_admittance_and_capacitances() {
    jfet_figures(
        &dv::J2SK94,
        (1e-3, 3e-3),
        10e-6,
        (0.13, 1.5),
        (10.0, -0.1),
        13e-12,
        2.6e-12,
    );
}

fn opamp_figures(
    o: &OpAmp,
    gain_min: f64,
    bias_max: f64,
    swing_pos: f64,
    swing_neg: f64,
    slew_min: Option<f64>,
) {
    let Some(ng) = plugin_kit_spice::for_test(o.name) else {
        return;
    };
    let body = format!(
        "Vp vp 0 15\nVn vn 0 -15\nVin p 0 DC 1u AC 1\nVminus n 0 0\nXtest p n out vp vn {}\nRL out 0 2k",
        o.name
    );
    let p = run(&ng, &body, &["op", "ac lin 1 1Meg 1Meg"]);
    let gain = scalar(&p[0], "out") / 1e-6;
    bounded("opamp loaded gain", gain, gain_min, 1e9);
    typical("opamp typical gain", gain, o.a0, 0.05);
    let a = complex(&p[1], "out", 1)[0];
    typical("opamp gain bandwidth", a.0.hypot(a.1) * 1e6, o.gbw, 0.05);
    let ib = -scalar(&p[0], "i(vin)");
    bounded("opamp bias magnitude", ib.abs(), 0.0, bias_max);
    typical("opamp bias direction and typical", ib / o.ib, 1.0, 0.02);
    // Large-signal gain uses the sheet's output endpoints and a 2k load.
    let large = run(&ng, &body, &["dc Vin -.00025 .00025 .000000125"]).remove(0);
    assert_eq!(large.vec("out").len(), 4001);
    let (negative, positive) = if o.name == "OACA3140" {
        (-14.0, 12.0)
    } else {
        (-10.0, 10.0)
    };
    let low = crossing(&large, "v-sweep", "out", negative, -0.00025, true);
    let high = crossing(&large, "v-sweep", "out", positive, -0.00025, true);
    bounded(
        "opamp large-signal gain at sheet output endpoints",
        (positive - negative) / (high - low),
        gain_min,
        1e9,
    );
    let body = format!(
        "Vp vp 0 15\nVn vn 0 -15\nVin p 0 0\nXtest p out out vp vn {}\nRL out 0 2k",
        o.name
    );
    let p = run(&ng, &body, &["dc Vin -20 20 .015625"]).remove(0);
    assert_eq!(p.vec("out").len(), 2561);
    bounded(
        "opamp positive swing at RL 2k",
        at(&p, "v-sweep", "out", 20.0),
        swing_pos,
        15.0,
    );
    bounded(
        "opamp negative swing at RL 2k",
        -at(&p, "v-sweep", "out", -20.0),
        swing_neg,
        15.0,
    );
    // Classic TL08x's stated CL 100 pF / RL 2k; the same fixture makes other models stricter.
    let body = format!(
        "Vp vp 0 15\nVn vn 0 -15\nVin p 0 PWL(0 -5 10u -5 10.001u 5 40u 5 40.001u -5)\nXtest p out out vp vn {}\nRL out 0 2k\nCL out 0 100p",
        o.name
    );
    let p = run(&ng, &body, &["tran 5n 60u 0 5n"]).remove(0);
    assert!(p.vec("time").len() > 1000);
    at(&p, "time", "out", 60e-6);
    let t1 = crossing(&p, "time", "out", -2.0, 10e-6, true);
    let t2 = crossing(&p, "time", "out", 2.0, 10e-6, true);
    let tf1 = crossing(&p, "time", "out", 2.0, 40e-6, false);
    let tf2 = crossing(&p, "time", "out", -2.0, 40e-6, false);
    for sr in [4.0 / (t2 - t1), 4.0 / (tf2 - tf1)] {
        if let Some(min) = slew_min {
            bounded("opamp minimum slew", sr, min, 1e9);
        }
        typical("opamp typical slew", sr, o.sr, 0.03);
    }
    if o.name == "OA4558" {
        let p = run(
            &ng,
            &format!(
                "Vp vp 0 15\nVn vn 0 -15\nVin p 0 20\nXtest p out out vp vn {}\nRL out 0 10k",
                o.name
            ),
            &["op"],
        )
        .remove(0);
        bounded("4558 swing at RL 10k", scalar(&p, "out"), 12.0, 15.0);
    }
}
#[test]
fn oa4558_gain_bandwidth_slew_swing_and_outward_bias() {
    opamp_figures(&dv::OA4558, 20000.0, 500e-9, 10.0, 10.0, None);
}
#[test]
fn oatl081_gain_bandwidth_slew_swing_and_bias() {
    opamp_figures(&dv::OATL081, 25000.0, 200e-12, 10.0, 10.0, Some(8e6));
}
#[test]
fn oatl082_gain_bandwidth_slew_swing_and_bias() {
    opamp_figures(&dv::OATL082, 25000.0, 200e-12, 10.0, 10.0, Some(8e6));
}
#[test]
fn oaca3140_gain_bandwidth_slew_asymmetric_swing_and_bias() {
    opamp_figures(&dv::OACA3140, 20000.0, 50e-12, 12.0, 14.0, None);
}

#[test]
fn upc339_proxy_response_saturation_sink_and_bias() {
    let Some(ng) = plugin_kit_spice::for_test("upc339") else {
        return;
    };
    // Classic LM339 sheet sections 6.9 / 6.14; VCC 5 V, not the B revision.
    let p = run(
        &ng,
        "Vp vp 0 5\nVplus p 0 0\nVminus n 0 1\nIload vp out 4m\nXtest p n out vp 0 UPC339",
        &["op"],
    )
    .remove(0);
    bounded("LM339 proxy VOL at 4 mA", scalar(&p, "out"), 0.0, 0.4);
    typical("LM339 proxy typical VOL", scalar(&p, "out"), 0.150, 0.05);
    bounded(
        "LM339 proxy outward bias",
        scalar(&p, "i(vplus)"),
        0.0,
        250e-9,
    );
    typical(
        "LM339 proxy typical bias",
        scalar(&p, "i(vplus)"),
        25e-9,
        0.02,
    );
    let p = run(
        &ng,
        "Vp vp 0 5\nVplus p 0 0\nVminus n 0 1\nVout out 0 1.5\nXtest p n out vp 0 UPC339",
        &["op"],
    )
    .remove(0);
    bounded(
        "LM339 proxy sink at 1.5 V",
        -scalar(&p, "i(vout)"),
        6e-3,
        1.0,
    );
    let p=run(&ng,"Vp vp 0 5\nVplus p 0 PWL(0 -.095 10u -.095 10.001u .005)\nVminus n 0 0\nRpull vp out 5.1k\nCload out 0 10p\nXtest p n out vp 0 UPC339",&["tran 2n 20u 0 2n"]).remove(0);
    assert!(p.vec("time").len() > 1000);
    at(&p, "time", "out", 20e-6);
    let response = crossing(&p, "time", "out", 1.4, 10e-6, true) - 10.0005e-6;
    typical(
        "LM339 proxy 100 mV step / 5 mV overdrive response",
        response,
        1.3e-6,
        0.10,
    );
    // Shifting both rails demonstrates the supply-common port is not silently node 0.
    let p=run(&ng,"Vp vp 0 0\nVn vn 0 -15\nVplus p vn 0\nVminus n vn 1\nIload vp out 4m\nXtest p n out vp vn UPC339",&["op"]).remove(0);
    typical(
        "comparator output relative to negative common",
        scalar(&p, "out") - scalar(&p, "vn"),
        0.150,
        0.05,
    );
}

fn cmos_instance(m: &Cmos) -> String {
    match m.kind {
        CmosKind::Array4007 => format!(
            "Xtest unused1 vp b vn unused5 a vn out vn c vp unused12 out vp {}\nR1 unused1 0 1e12\nR5 unused5 0 1e12\nR12 unused12 0 1e12",
            m.name
        ),
        CmosKind::Nand => format!("Xtest a b out vp vn {}", m.name),
        CmosKind::Inverter => format!("Xtest a out vp vn {}", m.name),
    }
}

fn cmos_figures(m: &Cmos) {
    let Some(ng) = plugin_kit_spice::for_test(m.name) else {
        return;
    };
    let instance = cmos_instance(m);
    let base =
        format!("Vp vp 0 15\nVn vn 0 0\nVa a vn DC 0 AC 1\nVb b vn 15\nVc c vn 0\n{instance}");
    let low = if m.kind == CmosKind::Nand { 4.0 } else { 2.5 };
    let high = if m.kind == CmosKind::Nand { 11.0 } else { 12.5 };
    let p = run(
        &ng,
        &format!("{base}\nRL out vn 200k\nCL out vn 50p"),
        &["dc Va 0 15 .01"],
    )
    .remove(0);
    assert_eq!(p.vec("out").len(), 1501);
    bounded(
        "CMOS output with input at VIL",
        at(&p, "v-sweep", "out", low),
        13.5,
        15.001,
    );
    bounded(
        "CMOS output with input at VIH",
        at(&p, "v-sweep", "out", high),
        -0.001,
        1.5,
    );
    bounded(
        "CMOS low endpoint",
        *p.vec("out").last().expect("DC endpoint"),
        -0.001,
        0.05,
    );
    // Output-high specification is unloaded (200k only in dynamic fixture).
    let p = run(&ng, &base, &["op", "ac lin 1 1Meg 1Meg"]);
    bounded("CMOS high endpoint", scalar(&p[0], "out"), 14.95, 15.001);
    let measured = -complex(&p[1], "i(va)", 1)[0].1 / (2.0 * std::f64::consts::PI * 1e6);
    let max = if m.kind == CmosKind::Nand {
        7.5e-12
    } else {
        15e-12
    };
    bounded("CMOS Cin maximum", measured, 0.0, max);
    typical("CMOS Cin typical", measured, m.cin, 0.02);
    for (vin, vout, sourcing) in [(15.0, 1.5, false), (0.0, 13.5, true)] {
        let body = format!(
            "Vp vp 0 15\nVn vn 0 0\nVa a vn {vin}\nVb b vn 15\nVc c vn 0\nVout out vn {vout}\n{instance}"
        );
        let p = run(&ng, &body, &["op"]).remove(0);
        let i = scalar(&p, "i(vout)") * if sourcing { 1.0 } else { -1.0 };
        bounded("CMOS drive at 1.5 V from rail", i, 3.4e-3, 1.0);
        typical("CMOS typical drive at 15 V", i, 6.8e-3, 0.05);
    }
    // The sheet supplies a protection topology, not clamp curves. This is an assumption
    // regression showing the network conducts into the correct rail with overvoltage.
    let body = format!("Vp vp 0 15\nVn vn 0 0\nVa a vn 16\nVb b vn 15\nVc c vn 0\n{instance}");
    let p = run(&ng, &body, &["op"]).remove(0);
    bounded(
        "CMOS assumed upper protection current",
        -scalar(&p, "i(va)"),
        1e-3,
        0.1,
    );
    let body = format!("Vp vp 0 15\nVn vn 0 0\nVa a vn -1\nVb b vn 15\nVc c vn 0\n{instance}");
    let p = run(&ng, &body, &["op"]).remove(0);
    bounded(
        "CMOS assumed lower protection current",
        scalar(&p, "i(va)"),
        1e-3,
        0.1,
    );
    if m.kind == CmosKind::Nand {
        for (a, b, want_high) in [(0, 0, true), (0, 15, true), (15, 0, true), (15, 15, false)] {
            let body =
                format!("Vp vp 0 15\nVn vn 0 0\nVa a vn {a}\nVb b vn {b}\nVc c vn 0\n{instance}");
            let p = run(&ng, &body, &["op"]).remove(0);
            bounded(
                "NAND truth table",
                scalar(&p, "out"),
                if want_high { 14.95 } else { -0.001 },
                if want_high { 15.001 } else { 0.05 },
            );
        }
    }
}
#[test]
fn cd4007_15v_thresholds_drive_loading_and_protection() {
    cmos_figures(&dv::CD4007);
}
#[test]
fn cd4069_15v_thresholds_drive_loading_and_protection() {
    cmos_figures(&dv::CD4069);
}
#[test]
fn cd4011_15v_thresholds_drive_loading_protection_and_truth_table() {
    cmos_figures(&dv::CD4011);
}

fn diode_assumptions(d: &dv::Diode, current: f64, limits: (f64, f64)) {
    let Some(ng) = plugin_kit_spice::for_test(d.name) else {
        return;
    };
    let p = run(
        &ng,
        &format!("Iforce 0 an {current}\nDtest an 0 {}", d.name),
        &["op"],
    )
    .remove(0);
    bounded(
        "generic diode forward drop assumption",
        scalar(&p, "an"),
        limits.0,
        limits.1,
    );
    let p = run(
        &ng,
        &format!("Vtest an 0 DC 0 AC 1\nDtest an 0 {}", d.name),
        &["ac lin 1 1k 1k"],
    )
    .remove(0);
    typical(
        "generic diode zero-bias capacitance",
        -complex(&p, "i(vtest)", 1)[0].1 / (2.0 * std::f64::consts::PI * 1e3),
        d.cjo,
        0.02,
    );
}
#[test]
fn d1s1555_generic_drop_and_capacitance() {
    diode_assumptions(&dv::D1S1555, 1e-3, (0.60, 0.65));
}
#[test]
fn gd4_203rd_generic_led_drop_and_capacitance() {
    diode_assumptions(&dv::DLED, 1e-3, (1.30, 1.38));
}
#[test]
fn avalanche_generic_breakdown_and_capacitance() {
    diode_assumptions(&dv::DAVALANCHE, 1e-6, (0.65, 0.70));
    let Some(ng) = plugin_kit_spice::for_test("avalanche") else {
        return;
    };
    let p = run(&ng, "Iforce an 0 1u\nDtest an 0 DAVALANCHE", &["op"]).remove(0);
    bounded(
        "generic noise avalanche assumption",
        -scalar(&p, "an"),
        7.0,
        7.2,
    );
}

fn null_assumptions(m: &dv::NullPorts) {
    let Some(ng) = plugin_kit_spice::for_test(m.name) else {
        return;
    };
    let p=run(&ng,&format!("Vp vp 0 15\nVn vn 0 -15\nVin p 0 0\nVtrim null1 null5 .1\nXtest p out out vp vn null1 null5 {}",m.name),&["op"]).remove(0);
    typical("assumed null coupling", scalar(&p, "out"), 1.25e-3, 0.02);
}
#[test]
fn tl081_null_ports_retained_assumptions() {
    null_assumptions(&dv::TL081_NULL);
}
#[test]
fn ca3140_null_ports_retained_assumptions() {
    null_assumptions(&dv::CA3140_NULL);
}

#[test]
fn htv_photocoupler_retained_light_and_memory_assumptions() {
    let Some(ng) = plugin_kit_spice::for_test("htv_photocoupler") else {
        return;
    };
    let p = run(
        &ng,
        "Iled 0 an 1m\nVphoto p1 0 1\nXtest an 0 p1 0 HTV_PHOTO",
        &["op"],
    )
    .remove(0);
    typical(
        "assumed illuminated conductance",
        -scalar(&p, "i(vphoto)"),
        1.0 / 3000.0 + 1.0 / 100e6,
        0.02,
    );
    let p = run(
        &ng,
        "Iled 0 an 0\nVphoto p1 0 1\nXtest an 0 p1 0 HTV_PHOTO",
        &["op"],
    )
    .remove(0);
    typical(
        "assumed dark conductance",
        -scalar(&p, "i(vphoto)"),
        1.0 / 100e6,
        0.02,
    );
    let p = run(
        &ng,
        "Iled 0 an PWL(0 0 1m 0 1.001m 1m)\nVphoto p1 0 1\nXtest an 0 p1 0 HTV_PHOTO",
        &["tran .1m 61m 0 .1m"],
    )
    .remove(0);
    at(&p, "time", "i(vphoto)", 0.061);
    let current = -at(&p, "time", "i(vphoto)", 0.0210005);
    typical(
        "assumed 20 ms optical state",
        current,
        (1.0 - (-1.0_f64).exp()).powf(0.7) / 3000.0 + 1.0 / 100e6,
        0.02,
    );
}

#[test]
fn measurement_guards_reject_nonfinite_missing_and_short_results() {
    let nan = Plot {
        name: "fake".into(),
        names: vec!["time".into(), "v(out)".into()],
        real: vec![vec![0.0, 1.0], vec![0.0, f64::NAN]],
        complex: vec![],
    };
    assert!(std::panic::catch_unwind(|| validate(&[nan], 1)).is_err());
    let short = Plot {
        name: "fake".into(),
        names: vec!["time".into(), "v(out)".into()],
        real: vec![vec![0.0, 1.0], vec![0.0]],
        complex: vec![],
    };
    assert!(std::panic::catch_unwind(|| validate(&[short], 1)).is_err());
    assert!(std::panic::catch_unwind(|| validate(&[], 1)).is_err());
    let early = Plot {
        name: "fake".into(),
        names: vec!["time".into(), "v(out)".into()],
        real: vec![vec![0.0, 1.0], vec![0.0, 1.0]],
        complex: vec![],
    };
    assert!(std::panic::catch_unwind(|| at(&early, "time", "out", 2.0)).is_err());
    assert!(std::panic::catch_unwind(|| complex(&early, "out", 1)).is_err());
    assert!(std::panic::catch_unwind(|| bounded("NaN", f64::NAN, 0.0, 1.0)).is_err());
}
