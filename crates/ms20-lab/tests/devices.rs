//! Isolated device qualification at the cached sheets' own test conditions.
//! Published minima/maxima are hard bounds. Typical-only anchors use the explicitly
//! documented numerical reproduction budget, never a fabricated manufacturing tolerance.
//! Targets and fixture conditions belong to this test file, never to the model fields.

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
    // The test supplies signed VCE; reading q.pnp would let a wrong polarity pass.
    let s = vce.signum();
    let body = format!(
        "Vref ref 0 {}\nIforce 0 c {}\nEservo drive 0 ref c 100k\nVsense drive b 0\nQtest c b 0 {}",
        vce,
        s * current,
        q.name
    );
    let p = run(ng, &body, &["op"]).remove(0);
    typical("enforced VCE", s * scalar(&p, "c"), vce.abs(), 1e-4);
    let beta = s * current / scalar(&p, "i(vsense)");
    (beta, s * scalar(&p, "b"))
}

fn bjt_cob(ng: &Ngspice, q: &Bjt, vcb: f64) -> f64 {
    let body = format!(
        "Vc c 0 DC {vcb} AC 1\nQtest c 0 e {}\nRanchor e 0 1e15",
        q.name
    );
    let p = run(ng, &body, &["ac lin 1 1Meg 1Meg"]).remove(0);
    -complex(&p, "i(vc)", 1)[0].1 / (2.0 * std::f64::consts::PI * 1e6)
}

#[test]
fn q2sc945_gain_vbe_and_cob() {
    // nec_2SC945.pdf, printed p. 258, Electrical Characteristics and hFE Classification,
    // TA 25 C: P hFE 200..400 at VCE 6 V, IC 1 mA; Cob 3 pF typ at VCB 6 V,
    // IE 0, 1 MHz. Printed p. 259, Base to Emitter Voltage curve at VCE 6 V,
    // 25 C: VBE about 0.62 V at 1 mA; 0.60..0.64 V is the curve-reading interval.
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
    // 2SC1583.pdf, p. 1, Electrical Characteristics / hFE Classification, TA 25 C:
    // G hFE 400..800, pair delta VBE <= 10 mV and hFE ratio 0.8..1 at VCE 6 V,
    // IC 1 mA; Cob 2.5 pF typ at VCB 6 V, IE 0, 1 MHz. Page 2, Collector Current
    // vs Base to Emitter Voltage, VCE 6 V, 25 C: 0.58..0.62 V at 1 mA is a reading interval.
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
    // 2SC1685Q.pdf, p. 1, Electrical Characteristics / hFE Classification, TA 25 C:
    // S hFE 290..460 at VCE 10 V, IC 2 mA; Cob 3.5 pF typ at VCB 10 V, IE 0,
    // 1 MHz. VBE 0.60..0.70 V at 1 mA is GS; the sheet gives no VBE anchor.
    let Some(ng) = plugin_kit_spice::for_test("q2sc1685s") else {
        return;
    };
    let (gain, _) = bjt_dc(&ng, &dv::Q2SC1685S, 2e-3, 10.0);
    bounded("2SC1685 S hFE", gain, 290.0, 460.0);
    let (_, vbe) = bjt_dc(&ng, &dv::Q2SC1685S, 1e-3, 10.0);
    bounded(
        "2SC1685 VBE assumption regression (not specified in sheet)",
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
    // 2SA564-original.pdf, p. 1 (printed p. 101), Electrical Characteristics /
    // hFE Classification, TA 25 C: S hFE 260..520 at VCE -5 V, IC -2 mA;
    // Cob 3.5 pF typ at VCB -10 V, IE 0, 1 MHz. VBE 0.60..0.70 V at 1 mA
    // is GS; the p. 2 transfer curve is too coarse there for a data-sheet claim.
    let Some(ng) = plugin_kit_spice::for_test("q2sa564s") else {
        return;
    };
    let (gain, _) = bjt_dc(&ng, &dv::Q2SA564S, 2e-3, -5.0);
    bounded("2SA564 S hFE", gain, 260.0, 520.0);
    let (_, vbe) = bjt_dc(&ng, &dv::Q2SA564S, 1e-3, -5.0);
    bounded(
        "2SA564 VBE assumption regression (curve too coarse at 1 mA)",
        vbe,
        0.60,
        0.70,
    );
    typical(
        "2SA564 Cob at VCB -10 V",
        bjt_cob(&ng, &dv::Q2SA564S, -10.0),
        3.5e-12,
        0.02,
    );
}

// GS archive assumptions only; no cached sheets establish these regression targets.
fn generic_bjt(q: &Bjt, sign: f64) {
    let Some(ng) = plugin_kit_spice::for_test(q.name) else {
        return;
    };
    let (gain, vbe) = bjt_dc(&ng, q, 1e-3, sign * 6.0);
    bounded(
        "generic forward gain assumption regression",
        gain,
        140.0,
        230.0,
    );
    bounded("generic VBE assumption regression", vbe, 0.60, 0.70);
    bounded(
        "generic Cob assumption regression",
        bjt_cob(&ng, q, sign * 6.0),
        1e-12,
        3e-12,
    );
    // BR 4 must be retained for Korg35's reverse operation; this checks the law, not a sheet.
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
        "generic reverse beta assumption regression",
        scalar(&p, "i(ve)") / scalar(&p, "i(vbase)"),
        4.0,
        0.02,
    );
}
fn bjt_ft(ng: &Ngspice, q: &Bjt, sign: f64) -> f64 {
    // Exact sheet emitter current. The capacitor shorts the emitter only for AC;
    // the collector voltage source then gives short-circuit common-emitter gain.
    let body = format!(
        "Ie e 0 {}\nBce c 0 V={{v(e)+({})}}\nVb b 0 DC 0 AC 1\nCe e 0 1\nQtest c b e {}",
        sign * 10e-3,
        sign * 6.0,
        q.name
    );
    let plots = run(ng, &body, &["op", "ac dec 100 1Meg 10Gig"]);
    typical(
        "fT fixture emitter current",
        -sign * scalar(&plots[0], "i(vb)") - sign * scalar(&plots[0], "i(bce)"),
        10e-3,
        1e-5,
    );
    let f = complex(&plots[1], "frequency", 401);
    let c = complex(&plots[1], "i(bce)", 401);
    let b = complex(&plots[1], "i(vb)", 401);
    let gains: Vec<f64> = c
        .iter()
        .zip(&b)
        .map(|(c, b)| {
            let gain = c.0.hypot(c.1) / b.0.hypot(b.1);
            assert!(gain.is_finite() && gain > 0.0);
            gain.ln()
        })
        .collect();
    let i = (1..gains.len())
        .find(|i| gains[*i] <= 0.0 && gains[*i - 1] > 0.0)
        .expect("no unity current-gain crossing");
    (f[i - 1].0.ln() + (f[i].0.ln() - f[i - 1].0.ln()) * gains[i - 1] / (gains[i - 1] - gains[i]))
        .exp()
}

