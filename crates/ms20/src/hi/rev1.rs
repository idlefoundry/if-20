//! FILTER TYPE REV 1 (the two Korg35 filters) and the early VCA at HI, written from their own
//! equations: `docs/realtime/filter-hi.md` gives the derivation, what is exact and what is
//! approximated, with each approximation's measured effect.
//!
//! Three blocks, solved in turn each step: the high-pass, the low-pass (its input the
//! high-pass's output through R108 and R109) and the VCA (its input the low-pass's output).
//! Each block's linear network is reduced once onto its nonlinear devices' controls
//! ([`super::lin`]); each step is the trapezoidal rule, with Newton's method on those controls
//! alone and their analytic Jacobian:
//!
//! - in each Korg35, Q2 and Q3 (the controlled resistors, the full Gummel-Poon equations with
//!   their charges), Q1 (its open emitter makes it one junction, [`OpenEmitter`]) and D9 with
//!   D10 (or D20 with D21) across the op-amp's feedback, as one control;
//! - in the VCA, Q19.
//!
//! The JFET and PNP buffer (Q4, Q5) is its operating point's linearisation, the op-amps their
//! macromodel's linear part (the input stage's `tanh` taken as its slope, the clamps left
//! out), and the control amplifiers (IC12) an exact DC sum, all from the transcription's parts
//! and cards. The shared negative rail C25 is a slow state fed by both filters' currents a
//! step late. Building is not for the audio thread; stepping allocates nothing.

use super::lin::{Lin, Reduced};
use crate::adapt;
use ms20_circuit::devices as md;
use ms20_circuit::part::{Kind, Part, Section};
use ms20_circuit::{Panel, Trims, circuit};
use plugin_kit_circuit::dc::{Init, operating_point_with};
use plugin_kit_circuit::dev::{self, BjtP, Depletion, OpIn};
use plugin_kit_circuit::net::Net;
use std::collections::HashMap;

/// The circuit this model builds: the hardware reference's calibration (D87), FILTER TYPE REV 1
/// and the early VCA, the brief's default.
pub const BUILD: circuit::Build = circuit::Build::REFERENCE_2026_11_06;
pub const TRIMS: Trims = Trims::REFERENCE_2026_11_06;

/// Newton's tolerance on the controls, V: an update this small leaves an error of about its
/// square over twice the junctions' thermal voltage (about 2e-9 V), taken to first order in
/// the outputs; the tolerance study (`newton_tolerance_changes_nothing_measurable`) holds the
/// outputs to a fully converged solve's.
pub const TOL: f64 = 1e-5;
/// Newton's iteration cap a step; reaching it is counted, and every test requires none.
pub const CAP: usize = 40;
/// The largest Newton update a junction takes in one iteration, V.
const LIMIT: f64 = 0.1;

/// The voltages at the blocks' control inputs, V.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Controls {
    pub eg2_vcf: f64,
    pub to_vcf: f64,
    pub eg2_vca: f64,
}

impl Default for Controls {
    fn default() -> Self {
        Self {
            eg2_vcf: 0.0,
            to_vcf: 0.0,
            eg2_vca: 5.0,
        }
    }
}

/// The solver's counts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counters {
    pub steps: u64,
    pub iterations: u64,
    /// Solves that reached [`CAP`].
    pub capped: u64,
    pub most: usize,
}

// --- The devices ---------------------------------------------------------------------------

/// A transistor with its emitter open (each Korg35's Q1): its emitter current is zero, so
/// `cbe (1 / qb + 1 / bf) = cbc / qb` and the base current is
/// `is (e^(v / vt) - 1) (1 / br + 1 / (bf + qb))` at the collector junction's voltage `v`,
/// `qb` the Early factor `1 / (1 - v / vaf)` (the high-injection term, 2e-8 of this current at
/// 30 uA, left out). Its emitter junction follows the collector's at `v + vt ln(bf / (bf + qb))`,
/// so both junctions' charges ride on `v`.
#[derive(Debug, Clone, Copy)]
pub struct OpenEmitter {
    is: f64,
    bf: f64,
    br: f64,
    inv_vaf: f64,
    vt: f64,
    tf: f64,
    tr: f64,
    be: Depletion,
    bc: Depletion,
}

impl OpenEmitter {
    pub fn new(m: &md::Bjt) -> OpenEmitter {
        OpenEmitter {
            is: m.is,
            bf: m.bf,
            br: m.br,
            inv_vaf: if m.vaf.is_finite() && m.vaf > 0.0 {
                1.0 / m.vaf
            } else {
                0.0
            },
            vt: dev::vt(),
            tf: m.tf,
            tr: m.tr,
            be: Depletion::new(m.cje, m.vje, m.mje),
            bc: Depletion::new(m.cjc, m.vjc, m.mjc),
        }
    }

    /// (current, its slope, charge, its slope) at the collector junction's voltage `v`.
    #[inline]
    pub fn eval(&self, v: f64) -> (f64, f64, f64, f64) {
        let ev = libm::exp(v / self.vt);
        let e1 = ev - 1.0;
        let dev_ = ev / self.vt;
        let q1 = 1.0 / (1.0 - v * self.inv_vaf);
        let dq1 = q1 * q1 * self.inv_vaf;
        let s = self.bf + q1;
        let k = 1.0 / self.br + 1.0 / s;
        // GMIN across each junction: in the base current, and in the emitter's balance
        // (which takes back `q1 / (bf + q1)` of the emitter junction's).
        let gm = dev::GMIN * (2.0 - q1 / s);
        let i = self.is * e1 * k + gm * v;
        let g = self.is * (dev_ * k - e1 * dq1 / (s * s)) + gm;
        // The emitter junction: cbe = is e1 bf / (bf + qb), its diffusion charge tf cbe / qb.
        let a = self.bf / s;
        let da = -self.bf * dq1 / (s * s);
        let x = q1 / self.bf;
        // ln(bf / (bf + qb)) = -ln(1 + x), x about 0.006: three terms leave 1e-10 of vt.
        let ln_a = -(x - x * x / 2.0 + x * x * x / 3.0);
        let dln_a = -(1.0 - x + x * x) * dq1 / self.bf;
        let vbe = v + self.vt * ln_a;
        let (qde, cde) = self.be.qc(vbe);
        let (qdc, cdc) = self.bc.qc(v);
        let cbe = self.is * e1 * a;
        let dcbe = self.is * (dev_ * a + e1 * da);
        let q = self.tr * self.is * e1 + qdc + self.tf * cbe / q1 + qde;
        let c = self.tr * self.is * dev_
            + cdc
            + self.tf * (dcbe / q1 - cbe * dq1 / (q1 * q1))
            + cde * (1.0 + self.vt * dln_a);
        (i, g, q, c)
    }
}

/// An antiparallel pair of junction diodes without breakdown or series resistance (D9 with
/// D10, D20 with D21; their 1 ohm RS, a 10 uV drop at the 10 uA they carry, left out):
/// ngspice's diode (`dioload.c`, the cubic below `-3 n vt`, GMIN across each) at `v` less the
/// same at `-v`, with its depletion charge at `m = 1/2` and `vj = 1 V` (the lab's card leaves
/// both to ngspice's defaults) through one square root. `pair_matches_two_kit_diodes` holds
/// it to the kit's diode.
#[derive(Debug, Clone, Copy)]
pub struct DiodePair {
    is: f64,
    vte: f64,
    inv_vte: f64,
    tt: f64,
    cj0: f64,
}

impl DiodePair {
    pub fn new(d: &md::Diode) -> Result<DiodePair, String> {
        if d.bv.is_finite() || d.ibv != 0.0 {
            return Err(format!("{}: a pair with breakdown is not this model", d.name));
        }
        let vte = d.n * dev::vt();
        Ok(DiodePair {
            is: d.is,
            vte,
            inv_vte: 1.0 / vte,
            tt: d.tt,
            cj0: d.cjo,
        })
    }

    /// One diode's (current, conductance, charge, capacitance) at `v`, given `e^(v / vte)`
    /// where `v >= -3 vte`.
    #[inline]
    fn one(&self, v: f64, ev: f64) -> (f64, f64, f64, f64) {
        let (cd, gd) = if v >= -3.0 * self.vte {
            (self.is * (ev - 1.0), self.is * ev * self.inv_vte)
        } else {
            let arg = 3.0 * self.vte / (v * std::f64::consts::E);
            let arg3 = arg * arg * arg;
            (-self.is * (1.0 + arg3), self.is * 3.0 * arg3 / v)
        };
        let (cd, gd) = (cd + dev::GMIN * v, gd + dev::GMIN);
        // Depletion at pb 1, m 1/2, fc 1/2.
        let (qd, cdep) = if v < 0.5 {
            let arg = 1.0 - v;
            let sq = arg.sqrt();
            (2.0 * self.cj0 * (1.0 - sq), self.cj0 / sq)
        } else {
            // The linear extension above fc pb (f1 = 2 (1 - sqrt(1/2)), f2 = (1/2)^1.5,
            // f3 = 1 - fc (1 + m) = 1/4).
            let f1 = 2.0 * (1.0 - std::f64::consts::FRAC_1_SQRT_2);
            let czf2 = self.cj0 / (0.5 * std::f64::consts::FRAC_1_SQRT_2);
            (
                self.cj0 * f1 + czf2 * (0.25 * (v - 0.5) + 0.25 * (v * v - 0.25)),
                czf2 * (0.25 + 0.5 * v),
            )
        };
        (cd, gd, self.tt * cd + qd, self.tt * gd + cdep)
    }

    /// The pair's (current, conductance, charge, capacitance) at `v` across it.
    #[inline]
    pub fn eval(&self, v: f64) -> (f64, f64, f64, f64) {
        let lim = -3.0 * self.vte;
        let (ea, eb) = if v >= -lim || v <= lim {
            // One side is on the cubic: one exponential.
            let e = libm::exp(v.abs() * self.inv_vte);
            if v >= 0.0 { (e, 0.0) } else { (0.0, e) }
        } else {
            let e = libm::exp(v * self.inv_vte);
            (e, 1.0 / e)
        };
        let a = self.one(v, ea);
        let b = self.one(-v, eb);
        (a.0 - b.0, a.1 + b.1, a.2 - b.2, a.3 + b.3)
    }
}

/// The Korg35 block's devices: Q2 and Q3 (controls `[vbe, vbc]` each), Q1 and the diode pair.
#[derive(Debug, Clone)]
pub struct Korg35Devices {
    q2: BjtP,
    q3: BjtP,
    q1: OpenEmitter,
    d: DiodePair,
    /// The charges' companion factor and histories `[qbe2, qbc2, qbe3, qbc3, q1, qd]`.
    c: f64,
    hq: [f64; 6],
    q: [f64; 6],
    dq: [[f64; 2]; 6],
}

/// The VCA's device: Q19.
#[derive(Debug, Clone)]
pub struct VcaDevices {
    q19: BjtP,
    c: f64,
    hq: [f64; 2],
    q: [f64; 2],
    dq: [[f64; 2]; 2],
}

/// A block's nonlinear devices: their terminal currents `y` (static and charge companions)
/// at the controls `p`, and `dy/dp`.
pub trait Devices<const P: usize> {
    /// The Jacobian's diagonal blocks (first control, size): `dy/dp` is zero elsewhere.
    const BLOCKS: &'static [(usize, usize)];
    fn eval(&mut self, p: &[f64; P], y: &mut [f64; P], f: &mut [[f64; P]; P]);
    /// Takes the solution `p - dp` (to first order from the last evaluation) into the charges'
    /// histories.
    fn commit(&mut self, dp: &[f64; P]);
    /// The histories at rest at `p` (a DC operating point).
    fn rest(&mut self, p: &[f64; P]);
}

/// One transistor's outputs `[ic - iqbc, ib + iqbe + iqbc]` and their Jacobian at controls
/// `at` of `p`, charges at `qi` of the histories.
#[inline]
#[allow(clippy::too_many_arguments)]
fn bjt_into<const P: usize>(
    m: &BjtP,
    c: f64,
    hq: &[f64],
    q: &mut [f64],
    dq: &mut [[f64; 2]],
    p: &[f64; P],
    at: usize,
    y: &mut [f64; P],
    f: &mut [[f64; P]; P],
) {
    let (mut out, mut jac) = ([0.0; 4], [0.0; 8]);
    m.eval(&p[at..at + 2], &mut out, &mut jac);
    let iqbe = c * out[2] - hq[0];
    let iqbc = c * out[3] - hq[1];
    y[at] = out[0] - iqbc;
    y[at + 1] = out[1] + iqbe + iqbc;
    f[at][at] = jac[0] - c * jac[6];
    f[at][at + 1] = jac[1] - c * jac[7];
    f[at + 1][at] = jac[2] + c * (jac[4] + jac[6]);
    f[at + 1][at + 1] = jac[3] + c * (jac[5] + jac[7]);
    q[0] = out[2];
    q[1] = out[3];
    dq[0] = [jac[4], jac[5]];
    dq[1] = [jac[6], jac[7]];
}

impl Devices<6> for Korg35Devices {
    const BLOCKS: &'static [(usize, usize)] = &[(0, 2), (2, 2), (4, 1), (5, 1)];
    #[inline]
    fn eval(&mut self, p: &[f64; 6], y: &mut [f64; 6], f: &mut [[f64; 6]; 6]) {
        let c = self.c;
        bjt_into(
            &self.q2,
            c,
            &self.hq[0..2],
            &mut self.q[0..2],
            &mut self.dq[0..2],
            p,
            0,
            y,
            f,
        );
        bjt_into(
            &self.q3,
            c,
            &self.hq[2..4],
            &mut self.q[2..4],
            &mut self.dq[2..4],
            p,
            2,
            y,
            f,
        );
        let (i, g, q, cq) = self.q1.eval(p[4]);
        y[4] = i + c * q - self.hq[4];
        f[4][4] = g + c * cq;
        self.q[4] = q;
        self.dq[4] = [cq, 0.0];
        // The pair: D9 (or D21) forward at +v, D10 (or D20) at -v.
        let (i, g, q, cq) = self.d.eval(p[5]);
        y[5] = i + c * q - self.hq[5];
        f[5][5] = g + c * cq;
        self.q[5] = q;
        self.dq[5] = [cq, 0.0];
    }