fn korg35_bjt(
    q: &Bjt,
    sign: f64,
    ft: f64,
    cob: f64,
    vbe_limits: (f64, f64),
    sat: f64,
    hoe_limits: (f64, f64),
) {
    let Some(ng) = plugin_kit_spice::for_test(q.name) else {
        return;
    };
    let (gain, vbe) = bjt_dc(&ng, q, 1e-3, sign * 6.0);
    bounded("proposed L5/M5 hFE rank", gain, 135.0, 270.0);
    typical("sheet nominal hFE", gain, 200.0, 0.05);
    bounded("sheet VBE bounds", vbe, vbe_limits.0, vbe_limits.1);
    typical("sheet typical VBE", vbe, 0.62, 0.02);
    typical(
        "sheet Cob",
        bjt_cob(&ng, q, sign * if sign > 0.0 { 6.0 } else { 10.0 }),
        cob,
        0.02,
    );
    typical("sheet fT at IE 10 mA", bjt_ft(&ng, q, sign), ft, 0.05);
    let p = run(
        &ng,
        &format!(
            "Ic 0 c {}\nIb 0 b {}\nQtest c b 0 {}",
            sign * 0.1,
            sign * 0.01,
            q.name
        ),
        &["op"],
    )
    .remove(0);
    let vce = sign * scalar(&p, "c");
    bounded(
        "sheet maximum VCE(sat) at IC 100 mA, IB 10 mA",
        vce,
        0.0,
        0.3,
    );
    typical("sheet typical VCE(sat)", vce, sat, 0.05);
    if sign > 0.0 {
        let vbe = scalar(&p, "b");
        bounded("2SC1623 maximum VBE(sat)", vbe, 0.0, 1.0);
        typical("2SC1623 typical VBE(sat)", vbe, 0.86, 0.02);
        let p = run(
            &ng,
            &format!(
                "Ve e 0 DC .1 AC 1\nQtest c 0 e {}\nRanchor c 0 1e15",
                q.name
            ),
            &["ac lin 1 1Meg 1Meg"],
        )
        .remove(0);
        bounded(
            "2SC1623 curve Cib at VEB 0.1 V",
            -complex(&p, "i(ve)", 1)[0].1 / (2.0 * std::f64::consts::PI * 1e6),
            18e-12,
            22e-12,
        );
    } else {
        // NEC 2SA812 p. 2, forced beta 10 saturation curve at 100 mA.
        bounded("2SA812 curve VBE(sat)", -scalar(&p, "b"), 0.82, 0.90);
    }
    let p = run(
        &ng,
        &format!(
            "Vc c 0 DC {} AC 1\nIb 0 b {}\nQtest c b 0 {}",
            sign * 6.0,
            sign * 1e-3 / gain,
            q.name
        ),
        &["op", "ac lin 1 1k 1k"],
    );
    typical(
        "output-admittance fixture IC",
        -sign * scalar(&p[0], "i(vc)"),
        1e-3,
        1e-4,
    );
    bounded(
        "sheet curve output admittance",
        -complex(&p[1], "i(vc)", 1)[0].0,
        hoe_limits.0,
        hoe_limits.1,
    );
    let (high_gain, _) = bjt_dc(&ng, q, 100e-3, sign * 6.0);
    bounded(
        "sheet curve hFE at 100 mA divided by hFE at 1 mA",
        high_gain / gain,
        0.65,
        0.90,
    );
    // The sheets specify 0.1 uA cutoff ceilings, not avalanche models or voltages.
    let p = run(
        &ng,
        &format!(
            "Vc c 0 {}\nQtest c 0 e {}\nRanchor e 0 1e15",
            sign * 60.0,
            q.name
        ),
        &["op"],
    )
    .remove(0);
    bounded(
        "sheet ICBO at |VCB| 60 V",
        scalar(&p, "i(vc)").abs(),
        0.0,
        0.1e-6,
    );
    let p = run(
        &ng,
        &format!(
            "Ve e 0 {}\nQtest c 0 e {}\nRanchor c 0 1e15",
            sign * 5.0,
            q.name
        ),
        &["op"],
    )
    .remove(0);
    bounded(
        "sheet IEBO at |VEB| 5 V",
        scalar(&p, "i(ve)").abs(),
        0.0,
        0.1e-6,
    );
}