    fn commit(&mut self, dp: &[f64; 6]) {
        // Each charge's controls: Q2's two, Q3's two, then one each.
        let at = [0, 0, 2, 2, 4, 5];
        for i in 0..6 {
            let j = at[i];
            let mut q = self.q[i] - self.dq[i][0] * dp[j];
            if i < 4 {
                q -= self.dq[i][1] * dp[j + 1];
            }
            self.hq[i] = 2.0 * self.c * q - self.hq[i];
        }
    }

    fn rest(&mut self, p: &[f64; 6]) {
        let (mut y, mut f) = ([0.0; 6], [[0.0; 6]; 6]);
        self.eval(p, &mut y, &mut f);
        for i in 0..6 {
            self.hq[i] = self.c * self.q[i];
        }
    }
}

impl Devices<2> for VcaDevices {
    const BLOCKS: &'static [(usize, usize)] = &[(0, 2)];
    #[inline]
    fn eval(&mut self, p: &[f64; 2], y: &mut [f64; 2], f: &mut [[f64; 2]; 2]) {
        bjt_into(
            &self.q19,
            self.c,
            &self.hq,
            &mut self.q,
            &mut self.dq,
            p,
            0,
            y,
            f,
        );
    }

    fn commit(&mut self, dp: &[f64; 2]) {
        for i in 0..2 {
            let q = self.q[i] - self.dq[i][0] * dp[0] - self.dq[i][1] * dp[1];
            self.hq[i] = 2.0 * self.c * q - self.hq[i];
        }
    }

    fn rest(&mut self, p: &[f64; 2]) {
        let (mut y, mut f) = ([0.0; 2], [[0.0; 2]; 2]);
        self.eval(p, &mut y, &mut f);
        for i in 0..2 {
            self.hq[i] = self.c * self.q[i];
        }
    }
}

// --- A block's step ------------------------------------------------------------------------

/// A block's reduced equations at fixed size: `S` capacitors, `P` controls, `U` inputs (the
/// constant first), `O` outputs.
#[derive(Debug, Clone)]
pub struct Block<const S: usize, const P: usize, const U: usize, const O: usize> {
    ap: [[f64; S]; P],
    bp: [[f64; U]; P],
    k: [[f64; P]; P],
    phi: [[f64; S]; S],
    gam: [[f64; U]; S],
    psi: [[f64; P]; S],
    ao: [[f64; S]; O],
    bo: [[f64; U]; O],
    ko: [[f64; P]; O],
    pub h: [f64; S],
    /// The histories the last step started from (for reading its nodes).
    pub h_prev: [f64; S],
    /// The last two solutions, for the next step's start.
    pub p1: [f64; P],
    p2: [f64; P],
    /// The last step's device outputs, for diagnostics.
    pub y: [f64; P],
}

fn rows<const R: usize, const C: usize>(m: &plugin_kit_circuit::la::Mat) -> [[f64; C]; R] {
    assert_eq!((m.rows, m.cols), (R, C), "block size");
    std::array::from_fn(|i| std::array::from_fn(|j| m[(i, j)]))
}

impl<const S: usize, const P: usize, const U: usize, const O: usize> Block<S, P, U, O> {
    pub fn new(r: &Reduced) -> Block<S, P, U, O> {
        let ac: [[f64; S]; S] = rows(&r.ac);
        let bc: [[f64; U]; S] = rows(&r.bc);
        let kc: [[f64; P]; S] = rows(&r.kc);
        assert_eq!(r.gcap.len(), S);
        Block {
            ap: rows(&r.ap),
            bp: rows(&r.bp),
            k: rows(&r.k),
            phi: std::array::from_fn(|i| {
                std::array::from_fn(|j| 2.0 * r.gcap[i] * ac[i][j] - if i == j { 1.0 } else { 0.0 })
            }),
            gam: std::array::from_fn(|i| std::array::from_fn(|j| 2.0 * r.gcap[i] * bc[i][j])),
            psi: std::array::from_fn(|i| std::array::from_fn(|j| 2.0 * r.gcap[i] * kc[i][j])),
            ao: rows(&r.ao),
            bo: rows(&r.bo),
            ko: rows(&r.ko),
            h: [0.0; S],
            h_prev: [0.0; S],
            p1: [0.0; P],
            p2: [0.0; P],
            y: [0.0; P],
        }
    }

    /// The same block with new equations (a pot moved), its state kept: each capacitor's
    /// history is its own voltage and current, whatever the network around it.
    pub fn retarget(&mut self, r: &Reduced) {
        let mut b = Block::new(r);
        b.h = self.h;
        b.p1 = self.p1;
        b.p2 = self.p2;
        b.y = self.y;
        *self = b;
    }

    /// One step at inputs `u`: Newton's method on the controls, then the outputs and the
    /// histories.
    #[inline]
    pub fn step<D: Devices<P>>(&mut self, d: &mut D, u: &[f64; U], n: &mut Counters) -> [f64; O] {
        let mut p0 = [0.0; P];
        for i in 0..P {
            let mut s = 0.0;
            for j in 0..S {
                s += self.ap[i][j] * self.h[j];
            }
            for j in 0..U {
                s += self.bp[i][j] * u[j];
            }
            p0[i] = s;
        }
        let mut p: [f64; P] = std::array::from_fn(|i| 2.0 * self.p1[i] - self.p2[i]);
        let (mut y, mut f) = ([0.0; P], [[0.0; P]; P]);
        let mut it = 0;
        loop {
            d.eval(&p, &mut y, &mut f);
            it += 1;
            let mut r = [0.0; P];
            let mut jm = [[0.0; P]; P];
            for i in 0..P {
                let mut s = p[i] - p0[i];
                for l in 0..P {
                    s -= self.k[i][l] * y[l];
                }
                r[i] = s;
                // `I - K dy/dp`, each column through its device's block alone.
                for &(at, n) in D::BLOCKS {
                    for j in at..at + n {
                        let mut s = if i == j { 1.0 } else { 0.0 };
                        for l in at..at + n {
                            s -= self.k[i][l] * f[l][j];
                        }
                        jm[i][j] = s;
                    }
                }
            }
            solve(&mut jm, &mut r);
            let big = r.iter().fold(0.0f64, |m, v| m.max(v.abs()));
            if big > LIMIT {
                let s = LIMIT / big;
                r.iter_mut().for_each(|v| *v *= s);
            }
            for i in 0..P {
                p[i] -= r[i];
            }
            if big <= TOL || it >= CAP || !big.is_finite() {
                if big > TOL || !big.is_finite() {
                    n.capped += 1;
                }
                for &(at, n) in D::BLOCKS {
                    for i in at..at + n {
                        let mut s = 0.0;
                        for j in at..at + n {
                            s += f[i][j] * r[j];
                        }
                        y[i] -= s;
                    }
                }
                d.commit(&r);
                break;
            }
        }
        n.steps += 1;
        n.iterations += it as u64;
        n.most = n.most.max(it);
        let mut o = [0.0; O];
        for (i, o) in o.iter_mut().enumerate() {
            let mut s = 0.0;
            for j in 0..S {
                s += self.ao[i][j] * self.h[j];
            }
            for j in 0..U {
                s += self.bo[i][j] * u[j];
            }
            for j in 0..P {
                s += self.ko[i][j] * y[j];
            }
            *o = s;
        }
        let mut h = [0.0; S];
        for (i, h) in h.iter_mut().enumerate() {
            let mut s = 0.0;
            for j in 0..S {
                s += self.phi[i][j] * self.h[j];
            }
            for j in 0..U {
                s += self.gam[i][j] * u[j];
            }
            for j in 0..P {
                s += self.psi[i][j] * y[j];
            }
            *h = s;
        }
        self.h_prev = self.h;
        self.h = h;
        self.p2 = self.p1;
        self.p1 = p;
        self.y = y;
        o
    }
}