#[test]
fn q2sc1623_sheet_gain_charge_bandwidth_and_saturation() {
    // NEC TC-1481C p. 1, TA 25 C: hFE 90..600, proposed L5 135..270;
    // VBE .55..65 V, typical .62 V at IC 1 mA, VCE 6 V; Cob 3 pF at
    // VCB 6 V, IE 0, 1 MHz; fT 250 MHz at VCE 6 V, IE -10 mA.
    // At IC 100 mA, IB 10 mA: VCE(sat) .15 V typ, .3 V max;
    // VBE(sat) .86 V typ, 1 V max. Page 3: Cib about 20 pF at VEB .1 V;
    // hoe about 20 uS at hfe 200, IC 1 mA, VCE 6 V, f 1 kHz (16..24 uS
    // reading interval). Page 2 gain curve supplies the high-current ratio interval.
    korg35_bjt(
        &dv::Q2SC1623,
        1.0,
        250e6,
        3e-12,
        (0.55, 0.65),
        0.15,
        (16e-6, 24e-6),
    );
}

#[test]
fn q2sa812_sheet_gain_charge_bandwidth_and_saturation() {
    // NEC D17119EJ2V0DS00 p. 1, TA 25 C: hFE 90..600, proposed M5 135..270;
    // |VBE| .58..68 V, typical .62 V at |IC| 1 mA, |VCE| 6 V (the VBE row
    // omits VCE's minus sign; feature and curve specify -6 V). Cob 4.5 pF at
    // |VCB| 10 V, IE 0, 1 MHz; fT 180 MHz at |VCE| 6 V, |IE| 10 mA.
    // |VCE(sat)| .18 V typ, .3 V max at |IC| 100 mA, |IB| 10 mA.
    // Page 3: hoe 28 uS at |IE| 1 mA, |VCE| 6 V; 25..31 uS allows the
    // IC/IE distinction and reading/model approximation. Page 2 gain rolloff.
    korg35_bjt(
        &dv::Q2SA812,
        -1.0,
        180e6,
        4.5e-12,
        (0.58, 0.68),
        0.18,
        (25e-6, 31e-6),
    );
}

#[test]
fn korg35_reverse_gain_assumption_regression() {
    // Neither sheet identifies reverse beta. Preserve the explicit GS BR 4 for
    // the Korg35's open-emitter/reverse use, independently of forward qualification.
    let Some(ng) = plugin_kit_spice::for_test("korg35_reverse_gain") else {
        return;
    };
    // E = +/-4.0 V and B = +/-0.4 V give 3.6 V reverse E-B, below both 5 V ratings.
    for (name, sign) in [("Q2SC1623", 1.0), ("Q2SA812", -1.0)] {
        let p = run(
            &ng,
            &format!(
                "Ve e 0 {}\nVbase b 0 {}\nQtest 0 b e {name}",
                4.0 * sign,
                0.40 * sign
            ),
            &["op"],
        )
        .remove(0);
        assert!((scalar(&p, "e") - scalar(&p, "b")).abs() < 5.0);
        typical(
            "Korg35 reverse beta assumption regression",
            scalar(&p, "i(ve)") / scalar(&p, "i(vbase)"),
            4.0,
            0.02,
        );
    }
}
#[test]
fn q2sc644r_generic_assumptions() {
    generic_bjt(&dv::Q2SC644R, 1.0);
}

fn jfet_figures(
    j: &Jfet,
    rank: (&str, f64, f64),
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
    bounded(rank.0, -scalar(&plots[0], "i(vd)"), rank.1, rank.2);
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
    // 2SK30A.pdf, p. 1, Electrical Characteristics / IDSS Classification, TA 25 C:
    // O IDSS 0.6..1.4 mA at VDS 10 V, VGS 0; |VGS(off)| 0.4..5 V at ID 0.1 uA,
    // VDS 10 V; yfs >= 1.2 mS at VGS 0, VDS 10 V, 1 kHz; Ciss 8.2 pF typ at
    // VGS 0, VDS 0 and Crss 2.6 pF typ at VGD -10 V, VDS 0, both 1 MHz.
    jfet_figures(
        &dv::J2SK30AO,
        ("JFET IDSS rank", 0.6e-3, 1.4e-3),
        0.1e-6,
        (0.4, 5.0),
        (0.0, 0.0),
        8.2e-12,
        2.6e-12,
    );
}
#[test]
fn j2sk30agr_rank_admittance_and_capacitances() {
    // 2SK30A.pdf, p. 1, same tables and conditions as O above, except GR IDSS 2.6..6.5 mA.
    jfet_figures(
        &dv::J2SK30AGR,
        ("JFET IDSS rank", 2.6e-3, 6.5e-3),
        0.1e-6,
        (0.4, 5.0),
        (0.0, 0.0),
        8.2e-12,
        2.6e-12,
    );
}

fn j2sk30a_leakage(j: &Jfet) {
    let Some(ng) = plugin_kit_spice::for_test(j.name) else {
        return;
    };
    // Toshiba 2SK30A.pdf, p. 1: IGSS magnitude at most 1 nA at VGS -30 V,
    // VDS 0, TA 25 C. This is a maximum, not a typical IS or a forward-gate fit.
    let p = run(
        &ng,
        &format!("Vd d 0 0\nVs s 0 0\nVg g 0 -30\nJtest d g s {}", j.name),
        &["op"],
    )
    .remove(0);
    bounded(
        "2SK30A reverse gate leakage",
        scalar(&p, "i(vg)"),
        0.0,
        1e-9,
    );
}

fn j2sk30a_ohmic(j: &Jfet) {
    let Some(ng) = plugin_kit_spice::for_test(j.name) else {
        return;
    };
    // GS: 1 ohm at each terminal. Measure external-to-intrinsic voltage drops
    // divided by the actual branch currents; neither target reads the model fields.
    let p = run(
        &ng,
        &format!(
            "Vd d 0 10\nVs s 0 0\nVg g 0 0\nJtest d g s {}\n.save all @jtest[vgs] @jtest[vgd] @jtest[id] @jtest[is]",
            j.name
        ),
        &["op"],
    )
    .remove(0);
    typical(
        "2SK30A drain ohmic resistance assumption regression",
        (scalar(&p, "v(d)") + scalar(&p, "v(@jtest[vgd])")) / scalar(&p, "i(@jtest[id])"),
        1.0,
        1e-4,
    );
    typical(
        "2SK30A source ohmic resistance assumption regression",
        (-scalar(&p, "v(@jtest[vgs])") - scalar(&p, "v(s)")) / -scalar(&p, "i(@jtest[is])"),
        1.0,
        1e-4,
    );
}

fn j2sk30a_forward_gate_assumption(j: &Jfet) {
    let Some(ng) = plugin_kit_spice::for_test(j.name) else {
        return;
    };
    // GS: IS 1e-14 A per junction, fixed emission coefficient one in ngspice
    // level 1. At 25 C, 1 mA shared by two junctions gives about 0.63295 V,
    // plus 0.5 mV across each assumed 1 ohm terminal. No Toshiba forward curve exists.
    let p = run(
        &ng,
        &format!("Vd d 0 0\nVs s 0 0\nIg 0 g 1m\nJtest d g s {}", j.name),
        &["op"],
    )
    .remove(0);
    typical(
        "2SK30A forward gate voltage assumption regression",
        scalar(&p, "v(g)"),
        0.63345,
        0.001,
    );
}

#[test]
fn j2sk30ao_reverse_gate_leakage_limit() {
    j2sk30a_leakage(&dv::J2SK30AO);
}

#[test]
fn j2sk30agr_reverse_gate_leakage_limit() {
    j2sk30a_leakage(&dv::J2SK30AGR);
}

#[test]
fn j2sk30ao_terminal_ohmic_assumptions() {
    j2sk30a_ohmic(&dv::J2SK30AO);
}

#[test]
fn j2sk30agr_terminal_ohmic_assumptions() {
    j2sk30a_ohmic(&dv::J2SK30AGR);
}

#[test]
fn j2sk94_terminal_ohmic_assumptions() {
    // NEC pp. 2-3 give total channel resistance, not separated contact values.
    // D48 applies D32's GS 1 ohm per terminal. The same fixture measures contacts.
    j2sk30a_ohmic(&dv::J2SK94);
}

#[test]
fn j2sk30ao_forward_gate_assumption() {
    j2sk30a_forward_gate_assumption(&dv::J2SK30AO);
}

#[test]
fn j2sk30agr_forward_gate_assumption() {
    j2sk30a_forward_gate_assumption(&dv::J2SK30AGR);
}
#[test]
fn j2sk94_rank_admittance_and_capacitances() {
    // 2SK94-NEC.pdf, p. 1, Electrical Characteristics / IDSS Classification, TA 25 C:
    // X2 IDSS 1..3 mA at VDS 10 V, VGS 0. Choosing X2 for Korg35 is GS; Korg's
    // selected rank is unknown, so its IDSS check is an assumption regression.
    // Family |VGS(off)| 0.13..1.5 V at ID 10 uA, VDS 10 V; yfs >= 4 mS at
    // ID 0.5 mA and VGS 0, VDS 10 V, 1 kHz; Ciss/Crss 13/2.6 pF typ at
    // VDS 10 V, VGS -0.1 V, 1 MHz.
    jfet_figures(
        &dv::J2SK94,
        ("2SK94 X2 IDSS rank assumption regression", 1e-3, 3e-3),
        10e-6,
        (0.13, 1.5),
        (10.0, -0.1),
        13e-12,
        2.6e-12,
    );
}

// These test-owned figures are transcribed independently of dv::OpAmp.
// Changes to a model must never alter its measurement target or fixture selection.
#[derive(Clone, Copy)]
enum BiasDirection {
    SheetOutward,
    AssumedInward,
}

struct OpAmpFigures {
    gain_typ: f64,
    gain_min: f64,
    gbw_typ: f64,
    slew_typ: f64,
    slew_min: Option<f64>,
    bias_typ: f64,
    bias_max: f64,
    bias_direction: BiasDirection,
    swing_pos_min: f64,
    swing_neg_min: f64,
    gain_output_endpoints: (f64, f64),
    swing_10k_min: Option<f64>,
}