/// Solves `a x = b` in place (`b` becomes `x`), partial pivoting.
#[inline]
fn solve<const P: usize>(a: &mut [[f64; P]; P], b: &mut [f64; P]) {
    for k in 0..P {
        let mut piv = k;
        let mut best = a[k][k].abs();
        for i in k + 1..P {
            if a[i][k].abs() > best {
                best = a[i][k].abs();
                piv = i;
            }
        }
        if piv != k {
            a.swap(k, piv);
            b.swap(k, piv);
        }
        let inv = 1.0 / a[k][k];
        for i in k + 1..P {
            let m = a[i][k] * inv;
            if m != 0.0 {
                for j in k + 1..P {
                    a[i][j] -= m * a[k][j];
                }
                b[i] -= m * b[k];
            }
        }
    }
    for i in (0..P).rev() {
        let mut s = b[i];
        for j in i + 1..P {
            s -= a[i][j] * b[j];
        }
        b[i] = s / a[i][i];
    }
}

// --- Building the blocks from the transcription --------------------------------------------

/// The parts of the three sections, each taken by its reference once per block.
struct Parts<'a> {
    all: &'a [Part],
}

impl<'a> Parts<'a> {
    /// The part `name` (`R100`, or `IC9.R1` inside a package) of `section`.
    fn get(&self, section: Section, name: &str) -> Result<&'a Part, String> {
        let (instance, refdes) = name.split_once('.').unwrap_or(("", name));
        self.all
            .iter()
            .find(|p| {
                p.section == section
                    && p.refdes.eq_ignore_ascii_case(refdes)
                    && p.instance.eq_ignore_ascii_case(instance)
            })
            .or_else(|| {
                // An op-amp half's reference carries its letter (`IC8.b`).
                self.all
                    .iter()
                    .find(|p| p.section == section && p.instance.is_empty() && p.refdes == name)
            })
            .ok_or_else(|| format!("no part {name} in {}", section.id()))
    }
}

/// The kit's element name for a part (`hp_ic9_q2`), so internal nodes carry the kit's names.
fn element(p: &Part) -> String {
    let refdes = if p.instance.is_empty() {
        p.refdes.clone()
    } else {
        format!("{}_{}", p.instance, p.refdes)
    };
    let s: String = refdes
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect::<String>()
        .to_lowercase();
    format!("{}_{s}", p.section.id())
}

fn bjt_card(name: &str) -> Result<&'static md::Bjt, String> {
    md::BJTS
        .iter()
        .copied()
        .find(|m| m.name == name)
        .ok_or_else(|| format!("no transistor card {name}"))
}

/// A linear part of the network: resistors, capacitors, pots and trimmers at their halves,
/// links, and op-amps as their macromodel's linear part.
fn linear(l: &mut Lin, p: &Part) -> Result<(), String> {
    let n = &p.nodes;
    match p.kind {
        Kind::R(v) | Kind::Link(v) => l.r(&n[0], &n[1], v),
        Kind::C(v) | Kind::Ce(v) => l.c(&p.refdes, &n[0], &n[1], v),
        Kind::Pot { r, pos, .. } | Kind::Trim { r, pos } => {
            let (up, lo) = adapt::pot_halves(r, pos).map_err(|e| format!("{}: {e}", p.refdes))?;
            l.r(&n[0], &n[1], up);
            l.r(&n[1], &n[2], lo);
        }
        Kind::OpAmp(model) => {
            let card = md::OPAMPS
                .iter()
                .copied()
                .find(|m| m.name == model)
                .ok_or_else(|| format!("no op-amp card {model}"))?;
            let input = OpIn::new(&adapt::opamp(card));
            let x = format!("x_{}#x", element(p));
            let (plus, minus, out) = (&n[0], &n[1], &n[2]);
            // Each input's bias current, out of the input (`ib` signed as the lab writes it).
            l.inj(plus, 0, -card.ib);
            l.inj(minus, 0, -card.ib);
            l.vccs(&x, "0", plus, minus, input.gm);
            l.r(&x, "0", card.a0 / input.gm);
            l.c(
                &format!("{}.Cx", p.refdes),
                &x,
                "0",
                input.gm / (2.0 * std::f64::consts::PI * card.gbw),
            );
            l.vccs(out, "0", &x, out, 1.0 / card.rout);
        }
        _ => return Err(format!("{} is not a linear part", p.refdes)),
    }
    Ok(())
}

/// A transistor's series resistances to internal nodes named as the kit names them; returns
/// (collector, base, emitter) as the junctions see them.
fn internal(l: &mut Lin, p: &Part, m: &md::Bjt) -> [String; 3] {
    internal_of(l, p, m, true)
}

/// As [`internal`], the emitter's resistance left out when `emitter` is false (an open
/// emitter carries no current).
fn internal_of(l: &mut Lin, p: &Part, m: &md::Bjt, emitter: bool) -> [String; 3] {
    let el = element(p);
    let mut at = |node: &str, r: f64, tag: &str| {
        if r > 0.0 {
            let i = format!("q_{el}#{tag}");
            l.r(node, &i, r);
            i
        } else {
            node.to_string()
        }
    };
    [
        at(&p.nodes[0], m.rc, "collector"),
        at(&p.nodes[1], m.rb, "base"),
        if emitter {
            at(&p.nodes[2], m.re, "emitter")
        } else {
            p.nodes[2].clone()
        },
    ]
}

/// A transistor whose junctions are Newton's controls: `[vbe, vbc]` and its outputs
/// `[ic, ib]` (with their charges' currents).
fn bjt_port(l: &mut Lin, p: &Part) -> Result<BjtP, String> {
    let Kind::Q(name) = p.kind else {
        return Err(format!("{} is not a transistor", p.refdes));
    };
    let m = bjt_card(name)?;
    let [c, b, e] = internal(l, p, m);
    l.port(&b, &e);
    l.port(&b, &c);
    l.out(&[(&c, -1.0), (&e, 1.0)]);
    l.out(&[(&b, -1.0), (&e, 1.0)]);
    Ok(BjtP::new(&adapt::bjt(m)))
}