// upc4558.pdf, printed p. 3, ELECTRICAL CHARACTERISTICS, uPC4558C/G2:
// TA 25 C, rails +/-15 V; AV 100,000 typ / 20,000 min, RL >= 2k, VO +/-10 V;
// IB 60 nA typ / 500 nA max, outward PNP-input note; SR 1 V/us, AV 1;
// swing >= +/-10 V at 2k and >= +/-12 V at 10k.
// Printed p. 5 (PDF p. 7), OPEN LOOP FREQUENCY RESPONSE at +/-15 V and 25 C:
// 0 dB intercept about 3 MHz is a curve-derived anchor, not a guaranteed table limit.
const UPC4558_FIGURES: OpAmpFigures = OpAmpFigures {
    gain_typ: 100_000.0,
    gain_min: 20_000.0,
    gbw_typ: 3e6,
    slew_typ: 1e6,
    slew_min: None,
    bias_typ: 60e-9,
    bias_max: 500e-9,
    bias_direction: BiasDirection::SheetOutward,
    swing_pos_min: 10.0,
    swing_neg_min: 10.0,
    gain_output_endpoints: (-10.0, 10.0),
    swing_10k_min: Some(12.0),
};

// tl081.pdf, printed p. 14, section 5.8 ELECTRICAL CHARACTERISTICS (DC),
// classic TL08xC NS/PS proxy, +/-15 V, 25 C: AOL 200 V/mV typ / 25 V/mV min;
// GBW 3 MHz for NS/PS; IB 65 pA typ / 200 pA max, VO 0 V;
// swing >= +/-10 V at RL >= 2k. Positive bias direction is GS, not a sheet claim.
// Printed p. 16, section 5.9 ELECTRICAL CHARACTERISTICS (AC): SR 20 V/us typ,
// 8 V/us min for C/AC/BC/I, VI 10 V, CL 100 pF, RL 2k, +/-15 V, 25 C.
const TL08X_FIGURES: OpAmpFigures = OpAmpFigures {
    gain_typ: 200_000.0,
    gain_min: 25_000.0,
    gbw_typ: 3e6,
    slew_typ: 20e6,
    slew_min: Some(8e6),
    bias_typ: 65e-12,
    bias_max: 200e-12,
    bias_direction: BiasDirection::AssumedInward,
    swing_pos_min: 10.0,
    swing_neg_min: 10.0,
    gain_output_endpoints: (-10.0, 10.0),
    swing_10k_min: None,
};

// ca3140.pdf, printed pp. 3-4, Electrical Specifications, CA3140, +/-15 V, 25 C:
// p. 3 typical-values table: fT 4.5 MHz, SR 9 V/us (figures 6, 30, 31);
// equipment-design table: |II| 10 pA typ / 50 pA max; its direction is GS here.
// p. 4 continued equipment-design table: AOL 100 kV/V typ / 20 kV/V min,
// note 3, VO -14 to +12 V, RL 2k; VOM+ >= 12 V, |VOM-| >= 14 V, note 4, RL 2k.
const CA3140_FIGURES: OpAmpFigures = OpAmpFigures {
    gain_typ: 100_000.0,
    gain_min: 20_000.0,
    gbw_typ: 4.5e6,
    slew_typ: 9e6,
    slew_min: None,
    bias_typ: 10e-12,
    bias_max: 50e-12,
    bias_direction: BiasDirection::AssumedInward,
    swing_pos_min: 12.0,
    swing_neg_min: 14.0,
    gain_output_endpoints: (-14.0, 12.0),
    swing_10k_min: None,
};