/// The kit's network of the three sections at `panel`, with its operating point: the
/// starting state, and the point the buffers are linearised at.
struct Point {
    net: Net,
    x: Vec<f64>,
    u: Vec<f64>,
    names: HashMap<String, usize>,
}

impl Point {
    fn new(typed: &[Part], controls: Controls) -> Result<Point, String> {
        let mut parts = adapt::parts(typed)?;
        let sources = ["mixed", "eg2_vcf", "to_vcf", "eg2_vca"];
        let inputs: Vec<String> = sources
            .iter()
            .map(|s| adapt::drive(&mut parts, s))
            .collect();
        let names: Vec<&str> = inputs.iter().map(String::as_str).collect();
        let net = Net::build(&parts, &adapt::opts(&names), &adapt::circuit());
        let u = vec![1.0, 0.0, controls.eg2_vcf, controls.to_vcf, controls.eg2_vca];
        let op = operating_point_with(&net, &u, Init::Junctions)?;
        if op.x.iter().any(|v| !v.is_finite()) {
            return Err("non-finite operating point".into());
        }
        let names = net
            .names
            .iter()
            .enumerate()
            .map(|(i, n)| (n.clone(), i))
            .collect();
        Ok(Point {
            net,
            x: op.x,
            u,
            names,
        })
    }

    /// A node's voltage (ground, the rails and the bench's sources included).
    fn v(&self, name: &str) -> Result<f64, String> {
        if name == "0" {
            return Ok(0.0);
        }
        if let Some(&(_, v)) = circuit::RAILS.iter().find(|(n, _)| *n == name) {
            return Ok(v);
        }
        if let Some(k) = self.net.input(name) {
            return Ok(self.u[k]);
        }
        self.names
            .get(name)
            .map(|&i| self.x[i])
            .ok_or_else(|| format!("no node {name} at the operating point"))
    }

    /// A linear form of the kit's unknowns and inputs as (node name, coefficient) terms.
    fn form(&self, lin: &plugin_kit_circuit::net::Lin) -> Vec<(String, f64)> {
        let mut t: Vec<(String, f64)> = lin
            .x
            .iter()
            .map(|&(i, c)| (self.net.names[i].clone(), c))
            .collect();
        for &(k, c) in &lin.u {
            if k == 0 {
                t.push(("1".into(), c));
            } else {
                t.push((self.net.inputs[k].clone(), c));
            }
        }
        t
    }

    /// The device of `part` (and `role`) linearised at the operating point into `l`: each
    /// static output `y0 + J (v - v0)` as transconductances and a constant current. Its
    /// charges are left to the caller. Returns (controls, charges, charge Jacobian).
    fn linearise(&self, l: &mut Lin, part: &Part, role: &str) -> Result<LinearDevice, String> {
        let refdes = if part.instance.is_empty() {
            part.refdes.clone()
        } else {
            format!("{}_{}", part.instance, part.refdes)
        };
        let e = self
            .net
            .elems
            .iter()
            .find(|e| {
                e.section == part.section.id()
                    && e.refdes.eq_ignore_ascii_case(&refdes)
                    && e.role.0 == role
            })
            .ok_or_else(|| format!("no element {refdes} in the kit's network"))?;
        let (nv, ns, nq) = e.dev.shape();
        let v0: Vec<f64> = e.ctrl.iter().map(|c| c.eval(&self.x, &self.u)).collect();
        let (mut out, mut jac) = (vec![0.0; ns + nq], vec![0.0; (ns + nq) * nv]);
        e.dev.eval(&v0, &mut out, &mut jac);
        let forms: Vec<Vec<(String, f64)>> = e.ctrl.iter().map(|c| self.form(c)).collect();
        for j in 0..ns {
            for &(node, coef) in &e.inj[j] {
                let to = self.net.names[node].clone();
                // coef (y0 - J v0) as a constant, coef J_k (form_k) as transconductances.
                let mut constant = out[j];
                for k in 0..nv {
                    constant -= jac[j * nv + k] * v0[k];
                }
                l.inj(&to, 0, coef * constant);
                for k in 0..nv {
                    let g = coef * jac[j * nv + k];
                    for (name, a) in &forms[k] {
                        if name == "1" {
                            l.inj(&to, 0, g * a);
                        } else {
                            l.vccs(&to, "0", name, "0", g * a);
                        }
                    }
                }
            }
        }
        Ok(LinearDevice {
            charge: out[ns..].to_vec(),
            dcharge: jac[ns * nv..].to_vec(),
            nv,
        })
    }
}

struct LinearDevice {
    #[allow(dead_code)]
    charge: Vec<f64>,
    dcharge: Vec<f64>,
    nv: usize,
}

/// Which Korg35: its section, package, amplifier, diodes (forward at the amplifier's output
/// first), the capacitor at pin 5, and its control and rail parts (left to [`fc`] and the
/// shared rail).
struct Korg35 {
    section: Section,
    ic: &'static str,
    amp: &'static str,
    diodes: [&'static str; 2],
    /// Every linear part of the block, besides the package's and the amplifier.
    linear: &'static [&'static str],
    /// Parts of other sections the block's nodes see: (section, reference).
    borrowed: &'static [(Section, &'static str)],
    inputs: [&'static str; 3],
    out: &'static str,
}

const HP: Korg35 = Korg35 {
    section: Section::HighPass,
    ic: "IC9",
    amp: "IC8.b",
    diodes: ["D9", "D10"],
    linear: &[
        "R105", "R103", "R100", "R104", "C15", "C26", "R107", "R106", "C27", "R99", "C16", "R101",
        "C14", "R92", "VR19", "R108", "R109",
    ],
    borrowed: &[],
    inputs: ["mixed", "hp_fc", "filter_negative"],
    out: "hp_out",
};
const LP: Korg35 = Korg35 {
    section: Section::LowPass,
    ic: "IC10",
    amp: "IC11.a",
    diodes: ["D21", "D20"],
    linear: &[
        "R115", "R112", "C28", "C29", "R111", "R113", "C30", "R117", "C31", "R116", "C32", "R127",
        "VR22",
    ],
    borrowed: &[
        (Section::HighPass, "R108"),
        (Section::HighPass, "R109"),
        (Section::VcaOutput, "R123"),
        (Section::VcaOutput, "R121"),
    ],
    inputs: ["hp_out", "lp_fc", "filter_negative"],
    out: "lp_out",
};

/// The parts each filter's control sum (IC12) is built from, and the shared rail's.
pub const HP_CONTROL: [&str; 13] = [
    "R93", "R96", "R98", "IC12.a", "VR20", "R91", "VR7", "R76", "VR17", "R78", "VR18", "R79",
    "J14.normal",
];
pub const LP_CONTROL: [&str; 13] = [
    "R94", "R95", "R97", "IC12.b", "VR21", "R129", "VR8", "R128", "VR24", "R130", "VR23", "R131",
    "J21.normal",
];
pub const RAIL: [&str; 2] = ["R110", "C25"];
pub const VCA_LINEAR: [&str; 15] = [
    "R123", "R121", "IC11.b", "R124", "R125", "R122", "R120", "C35", "R118", "C34", "C33", "R119",
    "VOLUME_UNNUMBERED", "R42", "R47",
];
/// The VCA's parts left out: D22, whose anode is J22's open tip (no current, no charge path).
pub const VCA_OPEN: [&str; 1] = ["D22"];

/// The buffer (R4 to R6, the JFET and the PNP with their series resistances) linearised into
/// `l`; returns the JFET's linearisation.
fn buffer(l: &mut Lin, parts: &Parts, k: &Korg35, point: &Point) -> Result<LinearDevice, String> {
    let ic = |r: &str| format!("{}.{r}", k.ic);
    for r in ["R4", "R5", "R6"] {
        linear(l, parts.get(k.section, &ic(r))?)?;
    }
    let q4 = parts.get(k.section, &ic("Q4"))?;
    let q5 = parts.get(k.section, &ic("Q5"))?;
    let Kind::J(jname) = q4.kind else {
        return Err("Q4 is not a JFET".into());
    };
    let jcard = md::JFETS
        .iter()
        .copied()
        .find(|m| m.name == jname)
        .ok_or("no JFET card")?;
    let el4 = element(q4);
    if let Some(o) = jcard.ohmic() {
        l.r(&q4.nodes[0], &format!("x_{el4}#drain"), o.rd);
        l.r(&q4.nodes[2], &format!("x_{el4}#source"), o.rs);
    }
    let jfet = point.linearise(l, q4, "")?;
    let Kind::Q(q5name) = q5.kind else {
        return Err("Q5 is not a transistor".into());
    };
    internal(l, q5, bjt_card(q5name)?);
    point.linearise(l, q5, "")?;
    Ok(jfet)
}

/// A Korg35 block's network and its devices, with its reads: the output, and the current it
/// takes from the shared rail.
fn korg35_lin(
    parts: &Parts,
    k: &Korg35,
    point: &Point,
    c: f64,
) -> Result<(Lin, Korg35Devices), String> {
    let mut l = Lin::new(&k.inputs);
    l.fixed("vp", 15.0);
    l.fixed("vn", -15.0);
    for name in k.linear {
        linear(&mut l, parts.get(k.section, name)?)?;
    }
    for &(section, name) in k.borrowed {
        linear(&mut l, parts.get(section, name)?)?;
    }
    linear(&mut l, parts.get(k.section, k.amp)?)?;
    let ic = |r: &str| format!("{}.{r}", k.ic);
    for r in ["R1", "R2", "R3"] {
        linear(&mut l, parts.get(k.section, &ic(r))?)?;
    }
    // Controls in order: Q2's, Q3's, Q1's, the diodes'.
    let q2 = bjt_port(&mut l, parts.get(k.section, &ic("Q2"))?)?;
    let q3 = bjt_port(&mut l, parts.get(k.section, &ic("Q3"))?)?;
    let q1p = parts.get(k.section, &ic("Q1"))?;
    let Kind::Q(q1name) = q1p.kind else {
        return Err("Q1 is not a transistor".into());
    };
    let q1m = bjt_card(q1name)?;
    let [c1, b1, _] = internal_of(&mut l, q1p, q1m, false);
    l.port(&b1, &c1);
    l.out(&[(&b1, -1.0), (&c1, 1.0)]);
    let dp = parts.get(k.section, k.diodes[0])?;
    let dr = parts.get(k.section, k.diodes[1])?;
    let Kind::D(dname) = dp.kind else {
        return Err("not a diode".into());
    };
    if dr.kind != dp.kind || dr.nodes[0] != dp.nodes[1] || dr.nodes[1] != dp.nodes[0] {
        return Err("the limiting diodes are not an antiparallel pair".into());
    }
    let dcard = md::DIODES
        .iter()
        .copied()
        .find(|m| m.name == dname)
        .ok_or("no diode card")?;
    l.port(&dp.nodes[0], &dp.nodes[1]);
    l.out(&[(&dp.nodes[0], -1.0), (&dp.nodes[1], 1.0)]);
    let jfet = buffer(&mut l, parts, k, point)?;
    // The JFET's gate charges at their operating point's capacitance, seen from pin 5: each in
    // series with a terminal that follows the gate (the source almost wholly), so to ground
    // as `C (1 - follow)`.
    let q4 = parts.get(k.section, &ic("Q4"))?;
    let gate = q4.nodes[1].clone();
    let follow = {
        let mut t = Lin::new(&[gate.as_str(), "filter_negative"]);
        t.fixed("vp", 15.0);
        t.fixed("vn", -15.0);
        // The amplifier's input at pin 7 (its bias current only).
        let amp = parts.get(k.section, k.amp)?;
        let card = md::OPAMPS
            .iter()
            .copied()
            .find(|m| matches!(amp.kind, Kind::OpAmp(n) if n == m.name))
            .ok_or("no op-amp card")?;
        t.inj(&amp.nodes[0], 0, -card.ib);
        let j = buffer(&mut t, parts, k, point)?;
        let el4 = element(q4);
        t.read(&[(&format!("x_{el4}#source"), 1.0)]);
        t.read(&[(&format!("x_{el4}#drain"), 1.0)]);
        let r = t.reduce(0.0).map_err(|e| format!("{} buffer: {e}", k.ic))?;
        let _ = j;
        [r.bo[(0, 1)], r.bo[(1, 1)]]
    };
    let cgs = jfet.dcharge[0];
    let cgd = jfet.dcharge[jfet.nv + 1];
    l.c(
        &format!("{}.Cgate", k.ic),
        &gate,
        "0",
        cgs * (1.0 - follow[0]) + cgd * (1.0 - follow[1]),
    );
    let fneg = "filter_negative";
    l.read(&[(k.out, 1.0)]);
    let r105 = parts.get(k.section, if k.ic == "IC9" { "R105" } else { "R115" })?;
    let r6 = parts.get(k.section, &ic("R6"))?;
    let (Kind::R(ra), Kind::R(rb)) = (&r105.kind, &r6.kind) else {
        return Err("rail resistors".into());
    };
    let other = |p: &Part| {
        if p.nodes[0] == fneg {
            p.nodes[1].clone()
        } else {
            p.nodes[0].clone()
        }
    };
    let (na, nb) = (other(r105), other(r6));
    // The current the block takes from the shared rail, positive into the rail's node.
    l.read(&[
        (&na, 1.0 / ra),
        (fneg, -1.0 / ra),
        (&nb, 1.0 / rb),
        (fneg, -1.0 / rb),
    ]);
    let devices = Korg35Devices {
        q2,
        q3,
        q1: OpenEmitter::new(q1m),
        d: DiodePair::new(dcard)?,
        c,
        hq: [0.0; 6],
        q: [0.0; 6],
        dq: [[0.0; 2]; 6],
    };
    Ok((l, devices))
}