fn opamp_figures(o: &OpAmp, figures: &OpAmpFigures) {
    let Some(ng) = plugin_kit_spice::for_test(o.name) else {
        return;
    };
    let body = format!(
        "Vp vp 0 15\nVn vn 0 -15\nVin p 0 DC 1u AC 1\nVminus n 0 0\nXtest p n out vp vn {}\nRL out 0 2k",
        o.name
    );
    let p = run(&ng, &body, &["op", "ac lin 1 1Meg 1Meg"]);
    let gain = scalar(&p[0], "out") / 1e-6;
    bounded("opamp loaded gain", gain, figures.gain_min, 1e9);
    typical("opamp typical gain", gain, figures.gain_typ, 0.05);
    let a = complex(&p[1], "out", 1)[0];
    typical(
        "opamp gain bandwidth",
        a.0.hypot(a.1) * 1e6,
        figures.gbw_typ,
        0.05,
    );
    // Bias is measured separately with both inputs and the loaded output at 0 V.
    let bias = run(
        &ng,
        &format!(
            "Vp vp 0 15\nVn vn 0 -15\nVin p 0 0\nVminus n 0 0\nXtest p n out vp vn {}\nRL out 0 2k",
            o.name
        ),
        &["op"],
    )
    .remove(0);
    let ib = -scalar(&bias, "i(vin)");
    bounded("opamp bias magnitude", ib.abs(), 0.0, figures.bias_max);
    typical(
        "opamp typical bias magnitude",
        ib.abs(),
        figures.bias_typ,
        0.02,
    );
    match figures.bias_direction {
        BiasDirection::SheetOutward => {
            bounded("opamp outward bias direction", ib, -figures.bias_max, 0.0)
        }
        BiasDirection::AssumedInward => bounded(
            "opamp inward bias direction assumption regression",
            ib,
            0.0,
            figures.bias_max,
        ),
    }
    // Large-signal gain uses the sheet's output endpoints and a 2k load.
    let large = run(&ng, &body, &["dc Vin -.00025 .00025 .000000125"]).remove(0);
    assert_eq!(large.vec("out").len(), 4001);
    let (negative, positive) = figures.gain_output_endpoints;
    let low = crossing(&large, "v-sweep", "out", negative, -0.00025, true);
    let high = crossing(&large, "v-sweep", "out", positive, -0.00025, true);
    bounded(
        "opamp large-signal gain at sheet output endpoints",
        (positive - negative) / (high - low),
        figures.gain_min,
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
        figures.swing_pos_min,
        15.0,
    );
    bounded(
        "opamp negative swing at RL 2k",
        -at(&p, "v-sweep", "out", -20.0),
        figures.swing_neg_min,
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
        if let Some(min) = figures.slew_min {
            bounded("opamp minimum slew", sr, min, 1e9);
        }
        typical("opamp typical slew", sr, figures.slew_typ, 0.03);
    }
    if let Some(min) = figures.swing_10k_min {
        let p = run(
            &ng,
            &format!(
                "Vp vp 0 15\nVn vn 0 -15\nVin p 0 20\nXtest p out out vp vn {}\nRL out 0 10k",
                o.name
            ),
            &["op"],
        )
        .remove(0);
        bounded("opamp swing at RL 10k", scalar(&p, "out"), min, 15.0);
    }
}
#[test]
fn oa4558_gain_bandwidth_slew_swing_and_outward_bias() {
    opamp_figures(&dv::OA4558, &UPC4558_FIGURES);
}
#[test]
fn oatl081_gain_bandwidth_slew_swing_and_bias() {
    opamp_figures(&dv::OATL081, &TL08X_FIGURES);
}
#[test]
fn oatl082_gain_bandwidth_slew_swing_and_bias() {
    opamp_figures(&dv::OATL082, &TL08X_FIGURES);
}
#[test]
fn oaca3140_gain_bandwidth_slew_asymmetric_swing_and_bias() {
    opamp_figures(&dv::OACA3140, &CA3140_FIGURES);
}

#[test]
fn upc339_proxy_response_saturation_sink_and_bias() {
    let Some(ng) = plugin_kit_spice::for_test("upc339") else {
        return;
    };
    // lm339.pdf, printed p. 10, section 6.10 Electrical Characteristics, classic LM339,
    // VCC 5 V, TA 25 C: VOL 150 mV typ / 400 mV max at IOL 4 mA, VID -1 V;
    // IOL >= 6 mA at VOL 1.5 V, VID -1 V; outward IIB 25 nA typ / 250 nA max
    // at VO 1.4 V and zero common-mode input voltage. These are not the B revision's figures.
    let p = run(
        &ng,
        "Vp vp 0 5\nVplus p 0 0\nVminus n 0 1\nIload vp out 4m\nXtest p n out vp 0 UPC339",
        &["op"],
    )
    .remove(0);
    bounded("LM339 proxy VOL at 4 mA", scalar(&p, "out"), 0.0, 0.4);
    typical("LM339 proxy typical VOL", scalar(&p, "out"), 0.150, 0.05);
    let p = run(
        &ng,
        "Vp vp 0 5\nVplus p 0 0\nVminus n 0 0\nVout out 0 1.4\nXtest p n out vp 0 UPC339",
        &["op"],
    )
    .remove(0);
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
    // lm339.pdf, printed p. 12, section 6.14 Switching Characteristics, VCC 5 V,
    // TA 25 C: 1.3 us typ for a 100 mV step, 5 mV overdrive, RL 5.1k to 5 V,
    // total CL 15 pF; note 2 measures the crossing of 1.4 V.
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
    // GS regression for reference translation: the 5 V sheet's saturation anchor is
    // assumed to persist with a shifted common and 15 V supply; it is not a sheet condition.
    let p=run(&ng,"Vp vp 0 0\nVn vn 0 -15\nVplus p vn 0\nVminus n vn 1\nIload vp out 4m\nXtest p n out vp vn UPC339",&["op"]).remove(0);
    typical(
        "comparator shifted-common saturation assumption regression",
        scalar(&p, "out") - scalar(&p, "vn"),
        0.150,
        0.05,
    );
}

struct CmosFigures {
    kind: CmosKind,
    vil: f64,
    vih: f64,
    cin_typ: f64,
    cin_max: f64,
}

// cd4007ub.pdf, printed p. 3-14, STATIC ELECTRICAL CHARACTERISTICS, 25 C, VDD 15 V:
// VIL 2.5 V at VO 13.5 V; VIH 12.5 V at VO 1.5 V;
// IOL/|IOH| 3.4 mA min / 6.8 mA typ at VO 1.5/13.5 V, VIN 15/0 V;
// VOL <= 0.05 V, VOH >= 14.95 V. Printed p. 3-15, DYNAMIC ELECTRICAL
// CHARACTERISTICS: CIN 10 pF typ / 15 pF max for any input.
const CD4007_FIGURES: CmosFigures = CmosFigures {
    kind: CmosKind::Array4007,
    vil: 2.5,
    vih: 12.5,
    cin_typ: 10e-12,
    cin_max: 15e-12,
};

// cd4069ub.pdf, printed pp. 5-6, section 6.6 ELECTRICAL CHARACTERISTICS - STATIC,
// 25 C, VDD 15 V: VIL/VIH 2.5/12.5 V at VO 13.5/1.5 V; IOL/|IOH| 3.4 mA min,
// 6.8 mA typ at VO 1.5/13.5 V, VIN 15/0 V; VOL <= 0.05 V, VOH >= 14.95 V.
// Printed p. 4, section 6.5 ELECTRICAL CHARACTERISTICS: CIN 10 pF typ / 15 pF max.
const CD4069_FIGURES: CmosFigures = CmosFigures {
    kind: CmosKind::Inverter,
    vil: 2.5,
    vih: 12.5,
    cin_typ: 10e-12,
    cin_max: 15e-12,
};

// cd4011b.pdf, printed p. 3-27, STATIC ELECTRICAL CHARACTERISTICS, 25 C, VDD 15 V:
// VIL/VIH 4/11 V at VO 13.5/1.5 V; IOL/|IOH| 3.4 mA min / 6.8 mA typ,
// VO 1.5/13.5 V, VIN 15/0 V; VOL <= 0.05 V, VOH >= 14.95 V.
// Printed p. 3-28, DYNAMIC ELECTRICAL CHARACTERISTICS: CIN 5 pF typ / 7.5 pF max.
const CD4011_FIGURES: CmosFigures = CmosFigures {
    kind: CmosKind::Nand,
    vil: 4.0,
    vih: 11.0,
    cin_typ: 5e-12,
    cin_max: 7.5e-12,
};

fn cmos_instance(m: &Cmos, kind: CmosKind) -> String {
    match kind {
        CmosKind::Array4007 => format!(
            "Xtest unused1 vp b vn unused5 a vn out vn c vp unused12 out vp {}\nR1 unused1 0 1e12\nR5 unused5 0 1e12\nR12 unused12 0 1e12",
            m.name
        ),
        CmosKind::Nand => format!("Xtest a b out vp vn {}", m.name),
        CmosKind::Inverter => format!("Xtest a out vp vn {}", m.name),
    }
}

fn cmos_figures(m: &Cmos, figures: &CmosFigures) {
    let Some(ng) = plugin_kit_spice::for_test(m.name) else {
        return;
    };
    let instance = cmos_instance(m, figures.kind);
    let base =
        format!("Vp vp 0 15\nVn vn 0 0\nVa a vn DC 0 AC 1\nVb b vn 15\nVc c vn 0\n{instance}");

    let p = run(
        &ng,
        &format!("{base}\nRL out vn 200k\nCL out vn 50p"),
        &["dc Va 0 15 .01"],
    )
    .remove(0);
    assert_eq!(p.vec("out").len(), 1501);
    bounded(
        "CMOS output with input at VIL",
        at(&p, "v-sweep", "out", figures.vil),
        13.5,
        15.001,
    );
    bounded(
        "CMOS output with input at VIH",
        at(&p, "v-sweep", "out", figures.vih),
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
    bounded("CMOS Cin maximum", measured, 0.0, figures.cin_max);
    typical("CMOS Cin typical", measured, figures.cin_typ, 0.02);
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
        "CMOS upper protection current assumption regression",
        -scalar(&p, "i(va)"),
        1e-3,
        0.1,
    );
    let body = format!("Vp vp 0 15\nVn vn 0 0\nVa a vn -1\nVb b vn 15\nVc c vn 0\n{instance}");
    let p = run(&ng, &body, &["op"]).remove(0);
    bounded(
        "CMOS lower protection current assumption regression",
        scalar(&p, "i(va)"),
        1e-3,
        0.1,
    );
    if figures.kind == CmosKind::Nand {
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
    cmos_figures(&dv::CD4007, &CD4007_FIGURES);
}
#[test]
fn cd4069_15v_thresholds_drive_loading_and_protection() {
    cmos_figures(&dv::CD4069, &CD4069_FIGURES);
}
#[test]
fn cd4011_15v_thresholds_drive_loading_protection_and_truth_table() {
    cmos_figures(&dv::CD4011, &CD4011_FIGURES);
}

// GS from the archive's generic cards; no sheet supplies these capacitance targets.
// Fixed test literals are passed below so changing CJO cannot move the regression target.
fn diode_assumptions(d: &dv::Diode, current: f64, limits: (f64, f64), assumed_capacitance: f64) {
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
        "generic diode forward drop assumption regression",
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
        "generic diode zero-bias capacitance assumption regression",
        -complex(&p, "i(vtest)", 1)[0].1 / (2.0 * std::f64::consts::PI * 1e3),
        assumed_capacitance,
        0.02,
    );
}
#[test]
fn d1s1555_drop_and_capacitance_assumption_regression() {
    diode_assumptions(&dv::D1S1555, 1e-3, (0.60, 0.65), 4e-12);
}
#[test]
fn gd4_203rd_led_drop_and_capacitance_assumption_regression() {
    diode_assumptions(&dv::DLED, 1e-3, (1.30, 1.38), 5e-12);
}
#[test]
fn avalanche_breakdown_and_capacitance_assumption_regression() {
    diode_assumptions(&dv::DAVALANCHE, 1e-6, (0.65, 0.70), 4e-12);
    let Some(ng) = plugin_kit_spice::for_test("avalanche") else {
        return;
    };
    let p = run(&ng, "Iforce an 0 1u\nDtest an 0 DAVALANCHE", &["op"]).remove(0);
    bounded(
        "generic noise avalanche assumption regression",
        -scalar(&p, "an"),
        7.0,
        7.2,
    );
}