/// The VCA block's network and Q19; its read is SIGNAL OUT.
fn vca_lin(parts: &Parts, c: f64) -> Result<(Lin, VcaDevices), String> {
    let mut l = Lin::new(&["lp_out", "eg2_vca"]);
    l.fixed("vp", 15.0);
    l.fixed("vn", -15.0);
    for name in VCA_LINEAR {
        linear(&mut l, parts.get(Section::VcaOutput, name)?)?;
    }
    let q19 = bjt_port(&mut l, parts.get(Section::VcaOutput, "Q19")?)?;
    l.read(&[("signal_output", 1.0)]);
    Ok((
        l,
        VcaDevices {
            q19,
            c,
            hq: [0.0; 2],
            q: [0.0; 2],
            dq: [[0.0; 2]; 2],
        },
    ))
}

/// A filter's control voltage at its Korg35's pin 1 (IC12's output) as
/// `[constant, per volt of eg2_vcf, per volt of to_vcf]`: the summing network and IC12 at DC
/// (its macromodel's linear part; its output's 75 ohm, divided by its loop gain, against R1's
/// load moves it microvolts, left out).
fn fc(parts: &Parts, section: Section, list: &[&str]) -> Result<[f64; 3], String> {
    let mut l = Lin::new(&["eg2_vcf", "to_vcf"]);
    l.fixed("vp", 15.0);
    l.fixed("vn", -15.0);
    for name in list {
        linear(&mut l, parts.get(section, name)?)?;
    }
    let out = if section == Section::HighPass {
        "hp_fc"
    } else {
        "lp_fc"
    };
    l.read(&[(out, 1.0)]);
    let r = l.reduce(0.0).map_err(|e| format!("{} control: {e}", section.id()))?;
    Ok([r.bo[(0, 0)], r.bo[(0, 1)], r.bo[(0, 2)]])
}


// --- The path ------------------------------------------------------------------------------

/// The high-pass Korg35: 7 capacitors, 6 controls, 4 inputs (1, mixed, hp_fc, the rail), 2 reads.
pub type Korg35Block = Block<7, 6, 4, 2>;
/// The VCA: 4 capacitors, 2 controls, 3 inputs (1, lp_out, eg2_vca), 1 read.
pub type VcaBlock = Block<4, 2, 3, 1>;

/// The REV 1 filters and the early VCA, stepped at one rate.
#[derive(Debug, Clone)]
pub struct Rev1 {
    pub hp: Korg35Block,
    hpd: Korg35Devices,
    pub lp: Korg35Block,
    lpd: Korg35Devices,
    pub vca: VcaBlock,
    vcad: VcaDevices,
    fc_hp: [f64; 3],
    fc_lp: [f64; 3],
    controls: Controls,
    fc: [f64; 2],
    /// The shared rail (C25's negative terminal): its voltage, the factor it keeps a step,
    /// and R110 with the rail it hangs from.
    pub fneg: f64,
    keep: f64,
    r110: f64,
    vn: f64,
    /// The solves' counts: high-pass, low-pass, VCA.
    pub counters: [Counters; 3],
    rate: f64,
    lins: [Lin; 3],
    /// The last step's inputs to each block.
    pub inputs: ([f64; 4], [f64; 4], [f64; 3]),
}

fn value(parts: &Parts, section: Section, name: &str) -> Result<f64, String> {
    match parts.get(section, name)?.kind {
        Kind::R(v) | Kind::C(v) | Kind::Ce(v) => Ok(v),
        _ => Err(format!("{name} has no single value")),
    }
}

impl Rev1 {
    /// Diagnostics: the high-pass block's devices evaluated `n` times at its last controls.
    pub fn eval_hp_devices(&mut self, n: usize) -> f64 {
        let (mut y, mut f) = ([0.0; 6], [[0.0; 6]; 6]);
        let mut p = self.hp.p1;
        let mut acc = 0.0;
        for i in 0..n {
            p[5] += if i % 2 == 0 { 1e-9 } else { -1e-9 };
            self.hpd.eval(&p, &mut y, &mut f);
            acc += y[0];
        }
        acc
    }

    /// The path at `rate` Hz (its own step: the host's rate times the oversampling), at
    /// `panel` and `controls`, from the circuit's operating point.
    pub fn new(rate: f64, panel: &Panel, controls: Controls) -> Result<Rev1, String> {
        if !rate.is_finite() || !(8_000.0..=1_000_000.0).contains(&rate) {
            return Err("the filters' rate must be finite, 8 kHz to 1 MHz".into());
        }
        check(&controls)?;
        let typed = circuit::parts_with(
            &[Section::HighPass, Section::LowPass, Section::VcaOutput],
            panel,
            &TRIMS,
            BUILD,
        )?;
        let parts = Parts { all: &typed };
        let point = Point::new(&typed, controls)?;
        let c = 2.0 * rate;
        let (hl, mut hpd) = korg35_lin(&parts, &HP, &point, c)?;
        let (ll, mut lpd) = korg35_lin(&parts, &LP, &point, c)?;
        let (vl, mut vcad) = vca_lin(&parts, c)?;
        let (hr, lr, vr) = (
            hl.reduce(c).map_err(|e| format!("high-pass: {e}"))?,
            ll.reduce(c).map_err(|e| format!("low-pass: {e}"))?,
            vl.reduce(c).map_err(|e| format!("VCA: {e}"))?,
        );
        let mut hp = Korg35Block::new(&hr);
        let mut lp = Korg35Block::new(&lr);
        let mut vca = VcaBlock::new(&vr);
        start(&mut hp, &mut hpd, &hl, &hr, &point)?;
        start(&mut lp, &mut lpd, &ll, &lr, &point)?;
        start(&mut vca, &mut vcad, &vl, &vr, &point)?;
        let r110 = value(&parts, Section::HighPass, "R110")?;
        let c25 = value(&parts, Section::HighPass, "C25")?;
        let mut f = Rev1 {
            hp,
            hpd,
            lp,
            lpd,
            vca,
            vcad,
            fc_hp: fc(&parts, Section::HighPass, &HP_CONTROL)?,
            fc_lp: fc(&parts, Section::LowPass, &LP_CONTROL)?,
            controls,
            fc: [0.0; 2],
            fneg: point.v("filter_negative")?,
            keep: libm::exp(-1.0 / (rate * r110 * c25)),
            r110,
            vn: point.v("vn")?,
            counters: [Counters::default(); 3],
            rate,
            lins: [hl, ll, vl],
            inputs: ([0.0; 4], [0.0; 4], [0.0; 3]),
        };
        f.set_controls(controls)?;
        Ok(f)
    }