fn null_assumptions(m: &dv::NullPorts) {
    // GS archive law: 0.1 V differential trim implies 1.25 mV correction at +/-15 V.
    let Some(ng) = plugin_kit_spice::for_test(m.name) else {
        return;
    };
    let p=run(&ng,&format!("Vp vp 0 15\nVn vn 0 -15\nVin p 0 0\nVtrim null1 null5 .1\nXtest p out out vp vn null1 null5 {}",m.name),&["op"]).remove(0);
    typical(
        "null coupling assumption regression",
        scalar(&p, "out"),
        1.25e-3,
        0.02,
    );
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
    // GS archive law, no cached sheet: 100 Mohm dark, 3k light at LED current 1 mA,
    // exponent 0.7 and memory 20 ms, measured with 1 V across the photoresistor.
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
        "illuminated conductance assumption regression",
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
        "dark conductance assumption regression",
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
        "20 ms optical state assumption regression",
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

#[test]
fn cd4007_channel_pad_charge_is_an_explicit_assumption() {
    assert_eq!(dv::CD4007.junction_c, 2.5e-12);
    assert_eq!(dv::CD4011.junction_c, 0.);
    assert_eq!(dv::CD4069.junction_c, 0.);
    let card = models::cmos(&dv::CD4007);
    assert!(card.contains("CJO=2.5e-12"));
    for pad in ["p1", "p2", "p4", "p5", "p8", "p9", "p11", "p12", "p13"] {
        assert!(card.contains(&format!("D{pad}hi {pad} vp CD4007_JUNCTION")));
        assert!(card.contains(&format!("D{pad}lo vn {pad} CD4007_JUNCTION")));
    }
    assert!(card.contains("Mn2 p5 g2 p4 vn CD4007_N"));
    assert!(card.contains("Mn3 p12 g3 p9 vn CD4007_N"));
    let assumption = include_str!("../../../docs/circuit/assumptions.md");
    let a30 = assumption
        .lines()
        .find(|line| line.starts_with("| A30 |"))
        .expect("A30");
    for required in [
        "assumed",
        "2.5 pF",
        "VSS",
        "VDD",
        "modelling choice",
        "terminal capacitance",
    ] {
        assert!(a30.contains(required), "missing {required}");
    }
}

#[test]
fn experimental_reset_cards_meet_cached_sheet_rank_capacitance_and_frequency_limits() {
    use ms20_lab::vco2_pulse_study::{Q2SA564S_SHEET_STUDY, Q2SC1685S_SHEET_STUDY};
    let Some(ng) = plugin_kit_spice::for_test("sheet reset study cards") else {
        return;
    };
    // 2SC1685Q.pdf p. 1 and 2SA564-original.pdf p. 101, 25 C.
    // These are experimental S-rank cards. Unspecified storage and reverse operation remain GS.
    for (q, sign, vce, low, high, saturation_current, saturation_base, saturation_max) in [
        (Q2SC1685S_SHEET_STUDY, 1., 10., 290., 460., 0.1, 0.01, 0.5),
        (Q2SA564S_SHEET_STUDY, -1., 5., 260., 520., 0.05, 0.0025, 1.),
    ] {
        let card = models::bjt(&q);
        let p = run(&ng, &format!("{card}Vref ref 0 {}\nIforce 0 c {}\nEservo drive 0 ref c 100k\nVsense drive b 0\nQtest c b 0 {}", sign*vce, sign*0.002, q.name), &["op"]).remove(0);
        typical("sheet VCE", sign * scalar(&p, "c"), vce, 1e-4);
        bounded(
            "sheet S rank",
            sign * 0.002 / scalar(&p, "i(vsense)"),
            low,
            high,
        );
        let p = run(
            &ng,
            &format!(
                "{card}Vc c 0 DC {} AC 1\nQtest c 0 e {}\nRanchor e 0 1e15",
                sign * 10.,
                q.name
            ),
            &["ac lin 1 1Meg 1Meg"],
        )
        .remove(0);
        typical(
            "sheet Cob at 10 V",
            -complex(&p, "i(vc)", 1)[0].1 / (2. * std::f64::consts::PI * 1e6),
            3.5e-12,
            0.02,
        );
        // Both sheets specify fT >= 150 MHz at |IE| 2 mA, |VCB| 10 V.
        // Common-base DC voltage is set directly; emitter is shorted only for AC.
        let p = run(
            &ng,
            &format!(
                "{card}Ie e 0 {}\nVc c 0 DC {}\nVb b 0 DC 0 AC 1\nCe e 0 1\nQtest c b e {}",
                sign * 0.002,
                sign * 10.,
                q.name
            ),
            &["ac lin 1 150Meg 150Meg"],
        )
        .remove(0);
        let ic = complex(&p, "i(vc)", 1)[0];
        let ib = complex(&p, "i(vb)", 1)[0];
        bounded(
            "sheet current gain at 150 MHz",
            ic.0.hypot(ic.1) / ib.0.hypot(ib.1),
            1.,
            2.,
        );
        let p = run(
            &ng,
            &format!(
                "{card}Ic 0 c {}\nIb 0 b {}\nQtest c b 0 {}",
                sign * saturation_current,
                sign * saturation_base,
                q.name
            ),
            &["op"],
        )
        .remove(0);
        bounded(
            "sheet saturation maximum",
            sign * scalar(&p, "c"),
            0.,
            saturation_max,
        );
    }
}