    /// New pots and switches (CUTOFF, PEAK, the depths, VOLUME): the blocks' equations rebuilt,
    /// their states kept. Not for the audio thread (it builds from the transcription).
    pub fn set_panel(&mut self, panel: &Panel) -> Result<(), String> {
        let typed = circuit::parts_with(
            &[Section::HighPass, Section::LowPass, Section::VcaOutput],
            panel,
            &TRIMS,
            BUILD,
        )?;
        let parts = Parts { all: &typed };
        let point = Point::new(&typed, self.controls)?;
        let c = 2.0 * self.rate;
        let (hl, _) = korg35_lin(&parts, &HP, &point, c)?;
        let (ll, _) = korg35_lin(&parts, &LP, &point, c)?;
        let (vl, _) = vca_lin(&parts, c)?;
        self.hp.retarget(&hl.reduce(c)?);
        self.lp.retarget(&ll.reduce(c)?);
        self.vca.retarget(&vl.reduce(c)?);
        self.fc_hp = fc(&parts, Section::HighPass, &HP_CONTROL)?;
        self.fc_lp = fc(&parts, Section::LowPass, &LP_CONTROL)?;
        self.lins = [hl, ll, vl];
        self.set_controls(self.controls)
    }

    pub fn set_controls(&mut self, controls: Controls) -> Result<(), String> {
        check(&controls)?;
        self.controls = controls;
        let at = |k: &[f64; 3]| k[0] + k[1] * controls.eg2_vcf + k[2] * controls.to_vcf;
        self.fc = [at(&self.fc_hp), at(&self.fc_lp)];
        Ok(())
    }

    /// The filters' control voltages at pin 1 (IC12's outputs), V.
    pub fn fc(&self) -> [f64; 2] {
        self.fc
    }

    pub fn rate(&self) -> f64 {
        self.rate
    }

    /// One step with `mixed` at the high-pass's input: `[hp_out, lp_out, signal_output]`.
    #[inline]
    pub fn step(&mut self, mixed: f64) -> [f64; 3] {
        let uh = [1.0, mixed, self.fc[0], self.fneg];
        let h = self.hp.step(&mut self.hpd, &uh, &mut self.counters[0]);
        let ul = [1.0, h[0], self.fc[1], self.fneg];
        let l = self.lp.step(&mut self.lpd, &ul, &mut self.counters[1]);
        let uv = [1.0, l[0], self.controls.eg2_vca];
        let v = self.vca.step(&mut self.vcad, &uv, &mut self.counters[2]);
        // C25 from ground to the rail, R110 from vn: the rail a step behind the filters' pull.
        let target = self.vn + self.r110 * (h[1] + l[1]);
        self.fneg = target + (self.fneg - target) * self.keep;
        self.inputs = (uh, ul, uv);
        [h[0], l[0], v[0]]
    }

    /// Every node of a block (0 high-pass, 1 low-pass, 2 VCA) at the last step, by name.
    pub fn nodes(&self, block: usize) -> Result<Vec<(String, f64)>, String> {
        let c = 2.0 * self.rate;
        let l = &self.lins[block];
        let v = match block {
            0 => l.solve_nodes(c, &self.hp.h_prev, &self.inputs.0, &self.hp.y)?,
            1 => l.solve_nodes(c, &self.lp.h_prev, &self.inputs.1, &self.lp.y)?,
            _ => l.solve_nodes(c, &self.vca.h_prev, &self.inputs.2, &self.vca.y)?,
        };
        Ok(l.names.iter().cloned().zip(v).collect())
    }

    /// The solves' counts summed over the blocks.
    pub fn total(&self) -> Counters {
        let mut t = Counters::default();
        for c in &self.counters {
            t.steps += c.steps;
            t.iterations += c.iterations;
            t.capped += c.capped;
            t.most = t.most.max(c.most);
        }
        t
    }
}

fn check(c: &Controls) -> Result<(), String> {
    if [c.eg2_vcf, c.to_vcf, c.eg2_vca].iter().all(|v| v.is_finite()) {
        Ok(())
    } else {
        Err("the filters' controls must be finite".into())
    }
}

/// A block at rest at the circuit's operating point: each capacitor's history `g v` (no
/// current), the controls at their junctions' voltages, the charges at rest.
fn start<const S: usize, const P: usize, const U: usize, const O: usize, D: Devices<P>>(
    b: &mut Block<S, P, U, O>,
    d: &mut D,
    l: &Lin,
    r: &Reduced,
    point: &Point,
) -> Result<(), String> {
    for (i, (a, k)) in l.cap_nodes.iter().enumerate() {
        b.h[i] = r.gcap[i] * (point.v(a)? - point.v(k)?);
    }
    b.h_prev = b.h;
    let mut p = [0.0; P];
    for (i, (a, k)) in l.port_nodes.iter().enumerate() {
        p[i] = point.v(a)? - point.v(k)?;
    }
    b.p1 = p;
    b.p2 = p;
    d.rest(&p);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Q1's open-emitter junction against the full Gummel-Poon transistor with its emitter
    /// current solved to zero.
    #[test]
    fn open_emitter_is_the_transistor_with_no_emitter_current() {
        let m = &md::Q2SC1623;
        let full = BjtP::new(&adapt::bjt(m));
        let q1 = OpenEmitter::new(m);
        for v in [0.3, 0.45, 0.55, 0.6, 0.65] {
            // Bisect vbe for zero emitter current.
            let (mut lo, mut hi) = (v - 0.2, v + 0.05);
            let ie = |vbe: f64| {
                let (mut o, mut j) = ([0.0; 4], [0.0; 8]);
                full.eval(&[vbe, v], &mut o, &mut j);
                -(o[0] + o[1])
            };
            for _ in 0..200 {
                let mid = 0.5 * (lo + hi);
                if ie(mid) > 0.0 { lo = mid } else { hi = mid }
            }
            let vbe = 0.5 * (lo + hi);
            let (mut o, mut j) = ([0.0; 4], [0.0; 8]);
            full.eval(&[vbe, v], &mut o, &mut j);
            let (i, _, q, _) = q1.eval(v);
            let rel = (i - o[1]).abs() / o[1].abs();
            assert!(rel < 1e-6, "at {v}: {i:e} against {:e} ({rel:e})", o[1]);
            let qf = o[2] + o[3];
            // (The charge leaves out GMIN's microvolt shift of the emitter junction.)
            let relq = (q - qf).abs() / qf.abs();
            assert!(relq < 1e-5, "charge at {v}: {q:e} against {qf:e} ({relq:e})");
        }
    }

    /// The specialised pair against two of the kit's diodes, across the pair's range.
    #[test]
    fn pair_matches_two_kit_diodes() {
        let card = &md::D1S1555;
        let kit = plugin_kit_circuit::dev::DiodeP::new(&adapt::diode(card), adapt::RELTOL);
        let pair = DiodePair::new(card).expect("pair");
        let mut v = -1.2;
        while v <= 1.2 {
            let (mut a, mut ja, mut b, mut jb) = ([0.0; 2], [0.0; 2], [0.0; 2], [0.0; 2]);
            kit.eval(&[v], &mut a, &mut ja);
            kit.eval(&[-v], &mut b, &mut jb);
            let want = [a[0] - b[0], ja[0] + jb[0], a[1] - b[1], ja[1] + jb[1]];
            let (i, g, q, c) = pair.eval(v);
            for (k, (got, want)) in [i, g, q, c].iter().zip(want).enumerate() {
                let rel = (got - want).abs() / want.abs().max(1e-30);
                assert!(rel < 1e-12, "at {v} output {k}: {got:e} against {want:e}");
            }
            v += 0.0137;
        }
    }
}
