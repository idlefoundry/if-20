//! FILTER TYPE REV 1 (the two Korg35 filters) and either VCA at HI, written from their own
//! equations: `docs/realtime/filter-hi.md` gives the derivation, what is exact and what is
//! approximated, with each approximation's measured effect.
//!
//! With the early VCA, three blocks, solved in turn each step: the high-pass, the low-pass (its
//! input the high-pass's output through R108 and R109) and the VCA (its input the low-pass's
//! output). With the KLM-307's VCA (`Vca::Klm307`), two: the high-pass, then the low-pass and the
//! VCA as one block ([`Klm307Stage`]), because the VCA's Q3 conducts at LP OUT's divider, inside
//! the low-pass's PEAK loop.
//! Each block's linear network is reduced once onto its nonlinear devices' controls
//! ([`super::lin`]); each step is the trapezoidal rule, with Newton's method on those controls
//! alone and their analytic Jacobian:
//!
//! - in each Korg35, Q2 and Q3 (the controlled resistors, the full Gummel-Poon equations with
//!   their charges), Q1 (its open emitter makes it one junction, [`OpenEmitter`]) and D9 with
//!   D10 (or D20 with D21) across the op-amp's feedback, as one control;
//! - in the early VCA, Q19; in the KLM-307's, Q3 and Q4 (the full Gummel-Poon equations with
//!   their charges, as Q19's).
//!
//! The JFET and PNP buffer (Q4, Q5) is its operating point's linearisation, the op-amps their
//! macromodel's linear part (the input stage's `tanh` taken as its slope, the clamps left
//! out), and the control amplifiers (IC12) an exact DC sum, all from the transcription's parts
//! and cards. The shared negative rail C25 is a slow state fed by both filters' currents a
//! step late. Building is not for the audio thread; stepping allocates nothing.

// The step's loops index several arrays at once, written as their equations read.
#![allow(clippy::needless_range_loop)]

use super::lin::{Lin, Reduced};
use crate::adapt;
use crate::calibration::{self, Calibration};
use ms20_circuit::Panel;
use ms20_circuit::circuit::{self, Filters, Vca};
use ms20_circuit::devices as md;
use ms20_circuit::part::{Kind, Part, Section};
use plugin_kit_circuit::dc::{Init, operating_point_with};
use plugin_kit_circuit::dev::{self, BjtP, Depletion, OpIn};
use plugin_kit_circuit::la::{Lu, Mat};
use plugin_kit_circuit::net::Net;
use std::collections::HashMap;

#[path = "rev1_rt.rs"]
mod rt;

/// The sections the model is built from.
const SECTIONS: [Section; 3] = [Section::HighPass, Section::LowPass, Section::VcaOutput];

/// The circuit is a parameter ([`Calibration`]: a build and its trims, every part, trim and law
/// read from `ms20-circuit`); the constructors without one build [`calibration::DEFAULT`]. The
/// model needs FILTER TYPE REV 1 (`Filters::Korg35`); it models either VCA, the early Q19 stage
/// in a block of its own and the KLM-307's (`Vca::Klm307`) joined to the low-pass.
fn check_calibration(cal: &Calibration) -> Result<(), String> {
    if cal.build.filters != Filters::Korg35 {
        return Err(
            "the REV 1 HI model needs FILTER TYPE REV 1 (Filters::Korg35); REV 2 has no HI model"
                .into(),
        );
    }
    Ok(())
}

/// Whether the build's VCA has an HI model here: both do (the early Q19 stage, and the KLM-307's
/// joined to the low-pass), so every REV 1 build renders SIGNAL OUT.
pub fn models_vca(cal: &Calibration) -> bool {
    matches!(cal.build.vca, Vca::Early | Vca::Klm307)
}

/// Newton's tolerance on the controls, V: an update this small leaves an error of about its
/// square over twice the junctions' thermal voltage (about 2e-9 V), taken to first order in
/// the outputs; the tolerance study (`newton_tolerance_changes_nothing_measurable`) holds the
/// outputs to a fully converged solve's.
pub const TOL: f64 = 1e-5;
/// The iterations after which a step's start is dropped once for the last solution.
pub const RETRY: usize = 4;

/// Newton's iteration cap a step; reaching it is counted, and every test requires none.
pub const CAP: usize = 40;

/// The solve's and devices' choices, for the optimisation study (`docs/realtime/cost.md`):
/// [`Options::DEFAULT`] is the measured best that keeps every guarded figure (the start one
/// oscillation period back added to the model first held to them).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Options {
    /// Q2's and Q3's depletion charges.
    pub charges: Charges,
    /// Newton's first guess.
    pub start: Start,
    /// The largest Newton update a junction takes in one iteration, V.
    pub limit: f64,
    /// Reuse the factorised Jacobian while no control has moved more than this since it was
    /// factorised, V (a chord step); 0: a new Jacobian every iteration.
    pub chord: f64,
    /// Guess the limiting diodes' voltage from their extrapolated current.
    pub current_guess: bool,
    /// Limit the diodes' Newton update along their exponential by their current.
    pub current_limit: bool,
    /// Also guess one oscillation period back (a self-oscillating filter).
    pub period: bool,
    /// The discretisation.
    pub disc: Disc,
}

/// How the blocks are discretised (`docs/realtime/filter-hi.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Disc {
    /// The trapezoidal rule, each filter prewarped.
    Trapezoid,
    /// The exponential integrator ([`super::exp::ExpBlock`]): the linear network with the
    /// devices' operating-point conductance exact, the remainder a line over the step.
    Exponential,
}

/// Q2's and Q3's depletion charges.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Charges {
    /// ngspice's law, its power `(1 - v / vj)^-m` by `exp` and `log`.
    Full,
    /// The same law, the power from a cubic table on 1 mV ([`DepletionTable`]).
    Table,
    /// Each linear at its operating point's capacitance.
    Linear,
    /// Left out (the transit charges kept).
    None,
}

/// Newton's first guess at a step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Start {
    /// The line through the last two solutions, or the last where the line guessed worse.
    Line,
    /// The parabola through the last three, or the last where it guessed worse.
    Parabola,
}

impl Options {
    pub const DEFAULT: Options = Options {
        charges: Charges::Full,
        start: Start::Line,
        limit: 0.1,
        chord: 0.0,
        current_guess: false,
        current_limit: false,
        period: true,
        disc: Disc::Trapezoid,
    };

    /// [`Options::DEFAULT`] with `MS20_HI_OPTIONS` (`charges=table,start=parabola,limit=0.5,
    /// chord=0.001`) applied, for the studies; an unknown item is an error.
    pub fn from_env() -> Result<Options, String> {
        let mut o = Options::DEFAULT;
        let Ok(text) = std::env::var("MS20_HI_OPTIONS") else {
            return Ok(o);
        };
        for item in text.split(',').filter(|s| !s.is_empty()) {
            let (k, v) = item.split_once('=').ok_or(format!("option {item}"))?;
            let num = || v.parse::<f64>().ok().filter(|x| x.is_finite() && *x >= 0.0);
            match (k, v) {
                ("charges", "full") => o.charges = Charges::Full,
                ("charges", "table") => o.charges = Charges::Table,
                ("charges", "linear") => o.charges = Charges::Linear,
                ("charges", "none") => o.charges = Charges::None,
                ("start", "line") => o.start = Start::Line,
                ("start", "parabola") => o.start = Start::Parabola,
                ("limit", _) => o.limit = num().filter(|x| *x > 0.0).ok_or("limit")?,
                ("chord", _) => o.chord = num().ok_or("chord")?,
                ("current", "1") => o.current_guess = true,
                ("current", "0") => o.current_guess = false,
                ("climit", "1") => o.current_limit = true,
                ("climit", "0") => o.current_limit = false,
                ("period", "1") => o.period = true,
                ("period", "0") => o.period = false,
                ("disc", "trapezoid") => o.disc = Disc::Trapezoid,
                ("disc", "exp") => o.disc = Disc::Exponential,
                _ => return Err(format!("unknown option {item}")),
            }
        }
        Ok(o)
    }
}

impl Default for Options {
    fn default() -> Options {
        Options::DEFAULT
    }
}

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
    /// Solves whose start was dropped after [`RETRY`] iterations.
    pub retries: u64,
    /// How often each first guess was taken: the last solution, the line, the parabola, one
    /// period back.
    pub guesses: [u64; 4],
    pub most: usize,
}

// --- The devices ---------------------------------------------------------------------------

#[cold]
#[inline(never)]
fn exp_anchor_refill(v: f64, inv_vt: f64, scale: f64, v_ref: &mut f64, val_ref: &mut f64) -> f64 {
    let val = scale * (v * inv_vt).exp();
    *v_ref = v;
    *val_ref = val;
    val
}

// Peak scans start at +0.0 and cannot produce NaN. A single comparison
// ignores a NaN input just as peak.max(v.abs()) does for that accumulator.
#[inline(always)]
fn max_abs(peak: f64, v: f64) -> f64 {
    let a = v.abs();
    if a > peak { a } else { peak }
}

/// Hardware fused multiply-add when the target has native single-instruction FMA (`aarch64` or
/// x86_64 with `+fma`), falling back to separate multiply + add on baseline x86_64 so we never
/// incur a slow software `libm::fma` call.
#[inline(always)]
pub(crate) fn fma(a: f64, b: f64, c: f64) -> f64 {
    #[cfg(any(target_arch = "aarch64", target_feature = "fma"))]
    {
        a.mul_add(b, c)
    }
    #[cfg(not(any(target_arch = "aarch64", target_feature = "fma")))]
    {
        a * b + c
    }
}

/// 2-way/4-way FMA-tree dot products to break serial FMA dependency chains on wide OoO cores.
#[inline(always)]
pub(crate) fn dot4(a: &[f64], b: &[f64]) -> f64 {
    let s0 = fma(a[2], b[2], a[0] * b[0]);
    let s1 = fma(a[3], b[3], a[1] * b[1]);
    s0 + s1
}

#[inline(always)]
pub(crate) fn dot5(a: &[f64], b: &[f64]) -> f64 {
    let s0 = fma(a[2], b[2], a[0] * b[0]);
    let s1 = fma(a[3], b[3], a[1] * b[1]);
    fma(a[4], b[4], s0 + s1)
}

#[inline(always)]
pub(crate) fn dot6(a: &[f64], b: &[f64]) -> f64 {
    let s0 = fma(a[3], b[3], a[0] * b[0]);
    let s1 = fma(a[4], b[4], a[1] * b[1]);
    let s2 = fma(a[5], b[5], a[2] * b[2]);
    (s0 + s1) + s2
}

#[inline(always)]
pub(crate) fn dot7(a: &[f64], b: &[f64]) -> f64 {
    let s0 = fma(a[4], b[4], a[0] * b[0]);
    let s1 = fma(a[5], b[5], a[1] * b[1]);
    let s2 = fma(a[6], b[6], a[2] * b[2]);
    (s0 + s1) + (s2 + a[3] * b[3])
}

#[inline(always)]
pub(crate) fn dot8(a: &[f64], b: &[f64]) -> f64 {
    let s0 = fma(a[4], b[4], a[0] * b[0]);
    let s1 = fma(a[5], b[5], a[1] * b[1]);
    let s2 = fma(a[6], b[6], a[2] * b[2]);
    let s3 = fma(a[7], b[7], a[3] * b[3]);
    (s0 + s1) + (s2 + s3)
}

const SHIFT_LIMIT: f64 = 0.08;

// Keep the same Horner order for scalar and paired junctions.
#[inline(always)]
fn exp_shift(du: f64) -> f64 {
    fma(
        du,
        fma(
            du,
            fma(
                du,
                fma(
                    du,
                    fma(
                        du,
                        fma(
                            du,
                            fma(du, fma(du, 1.0 / 40_320.0, 1.0 / 5_040.0), 1.0 / 720.0),
                            1.0 / 120.0,
                        ),
                        1.0 / 24.0,
                    ),
                    1.0 / 6.0,
                ),
                0.5,
            ),
            1.0,
        ),
        1.0,
    )
}

/// Evaluates `scale * exp(v * inv_vt)` via a degree-8 Taylor shift about the last cached anchor
/// when `|(v - v_ref) * inv_vt| <= 0.08` (relative error `< 4e-16`, zero external calls on hit).
#[inline]
fn exp_anchor(v: f64, inv_vt: f64, scale: f64, v_ref: &mut f64, val_ref: &mut f64) -> f64 {
    let du = (v - *v_ref) * inv_vt;
    if du.abs() <= SHIFT_LIMIT {
        *val_ref * exp_shift(du)
    } else {
        exp_anchor_refill(v, inv_vt, scale, v_ref, val_ref)
    }
}

/// A transistor with its emitter open (each Korg35's Q1): its emitter current is zero, so
/// `cbe (1 / qb + 1 / bf) = cbc / qb` and the base current is
/// `is (e^(v / vt) - 1) (1 / br + 1 / (bf + qb))` at the collector junction's voltage `v`,
/// `qb` the base charge (Early effect and high injection). Its emitter junction follows the collector's at `v + vt ln(bf / (bf + qb))`,
/// so both junctions' charges ride on `v`.
#[derive(Debug, Clone, Copy)]
pub struct OpenEmitter {
    is: f64,
    bf: f64,
    br: f64,
    inv_bf: f64,
    inv_br: f64,
    inv_vaf: f64,
    oik: f64,
    vt: f64,
    inv_vt: f64,
    tf: f64,
    tr: f64,
    be: Depletion,
    bc: Depletion,
    v_ref: f64,
    ev_ref: f64,
}

impl OpenEmitter {
    pub fn new(m: &md::Bjt) -> OpenEmitter {
        let vt = dev::vt();
        OpenEmitter {
            is: m.is,
            bf: m.bf,
            br: m.br,
            inv_bf: 1.0 / m.bf,
            inv_br: 1.0 / m.br,
            inv_vaf: if m.vaf.is_finite() && m.vaf > 0.0 {
                1.0 / m.vaf
            } else {
                0.0
            },
            oik: if m.ikf.is_finite() && m.ikf > 0.0 {
                1.0 / m.ikf
            } else {
                0.0
            },
            vt,
            inv_vt: 1.0 / vt,
            tf: m.tf,
            tr: m.tr,
            be: Depletion::new(m.cje, m.vje, m.mje),
            bc: Depletion::new(m.cjc, m.vjc, m.mjc),
            v_ref: f64::NAN,
            ev_ref: 1.0,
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
        // The base charge with high injection, from the emitter junction's current at the
        // Early factor alone (one step of its fixed point: the next moves it 1e-7).
        let s1 = self.bf + q1;
        let cbe0 = self.is * e1 * self.bf / s1;
        let dcbe0 = self.is * self.bf * (dev_ / s1 - e1 * dq1 / (s1 * s1));
        let sq = (1.0 + 4.0 * self.oik * cbe0).sqrt();
        let qb = q1 * (1.0 + sq) / 2.0;
        let dqb = dq1 * (1.0 + sq) / 2.0 + q1 * self.oik * dcbe0 / sq;
        let s = self.bf + qb;
        let k = 1.0 / self.br + 1.0 / s;
        // GMIN across each junction: in the base current, and in the emitter's balance
        // (which takes back `qb / (bf + qb)` of the emitter junction's).
        let gm = dev::GMIN * (2.0 - qb / s);
        let i = self.is * e1 * k + gm * v;
        let g = self.is * (dev_ * k - e1 * dqb / (s * s)) + gm;
        // The emitter junction: cbe = is e1 bf / (bf + qb), its diffusion charge tf cbe / qb.
        let a = self.bf / s;
        let da = -self.bf * dqb / (s * s);
        let x = qb / self.bf;
        // ln(bf / (bf + qb)) = -ln(1 + x), x about 0.006: three terms leave 1e-10 of vt.
        let ln_a = -(x - x * x / 2.0 + x * x * x / 3.0);
        let dln_a = -(1.0 - x + x * x) * dqb / self.bf;
        let vbe = v + self.vt * ln_a;
        let (qde, cde) = self.be.qc(vbe);
        let (qdc, cdc) = self.bc.qc(v);
        let cbe = self.is * e1 * a;
        let dcbe = self.is * (dev_ * a + e1 * da);
        let q = self.tr * self.is * e1 + qdc + self.tf * cbe / qb + qde;
        let c = self.tr * self.is * dev_
            + cdc
            + self.tf * (dcbe / qb - cbe * dqb / (qb * qb))
            + cde * (1.0 + self.vt * dln_a);
        (i, g, q, c)
    }

    /// As [`OpenEmitter::eval`], using cached Taylor-shift exponentials/depletion and reciprocal
    /// reuse (5 divisions instead of 17).
    #[inline]
    fn eval_fast(
        &mut self,
        v: f64,
        be: &mut FastDepletion,
        bc: &mut FastDepletion,
    ) -> (f64, f64, f64, f64) {
        let inv_vt = self.inv_vt;
        let inv_bf = self.inv_bf;
        let ev = exp_anchor(v, inv_vt, 1.0, &mut self.v_ref, &mut self.ev_ref);
        let e1 = ev - 1.0;
        let dev_ = ev * inv_vt;
        let q1 = 1.0 / (1.0 - v * self.inv_vaf);
        let dq1 = q1 * q1 * self.inv_vaf;
        let inv_s1 = 1.0 / (self.bf + q1);
        let is_bf = self.is * self.bf;
        let cbe0 = is_bf * e1 * inv_s1;
        let dcbe0 = is_bf * (dev_ - e1 * dq1 * inv_s1) * inv_s1;
        let sq = (1.0 + 4.0 * self.oik * cbe0).sqrt();
        let half_1_sq = 0.5 * (1.0 + sq);
        let qb = q1 * half_1_sq;
        let dqb = dq1 * half_1_sq + q1 * self.oik * dcbe0 / sq;
        let inv_s = 1.0 / (self.bf + qb);
        let k = self.inv_br + inv_s;
        let gm = dev::GMIN * (2.0 - qb * inv_s);
        let i = self.is * e1 * k + gm * v;
        let g = self.is * (dev_ * k - e1 * dqb * inv_s * inv_s) + gm;
        let a = self.bf * inv_s;
        let da = -self.bf * dqb * inv_s * inv_s;
        let x = qb * inv_bf;
        let ln_a = -(x - x * x * 0.5 + x * x * x * (1.0 / 3.0));
        let dln_a = -(1.0 - x + x * x) * dqb * inv_bf;
        let vbe = v + self.vt * ln_a;
        let (qde, cde) = be.qc(vbe);
        let (qdc, cdc) = bc.qc(v);
        let cbe = self.is * e1 * a;
        let dcbe = self.is * (dev_ * a + e1 * da);
        let inv_qb = 1.0 / qb;
        let q = self.tr * self.is * e1 + qdc + self.tf * cbe * inv_qb + qde;
        let c = self.tr * self.is * dev_
            + cdc
            + self.tf * (dcbe - cbe * dqb * inv_qb) * inv_qb
            + cde * (1.0 + self.vt * dln_a);
        (i, g, q, c)
    }
}

/// A junction's depletion charge and capacitance by ngspice's law (its linear extension above
/// `fc vj`, fc 0.5), the power `(1 - v / vj)^-m` below it from a cubic Hermite table on 1 mV
/// down to -3 V (exact `exp` and `log` beyond): `table_is_the_depletion_law` holds it within
/// 1e-10 of the kit's `Depletion`.
#[derive(Debug, Clone)]
pub struct DepletionTable {
    cj0: f64,
    vj: f64,
    m: f64,
    fcp: f64,
    k1: f64,
    f1: f64,
    czf2: f64,
    f3: f64,
    mh: f64,
    lo: f64,
    inv_step: f64,
    step: f64,
    /// `(power, its slope)` at each grid point.
    g: Vec<(f64, f64)>,
}

impl DepletionTable {
    pub fn new(cj0: f64, vj: f64, m: f64) -> DepletionTable {
        let fc = 0.5;
        let xfc = libm::log(1.0 - fc);
        let f2 = libm::exp((1.0 + m) * xfc);
        let (lo, step) = (-3.0, 1e-3);
        let fcp = fc * vj;
        let n = ((fcp - lo) / step).ceil() as usize + 2;
        let g = (0..n)
            .map(|i| {
                let v = lo + i as f64 * step;
                let arg = 1.0 - v / vj;
                let p = libm::exp(-m * libm::log(arg));
                (p, m / (vj - v) * p)
            })
            .collect();
        DepletionTable {
            cj0,
            vj,
            m,
            fcp,
            k1: vj * cj0 / (1.0 - m),
            f1: vj * (1.0 - libm::exp((1.0 - m) * xfc)) / (1.0 - m),
            czf2: cj0 / f2,
            f3: 1.0 - fc * (1.0 + m),
            mh: m / (2.0 * vj),
            lo,
            inv_step: 1.0 / step,
            step,
            g,
        }
    }

    /// (charge, capacitance) at `v`.
    #[inline]
    pub fn qc(&self, v: f64) -> (f64, f64) {
        if self.cj0 == 0.0 {
            return (0.0, 0.0);
        }
        if v >= self.fcp {
            return (
                self.cj0 * self.f1
                    + self.czf2
                        * (self.f3 * (v - self.fcp) + self.mh * (v * v - self.fcp * self.fcp)),
                self.czf2 * (self.f3 + self.m * v / self.vj),
            );
        }
        let arg = 1.0 - v / self.vj;
        let x = (v - self.lo) * self.inv_step;
        let p = if x >= 0.0 {
            let i = x as usize;
            let t = x - i as f64;
            let ((a, da), (b, db)) = (self.g[i], self.g[i + 1]);
            let (t2, t3) = (t * t, t * t * t);
            (2.0 * t3 - 3.0 * t2 + 1.0) * a
                + (t3 - 2.0 * t2 + t) * self.step * da
                + (3.0 * t2 - 2.0 * t3) * b
                + (t3 - t2) * self.step * db
        } else {
            libm::exp(-self.m * libm::log(arg))
        };
        (self.k1 * (1.0 - arg * p), self.cj0 * p)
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
    inv_2is: f64,
    pub(crate) vte: f64,
    inv_vte: f64,
    neg3_vte: f64,
    neg3_vte_over_e: f64,
    tt: f64,
    cj0: f64,
    q_lin0: f64,
    c_lin0: f64,
    q_lin2: f64,
    v_ref: f64,
    e_ref: f64,
}

impl DiodePair {
    pub fn new(d: &md::Diode) -> Result<DiodePair, String> {
        if d.bv.is_finite() || d.ibv != 0.0 {
            return Err(format!(
                "{}: a pair with breakdown is not this model",
                d.name
            ));
        }
        let vte = d.n * dev::vt();
        let f1 = 2.0 * (1.0 - std::f64::consts::FRAC_1_SQRT_2);
        let czf2 = d.cjo / (0.5 * std::f64::consts::FRAC_1_SQRT_2);
        let q_lin0 = d.cjo * f1 - czf2 * (0.25 * 0.5 + 0.25 * 0.25);
        let c_lin0 = czf2 * 0.25;
        let q_lin2 = czf2 * 0.25;
        Ok(DiodePair {
            is: d.is,
            inv_2is: 1.0 / (2.0 * d.is),
            vte,
            inv_vte: 1.0 / vte,
            neg3_vte: -3.0 * vte,
            neg3_vte_over_e: 3.0 * vte / std::f64::consts::E,
            tt: d.tt,
            cj0: d.cjo,
            q_lin0,
            c_lin0,
            q_lin2,
            v_ref: f64::NAN,
            e_ref: 1.0,
        })
    }

    /// One diode's (current, conductance, charge, capacitance) at `v`, given `e^(v / vte)`
    /// where `v >= -3 vte`.
    #[inline]
    fn one(&self, v: f64, ev: f64) -> (f64, f64, f64, f64) {
        let (cd, gd) = if v >= self.neg3_vte {
            (self.is * (ev - 1.0), self.is * ev * self.inv_vte)
        } else {
            let inv_v = 1.0 / v;
            let arg = self.neg3_vte_over_e * inv_v;
            let arg3 = arg * arg * arg;
            (-self.is * (1.0 + arg3), self.is * 3.0 * arg3 * inv_v)
        };
        let (cd, gd) = (cd + dev::GMIN * v, gd + dev::GMIN);
        // Depletion at pb 1, m 1/2, fc 1/2.
        let (qd, cdep) = if v < 0.5 {
            let sq = (1.0 - v).sqrt();
            (2.0 * self.cj0 * (1.0 - sq), self.cj0 / sq)
        } else {
            (
                self.q_lin0 + v * (self.c_lin0 + v * self.q_lin2),
                self.c_lin0 + v * (2.0 * self.q_lin2),
            )
        };
        (cd, gd, self.tt * cd + qd, self.tt * gd + cdep)
    }

    /// The pair's exponential law `2 is sinh(v / n vt)` and its slope at `v`.
    #[inline]
    pub fn static_at(&self, v: f64) -> (f64, f64) {
        let e = (v * self.inv_vte).exp();
        let inv_e = 1.0 / e;
        (self.is * (e - inv_e), self.is * (e + inv_e) * self.inv_vte)
    }

    /// The voltage at which the pair's exponential law `2 is sinh(v / n vt)` carries `i`.
    #[inline]
    pub fn voltage(&self, i: f64) -> f64 {
        self.vte * (i * self.inv_2is).asinh()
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

    /// As [`DiodePair::eval`], using standard-library `f64::exp` (preferred for REV 2's wide
    /// diode swings).
    #[inline]
    pub(crate) fn eval_fast(&self, v: f64) -> (f64, f64, f64, f64) {
        let lim = -3.0 * self.vte;
        let (ea, eb) = if v >= -lim || v <= lim {
            let e = (v.abs() * self.inv_vte).exp();
            if v >= 0.0 { (e, 0.0) } else { (0.0, e) }
        } else {
            let e = (v * self.inv_vte).exp();
            (e, 1.0 / e)
        };
        let a = self.one(v, ea);
        let b = self.one(-v, eb);
        (a.0 - b.0, a.1 + b.1, a.2 - b.2, a.3 + b.3)
    }

    /// As [`DiodePair::eval_fast`], using a cached Taylor-shift exponential (preferred for REV 1's
    /// tight Korg35 clipper swings).
    #[inline]
    fn eval_fast_anchored(&mut self, v: f64) -> (f64, f64, f64, f64) {
        let lim = -3.0 * self.vte;
        let (ea, eb) = if v >= -lim || v <= lim {
            let e = exp_anchor(v.abs(), self.inv_vte, 1.0, &mut self.v_ref, &mut self.e_ref);
            if v >= 0.0 { (e, 0.0) } else { (0.0, e) }
        } else {
            let e = exp_anchor(v, self.inv_vte, 1.0, &mut self.v_ref, &mut self.e_ref);
            (e, 1.0 / e)
        };
        let a = self.one(v, ea);
        let b = self.one(-v, eb);
        (a.0 - b.0, a.1 + b.1, a.2 - b.2, a.3 + b.3)
    }
}

/// Exact ngspice junction depletion charge law with a local binomial-shift anchor cache
/// (degree-4 Horner for `|(v_ref - v) / (pb - v_ref)| <= 0.02`) and precomputed quadratic
/// coefficients above `fcp`.
#[derive(Debug, Clone, Copy)]
struct FastDepletion {
    cj0: f64,
    m: f64,
    fcp: f64,
    inv_pb: f64,
    k1: f64,
    q_lin0: f64,
    c_lin0: f64,
    q_lin2: f64,
    c1: f64,
    c2: f64,
    c3: f64,
    c4: f64,
    v_ref: f64,
    inv_pb_v: f64,
    sarg_ref: f64,
}

impl FastDepletion {
    fn new(cj0: f64, pb: f64, m: f64) -> FastDepletion {
        let fc: f64 = 0.5;
        let xfc = (1.0 - fc).ln();
        let f2 = ((1.0 + m) * xfc).exp();
        let fcp = fc * pb;
        let f1 = pb * (1.0 - ((1.0 - m) * xfc).exp()) / (1.0 - m);
        let f3 = 1.0 - fc * (1.0 + m);
        let czf2 = cj0 / f2;
        let mh = m / (pb + pb);
        let q_lin0 = cj0 * f1 - czf2 * (f3 * fcp + mh * fcp * fcp);
        let c_lin0 = czf2 * f3;
        let q_lin2 = czf2 * mh;
        let c1 = -m;
        let c2 = m * (m + 1.0) * 0.5;
        let c3 = -c2 * (m + 2.0) / 3.0;
        let c4 = -c3 * (m + 3.0) * 0.25;
        FastDepletion {
            cj0,
            m,
            fcp,
            inv_pb: 1.0 / pb,
            k1: pb * cj0 / (1.0 - m),
            q_lin0,
            c_lin0,
            q_lin2,
            c1,
            c2,
            c3,
            c4,
            v_ref: f64::NAN,
            inv_pb_v: 0.0,
            sarg_ref: 1.0,
        }
    }

    #[cold]
    #[inline(never)]
    fn refill(&mut self, v: f64, arg: f64) -> f64 {
        let sarg = (-self.m * arg.ln()).exp();
        self.v_ref = v;
        self.inv_pb_v = self.inv_pb / arg;
        self.sarg_ref = sarg;
        sarg
    }

    #[inline]
    fn qc(&mut self, v: f64) -> (f64, f64) {
        if self.cj0 == 0.0 {
            return (0.0, 0.0);
        }
        if v < self.fcp {
            let arg = 1.0 - v * self.inv_pb;
            let u = (self.v_ref - v) * self.inv_pb_v;
            let sarg = if u.abs() <= 0.02 {
                self.sarg_ref
                    * fma(
                        u,
                        fma(u, fma(u, fma(u, self.c4, self.c3), self.c2), self.c1),
                        1.0,
                    )
            } else {
                self.refill(v, arg)
            };
            (self.k1 * (1.0 - arg * sarg), self.cj0 * sarg)
        } else {
            (
                self.q_lin0 + v * (self.c_lin0 + v * self.q_lin2),
                self.c_lin0 + v * (2.0 * self.q_lin2),
            )
        }
    }
}

/// Exact Gummel-Poon transistor evaluator for the joined KLM-307 block: same equations and card
/// parameters as `BjtP`, using cached Taylor-shift exponentials/depletion and returning the 2x2
/// companion Jacobian directly without slice/scratch overhead.
#[derive(Debug, Clone, Copy)]
pub(crate) struct FastBjt {
    is: f64,
    inv_bf: f64,
    inv_br: f64,
    inv_vaf: f64,
    oik: f64,
    inv_vt: f64,
    neg3_vt: f64,
    neg3_vt_over_e: f64,
    tf: f64,
    tr: f64,
    be: FastDepletion,
    bc: FastDepletion,
    be_v_ref: f64,
    be_iev_ref: f64,
    bc_v_ref: f64,
    bc_iev_ref: f64,
}

impl FastBjt {
    pub(crate) fn new(m: &md::Bjt) -> FastBjt {
        let vt = dev::vt();
        FastBjt {
            is: m.is,
            inv_bf: 1.0 / m.bf,
            inv_br: 1.0 / m.br,
            inv_vaf: if m.vaf.is_finite() && m.vaf > 0.0 {
                1.0 / m.vaf
            } else {
                0.0
            },
            oik: if m.ikf.is_finite() && m.ikf > 0.0 {
                1.0 / m.ikf
            } else {
                0.0
            },
            inv_vt: 1.0 / vt,
            neg3_vt: -3.0 * vt,
            neg3_vt_over_e: 3.0 * vt / std::f64::consts::E,
            tf: m.tf,
            tr: m.tr,
            be: FastDepletion::new(m.cje, m.vje, m.mje),
            bc: FastDepletion::new(m.cjc, m.vjc, m.mjc),
            be_v_ref: f64::NAN,
            be_iev_ref: 0.0,
            bc_v_ref: f64::NAN,
            bc_iev_ref: 0.0,
        }
    }

    #[inline]
    fn junction(&self, v: f64) -> (f64, f64) {
        if v >= self.neg3_vt {
            let iev = self.is * (v * self.inv_vt).exp();
            (iev - self.is, iev * self.inv_vt)
        } else {
            let inv_v = 1.0 / v;
            let arg = self.neg3_vt_over_e * inv_v;
            let arg3 = arg * arg * arg;
            (-self.is * (1.0 + arg3), self.is * 3.0 * arg3 * inv_v)
        }
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn eval_compact(
        &mut self,
        c: f64,
        hq0: f64,
        hq1: f64,
        q: &mut [f64; 2],
        dq: &mut [[f64; 2]; 2],
        vbe: f64,
        vbc: f64,
        y: &mut [f64; 2],
    ) -> [[f64; 2]; 2] {
        let (cbe, gbe) = self.junction(vbe);
        let (cbc, gbc) = self.junction(vbc);
        self.eval_body::<false>(
            c,
            hq0,
            hq1,
            q,
            dq,
            vbe,
            vbc,
            cbe,
            gbe,
            cbc,
            gbc,
            y,
            [(0.0, 0.0); 2],
        )
    }

    #[inline(always)]
    fn junctions(&mut self, vbe: f64, vbc: f64) -> ((f64, f64), (f64, f64)) {
        // When both anchors are valid, expose the two independent Horner chains
        // together. Otherwise each junction still makes its own choice between
        // Taylor shift, anchor refill and the reverse-bias cubic.
        let de = (vbe - self.be_v_ref) * self.inv_vt;
        let dc = (vbc - self.bc_v_ref) * self.inv_vt;
        if (vbe >= self.neg3_vt)
            & (vbc >= self.neg3_vt)
            & (de.abs() <= SHIFT_LIMIT)
            & (dc.abs() <= SHIFT_LIMIT)
        {
            let be = self.be_iev_ref * exp_shift(de);
            let bc = self.bc_iev_ref * exp_shift(dc);
            (
                (be - self.is, be * self.inv_vt),
                (bc - self.is, bc * self.inv_vt),
            )
        } else {
            self.junctions_slow(vbe, vbc)
        }
    }

    #[cold]
    #[inline(never)]
    fn junctions_slow(&mut self, vbe: f64, vbc: f64) -> ((f64, f64), (f64, f64)) {
        (
            self.junction_be_anchored(vbe),
            self.junction_bc_anchored(vbc),
        )
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn eval_compact_anchored(
        &mut self,
        c: f64,
        hq0: f64,
        hq1: f64,
        q: &mut [f64; 2],
        dq: &mut [[f64; 2]; 2],
        vbe: f64,
        vbc: f64,
        y: &mut [f64; 2],
    ) -> [[f64; 2]; 2] {
        // The joint guard pays off with the separate multiply/add chains on
        // baseline x86-64. Keep independent checks for the shorter FMA chains.
        let ((cbe, gbe), (cbc, gbc)) =
            if cfg!(all(target_arch = "x86_64", not(target_feature = "fma"))) {
                self.junctions(vbe, vbc)
            } else {
                (
                    self.junction_be_anchored(vbe),
                    self.junction_bc_anchored(vbc),
                )
            };
        self.eval_body::<false>(
            c,
            hq0,
            hq1,
            q,
            dq,
            vbe,
            vbc,
            cbe,
            gbe,
            cbc,
            gbc,
            y,
            [(0.0, 0.0); 2],
        )
    }

    #[cold]
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn eval_compact_anchored_extra(
        &mut self,
        c: f64,
        hq0: f64,
        hq1: f64,
        q: &mut [f64; 2],
        dq: &mut [[f64; 2]; 2],
        vbe: f64,
        vbc: f64,
        y: &mut [f64; 2],
        extra: [(f64, f64); 2],
    ) -> [[f64; 2]; 2] {
        let (cbe, gbe) = self.junction_be_anchored(vbe);
        let (cbc, gbc) = self.junction_bc_anchored(vbc);
        self.eval_body::<true>(c, hq0, hq1, q, dq, vbe, vbc, cbe, gbe, cbc, gbc, y, extra)
    }

    #[inline(always)]
    fn junction_be_anchored(&mut self, vbe: f64) -> (f64, f64) {
        if vbe >= self.neg3_vt {
            let iev = exp_anchor(
                vbe,
                self.inv_vt,
                self.is,
                &mut self.be_v_ref,
                &mut self.be_iev_ref,
            );
            (iev - self.is, iev * self.inv_vt)
        } else {
            let inv_v = 1.0 / vbe;
            let arg = self.neg3_vt_over_e * inv_v;
            let arg3 = arg * arg * arg;
            (-self.is * (1.0 + arg3), self.is * 3.0 * arg3 * inv_v)
        }
    }

    #[inline(always)]
    fn junction_bc_anchored(&mut self, vbc: f64) -> (f64, f64) {
        if vbc >= self.neg3_vt {
            let iev = exp_anchor(
                vbc,
                self.inv_vt,
                self.is,
                &mut self.bc_v_ref,
                &mut self.bc_iev_ref,
            );
            (iev - self.is, iev * self.inv_vt)
        } else {
            let inv_v = 1.0 / vbc;
            let arg = self.neg3_vt_over_e * inv_v;
            let arg3 = arg * arg * arg;
            (-self.is * (1.0 + arg3), self.is * 3.0 * arg3 * inv_v)
        }
    }

    #[inline(always)]
    #[allow(clippy::too_many_arguments)]
    fn eval_body<const HAS_EXTRA: bool>(
        &mut self,
        c: f64,
        hq0: f64,
        hq1: f64,
        q: &mut [f64; 2],
        dq: &mut [[f64; 2]; 2],
        vbe: f64,
        vbc: f64,
        cbe: f64,
        gbe: f64,
        cbc: f64,
        gbc: f64,
        y: &mut [f64; 2],
        extra: [(f64, f64); 2],
    ) -> [[f64; 2]; 2] {
        let cben = dev::GMIN * vbe;
        let cbcn = dev::GMIN * vbc;
        let x_vaf = self.inv_vaf * vbc;
        let one_m = 1.0 - x_vaf;
        let inv_one_m = if x_vaf.abs() <= 0.02 {
            // (1 + x)(1 + x^2)(1 + x^4) = 1 + x + ... + x^7; err <= 0.02^8 / 0.98 < 2.6e-14.
            let x2 = x_vaf * x_vaf;
            let x4 = x2 * x2;
            (1.0 + x_vaf) * (1.0 + x2) * (1.0 + x4)
        } else {
            1.0 / one_m
        };
        let dqbdvc_iqb = self.inv_vaf * inv_one_m;
        let (iqb, dqbdve_iqb) = if self.oik == 0.0 {
            (one_m, 0.0)
        } else {
            let u = 4.0 * self.oik * cbe;
            if u.abs() <= 1e-3 {
                // Exact Taylor of 2/(1 + sqrt(1+u)) and 1/(sqrt(1+u)*(1 + sqrt(1+u))):
                // |err| < 2.5e-13 for |u| <= 1e-3, avoiding both fsqrt and fdiv.
                let f1 = fma(u, fma(u, fma(u, -0.078_125, 0.125), -0.25), 1.0);
                let inv_denom = fma(u, fma(u, fma(u, -0.273_437_5, 0.3125), -0.375), 0.5);
                (one_m * f1, 2.0 * self.oik * gbe * inv_denom)
            } else {
                let arg = (1.0 + u).max(0.0);
                let sqarg = if arg != 0.0 { arg.sqrt() } else { 1.0 };
                let inv_denom = 1.0 / (sqarg * (1.0 + sqarg));
                (
                    2.0 * one_m * sqarg * inv_denom,
                    2.0 * self.oik * gbe * inv_denom,
                )
            }
        };
        let ct = (cbe - cbc) * iqb;
        let cc = ct - cbc * self.inv_br - cbcn;
        let cb = cbe * self.inv_bf + cben + cbc * self.inv_br + cbcn;
        let dcc_dvbe = gbe * iqb - ct * dqbdve_iqb;
        let dcc_dvbc = -gbc * iqb - ct * dqbdvc_iqb - gbc * self.inv_br - dev::GMIN;
        let dcb_dvbe = gbe * self.inv_bf + dev::GMIN;
        let dcb_dvbc = gbc * self.inv_br + dev::GMIN;
        let (qde, cde) = self.be.qc(vbe);
        let (qdc, cdc) = self.bc.qc(vbc);
        let (qtf, dqtf_dve, dqtf_dvc) = if self.tf != 0.0 && vbe > 0.0 {
            let ct_e = cbe * iqb;
            (
                self.tf * ct_e,
                self.tf * (gbe * iqb - ct_e * dqbdve_iqb),
                self.tf * (-ct_e * dqbdvc_iqb),
            )
        } else {
            (self.tf * cbe, self.tf * gbe, 0.0)
        };
        let (qbe, qbc, dqbe_dve, dqbc_dvc) = if HAS_EXTRA {
            (
                qtf + qde + extra[0].0,
                self.tr * cbc + qdc + extra[1].0,
                dqtf_dve + cde + extra[0].1,
                self.tr * gbc + cdc + extra[1].1,
            )
        } else {
            (
                qtf + qde,
                self.tr * cbc + qdc,
                dqtf_dve + cde,
                self.tr * gbc + cdc,
            )
        };
        let dqbe_dvc = dqtf_dvc;
        let iqbe = c * qbe - hq0;
        let iqbc = c * qbc - hq1;
        y[0] = cc - iqbc;
        y[1] = cb + iqbe + iqbc;
        q[0] = qbe;
        q[1] = qbc;
        dq[0] = [dqbe_dve, dqbe_dvc];
        dq[1] = [0.0, dqbc_dvc];
        [
            [dcc_dvbe, dcc_dvbc - c * dqbc_dvc],
            [
                dcb_dvbe + c * dqbe_dve,
                dcb_dvbc + c * (dqbe_dvc + dqbc_dvc),
            ],
        ]
    }
}

/// The Korg35 block's devices: Q2 and Q3 (controls `[vbe, vbc]` each), Q1 and the diode pair.
#[derive(Debug, Clone)]
pub struct Korg35Devices {
    pub(crate) q2: BjtP,
    q3: BjtP,
    /// Fast inline evaluators built from the same device cards (exact Gummel-Poon equations,
    /// using standard-library `f64::exp`/`f64::ln` without slice/scratch overhead).
    q_fast: [FastBjt; 2],
    q1_dep: [FastDepletion; 2],
    /// Q2's and Q3's depletion charges, when not the kit's own ([`Charges`]): the law (emitter
    /// junction, collector junction), and each junction's operating point (voltage, charge,
    /// capacitance) for [`Charges::Linear`].
    charges: Charges,
    /// The diodes' static current at the last two solutions, and whether to guess their
    /// voltage from it ([`Options::current_guess`]).
    id: [f64; 2],
    id_now: f64,
    current_guess: bool,
    current_limit: bool,
    dep: Option<Box<[DepletionTable; 2]>>,
    laws: [Depletion; 2],
    at_rest: [[(f64, f64, f64); 2]; 2],
    q1: OpenEmitter,
    d: DiodePair,
    /// The charges' companion factor and histories `[qbe2, qbc2, qbe3, qbc3, q1, qd]`.
    c: f64,
    hq: [f64; 6],
    hq_prev: [f64; 6],
    q: [f64; 6],
    dq: [[f64; 2]; 6],
}

/// The VCA's device: Q19.
#[derive(Debug, Clone)]
pub struct VcaDevices {
    q19: BjtP,
    c: f64,
    hq: [f64; 2],
    hq_prev: [f64; 2],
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
    /// Refines Newton's first guess `p` where a device knows better (none by default).
    fn guess(&self, _p: &mut [f64; P]) {}
    /// Limits Newton's update from `old` to `new` where a device's law would overshoot;
    /// returns whether it did (none by default).
    fn limit(&self, _old: &[f64; P], _new: &mut [f64; P]) -> bool {
        false
    }
    /// A new companion factor `c`, each charge's value and current kept (from its last two
    /// histories: `h_n = 2 c q_n - h_(n-1)`).
    fn recompanion(&mut self, c: f64);
    /// At `p`: `dy/dp`, the charges' `dq/dp`, and how the histories enter `y`.
    fn linear(&mut self, p: &[f64; P]) -> Linear<P>;
}

/// A block's devices linearised: `dy/dp`, `dq/dp`, and `dy/dh` of the charges' histories.
pub type Linear<const P: usize> = ([[f64; P]; P], [[f64; P]; P], [[f64; P]; P]);

/// How each charge's history enters a transistor's outputs `[ic - iqbc, ib + iqbe + iqbc]`
/// (each charge current `c q - h`), at controls and charges `at`.
fn bjt_histories<const P: usize>(gh: &mut [[f64; P]; P], at: usize) {
    gh[at][at + 1] = 1.0;
    gh[at + 1][at] = -1.0;
    gh[at + 1][at + 1] = -1.0;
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
    extra: [(f64, f64); 2],
) {
    let (mut out, mut jac) = ([0.0; 4], [0.0; 8]);
    m.eval(&p[at..at + 2], &mut out, &mut jac);
    // Depletion charges the device's own law leaves out (its emitter's, its collector's).
    out[2] += extra[0].0;
    jac[4] += extra[0].1;
    out[3] += extra[1].0;
    jac[7] += extra[1].1;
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

/// Block-diagonal `dy/dp` for a standalone Korg35 block (10 non-zero entries instead of a dense
/// 6x6 matrix).
#[derive(Debug, Clone, Copy)]
struct Korg35Jac {
    q2: [[f64; 2]; 2],
    q3: [[f64; 2]; 2],
    q1: f64,
    d: f64,
}

/// Block-diagonal `dy/dp` for the joined LP + KLM-307 VCA block (18 non-zero entries
/// instead of a dense 10x10 matrix).
#[derive(Debug, Clone, Copy)]
struct Klm307Jac {
    q2: [[f64; 2]; 2],
    q3: [[f64; 2]; 2],
    q1: f64,
    d: f64,
    v3: [[f64; 2]; 2],
    v4: [[f64; 2]; 2],
}

impl Korg35Devices {
    #[cold]
    #[inline(never)]
    fn extra_charges_cold(&self, p0: f64, p1: f64, p2: f64, p3: f64) -> [[(f64, f64); 2]; 2] {
        match (self.charges, &self.dep) {
            (Charges::Table, Some(t)) => [[t[0].qc(p0), t[1].qc(p1)], [t[0].qc(p2), t[1].qc(p3)]],
            (Charges::Linear, _) => {
                let p = [p0, p1, p2, p3];
                [
                    std::array::from_fn(|j| {
                        let (v0, q0, c0) = self.at_rest[0][j];
                        (q0 + c0 * (p[j] - v0), c0)
                    }),
                    std::array::from_fn(|j| {
                        let (v0, q0, c0) = self.at_rest[1][j];
                        (q0 + c0 * (p[2 + j] - v0), c0)
                    }),
                ]
            }
            _ => [[(0.0, 0.0); 2]; 2],
        }
    }

    /// Compact block-diagonal evaluation for a standalone Korg35 block (`HP` or early-VCA `LP`),
    /// avoiding `BjtP` slice indirection, `libm` calls, and dense 6x6 scratch matrices.
    #[inline]
    fn eval_compact(&mut self, p: &[f64; 6], y: &mut [f64; 6]) -> Korg35Jac {
        let c = self.c;
        let (mut y01, mut y23) = ([0.0; 2], [0.0; 2]);
        let (mut q01, mut q23) = ([0.0; 2], [0.0; 2]);
        let (mut dq01, mut dq23) = ([[0.0; 2]; 2], [[0.0; 2]; 2]);
        let (q2, q3) = if matches!(self.charges, Charges::Full | Charges::None) {
            let q2 = self.q_fast[0].eval_compact_anchored(
                c, self.hq[0], self.hq[1], &mut q01, &mut dq01, p[0], p[1], &mut y01,
            );
            let q3 = self.q_fast[1].eval_compact_anchored(
                c, self.hq[2], self.hq[3], &mut q23, &mut dq23, p[2], p[3], &mut y23,
            );
            (q2, q3)
        } else {
            let [e2, e3] = self.extra_charges_cold(p[0], p[1], p[2], p[3]);
            let q2 = self.q_fast[0].eval_compact_anchored_extra(
                c, self.hq[0], self.hq[1], &mut q01, &mut dq01, p[0], p[1], &mut y01, e2,
            );
            let q3 = self.q_fast[1].eval_compact_anchored_extra(
                c, self.hq[2], self.hq[3], &mut q23, &mut dq23, p[2], p[3], &mut y23, e3,
            );
            (q2, q3)
        };
        self.q[0] = q01[0];
        self.q[1] = q01[1];
        self.q[2] = q23[0];
        self.q[3] = q23[1];
        self.dq[0] = dq01[0];
        self.dq[1] = dq01[1];
        self.dq[2] = dq23[0];
        self.dq[3] = dq23[1];
        y[0] = y01[0];
        y[1] = y01[1];
        y[2] = y23[0];
        y[3] = y23[1];
        let [q1_be, q1_bc] = &mut self.q1_dep;
        let (i1, g1, q1, cq1) = self.q1.eval_fast(p[4], q1_be, q1_bc);
        y[4] = i1 + c * q1 - self.hq[4];
        self.q[4] = q1;
        self.dq[4] = [cq1, 0.0];
        let (id, gd, qd, cqd) = self.d.eval_fast_anchored(p[5]);
        self.id_now = id;
        y[5] = id + c * qd - self.hq[5];
        self.q[5] = qd;
        self.dq[5] = [cqd, 0.0];
        Korg35Jac {
            q2,
            q3,
            q1: g1 + c * cq1,
            d: gd + c * cqd,
        }
    }
    /// [`Devices::eval`] on the first six controls of a block of `P` (a Korg35's alone, or the
    /// low-pass joined to the KLM-307's VCA, [`Klm307Devices`]): the same arithmetic at any `P`.
    #[inline]
    fn eval_into<const P: usize>(&mut self, p: &[f64; P], y: &mut [f64; P], f: &mut [[f64; P]; P]) {
        let c = self.c;
        let extra = |k: usize, at: usize| -> [(f64, f64); 2] {
            match (self.charges, &self.dep) {
                (Charges::Table, Some(t)) => [t[0].qc(p[at]), t[1].qc(p[at + 1])],
                (Charges::Linear, _) => std::array::from_fn(|j| {
                    let (v0, q0, c0) = self.at_rest[k][j];
                    (q0 + c0 * (p[at + j] - v0), c0)
                }),
                _ => [(0.0, 0.0); 2],
            }
        };
        let (e2, e3) = (extra(0, 0), extra(1, 2));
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
            e2,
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
            e3,
        );
        let (i, g, q, cq) = self.q1.eval(p[4]);
        y[4] = i + c * q - self.hq[4];
        f[4][4] = g + c * cq;
        self.q[4] = q;
        self.dq[4] = [cq, 0.0];
        // The pair: D9 (or D21) forward at +v, D10 (or D20) at -v.
        let (i, g, q, cq) = self.d.eval(p[5]);
        self.id_now = i;
        y[5] = i + c * q - self.hq[5];
        f[5][5] = g + c * cq;
        self.q[5] = q;
        self.dq[5] = [cq, 0.0];
    }

    #[cold]
    #[inline(never)]
    fn limit_cold(&self, v0: f64, v1: f64) -> Option<f64> {
        if v1.abs() <= 3.0 * self.d.vte || v1.abs() <= v0.abs() && v0 * v1 > 0.0 {
            return None;
        }
        let (i0, g0) = self.d.static_at(v0);
        let v = self.d.voltage(i0 + g0 * (v1 - v0));
        if v.abs() < v1.abs() && v * v1 > 0.0 {
            Some(v)
        } else {
            None
        }
    }

    /// [`Devices::limit`] on the first six controls of a block of `P`.
    #[inline(always)]
    fn limit_into<const P: usize>(&self, old: &[f64; P], new: &mut [f64; P]) -> bool {
        // The pair's update outward along its exponential taken to the voltage its current
        // would reach on its tangent at the old voltage (the overshoot otherwise comes back one
        // `n vt` an iteration).
        if !self.current_limit {
            return false;
        }
        if let Some(v) = self.limit_cold(old[5], new[5]) {
            new[5] = v;
            true
        } else {
            false
        }
    }

    #[cold]
    #[inline(never)]
    fn guess_cold(&self) -> f64 {
        self.d.voltage(2.0 * self.id[0] - self.id[1])
    }

    /// [`Devices::guess`] on the first six controls of a block of `P`.
    #[inline(always)]
    fn guess_into<const P: usize>(&self, p: &mut [f64; P]) {
        if self.current_guess {
            // The pair's current moves smoothly where its voltage jumps (a clipper's): the
            // voltage at the current extrapolated from the last two, through the pair's law.
            p[5] = self.guess_cold();
        }
    }

    /// [`Devices::commit`] from the first six controls' updates of a block of `P`.
    #[inline]
    fn commit_from<const P: usize>(&mut self, dp: &[f64; P]) {
        self.id = [self.id_now, self.id[0]];
        self.hq_prev = self.hq;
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

    /// [`Devices::rest`] at the first six controls of a block of `P`.
    fn rest_at<const P: usize>(&mut self, p: &[f64; P]) {
        for k in 0..2 {
            for j in 0..2 {
                let v = p[2 * k + j];
                let (q, c) = self.laws[j].qc(v);
                self.at_rest[k][j] = (v, q, c);
            }
        }
        let (mut y, mut f) = ([0.0; P], [[0.0; P]; P]);
        self.eval_into(p, &mut y, &mut f);
        for i in 0..6 {
            self.hq[i] = self.c * self.q[i];
        }
        self.hq_prev = self.hq;
    }

    /// [`Devices::linear`]'s `dq/dp` and `dy/dh` entries for the first six controls of a block
    /// of `P` (its `dy/dp` from the last evaluation).
    fn linear_into<const P: usize>(&self, dq: &mut [[f64; P]; P], gh: &mut [[f64; P]; P]) {
        for (i, at) in [0, 0, 2, 2, 4, 5].into_iter().enumerate() {
            dq[i][at] = self.dq[i][0];
            if i < 4 {
                dq[i][at + 1] = self.dq[i][1];
            }
        }
        bjt_histories(gh, 0);
        bjt_histories(gh, 2);
        gh[4][4] = -1.0;
        gh[5][5] = -1.0;
    }
}

impl Devices<6> for Korg35Devices {
    const BLOCKS: &'static [(usize, usize)] = &[(0, 2), (2, 2), (4, 1), (5, 1)];
    #[inline]
    fn eval(&mut self, p: &[f64; 6], y: &mut [f64; 6], f: &mut [[f64; 6]; 6]) {
        self.eval_into(p, y, f);
    }

    fn recompanion(&mut self, c: f64) {
        for i in 0..6 {
            let (q, iq) = (
                (self.hq[i] + self.hq_prev[i]) / (2.0 * self.c),
                (self.hq[i] - self.hq_prev[i]) / 2.0,
            );
            self.hq[i] = c * q + iq;
            self.hq_prev[i] = c * q - iq;
        }
        self.c = c;
    }

    fn limit(&self, old: &[f64; 6], new: &mut [f64; 6]) -> bool {
        self.limit_into(old, new)
    }

    fn guess(&self, p: &mut [f64; 6]) {
        self.guess_into(p);
    }

    fn commit(&mut self, dp: &[f64; 6]) {
        self.commit_from(dp);
    }

    fn rest(&mut self, p: &[f64; 6]) {
        self.rest_at(p);
    }

    fn linear(&mut self, p: &[f64; 6]) -> Linear<6> {
        let (mut y, mut f) = ([0.0; 6], [[0.0; 6]; 6]);
        self.eval(p, &mut y, &mut f);
        let (mut dq, mut gh) = ([[0.0; 6]; 6], [[0.0; 6]; 6]);
        self.linear_into(&mut dq, &mut gh);
        (f, dq, gh)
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
            [(0.0, 0.0); 2],
        );
    }

    fn recompanion(&mut self, c: f64) {
        for i in 0..2 {
            let (q, iq) = (
                (self.hq[i] + self.hq_prev[i]) / (2.0 * self.c),
                (self.hq[i] - self.hq_prev[i]) / 2.0,
            );
            self.hq[i] = c * q + iq;
            self.hq_prev[i] = c * q - iq;
        }
        self.c = c;
    }

    fn commit(&mut self, dp: &[f64; 2]) {
        self.hq_prev = self.hq;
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
        self.hq_prev = self.hq;
    }

    fn linear(&mut self, p: &[f64; 2]) -> Linear<2> {
        let (mut y, mut f) = ([0.0; 2], [[0.0; 2]; 2]);
        self.eval(p, &mut y, &mut f);
        let mut gh = [[0.0; 2]; 2];
        bjt_histories(&mut gh, 0);
        (f, self.dq, gh)
    }
}

/// The low-pass joined to the KLM-307's VCA ([`Klm307Stage`]): the low-pass's Korg35 devices on
/// controls 0 to 5, as in its own block, then the VCA's Q3 and Q4 (`[vbe, vbc]` each) on 6 to 9.
/// The two parts keep their own companion factors: the low-pass's prewarped, the VCA's not.
#[derive(Debug, Clone)]
pub struct Klm307Devices {
    pub(crate) lp: Korg35Devices,
    /// Q3 and Q4 (the selected 2SC945 pair).
    q: [BjtP; 2],
    /// Fast inline evaluators built from the same device cards for [`Klm307Devices::eval_compact`].
    lp_q_fast: [FastBjt; 2],
    lp_q1_dep: [FastDepletion; 2],
    vca_q_fast: [FastBjt; 2],
    /// The VCA's companion factor and its charges' histories `[qbe3, qbc3, qbe4, qbc4]`.
    c: f64,
    hq: [f64; 4],
    hq_prev: [f64; 4],
    qv: [f64; 4],
    dq: [[f64; 2]; 4],
}

impl Klm307Devices {
    /// New companion factors (the low-pass's, the VCA's), each charge's value and current kept.
    pub fn recompanion_each(&mut self, c_lp: f64, c_vca: f64) {
        self.lp.recompanion(c_lp);
        for i in 0..4 {
            let (q, iq) = (
                (self.hq[i] + self.hq_prev[i]) / (2.0 * self.c),
                (self.hq[i] - self.hq_prev[i]) / 2.0,
            );
            self.hq[i] = c_vca * q + iq;
            self.hq_prev[i] = c_vca * q - iq;
        }
        self.c = c_vca;
    }

    /// Evaluates the joined block's devices into `y` and returns its compact block-diagonal
    /// Jacobian [`Klm307Jac`], avoiding a dense 10x10 scratch matrix.
    #[inline]
    fn eval_compact(&mut self, p: &[f64; 10], y: &mut [f64; 10]) -> Klm307Jac {
        let c_lp = self.lp.c;
        let (mut y01, mut y23) = ([0.0; 2], [0.0; 2]);
        let (mut q01, mut q23) = ([0.0; 2], [0.0; 2]);
        let (mut dq01, mut dq23) = ([[0.0; 2]; 2], [[0.0; 2]; 2]);
        let (q2, q3) = if matches!(self.lp.charges, Charges::Full | Charges::None) {
            let q2 = self.lp_q_fast[0].eval_compact_anchored(
                c_lp,
                self.lp.hq[0],
                self.lp.hq[1],
                &mut q01,
                &mut dq01,
                p[0],
                p[1],
                &mut y01,
            );
            let q3 = self.lp_q_fast[1].eval_compact_anchored(
                c_lp,
                self.lp.hq[2],
                self.lp.hq[3],
                &mut q23,
                &mut dq23,
                p[2],
                p[3],
                &mut y23,
            );
            (q2, q3)
        } else {
            let [e2, e3] = self.lp.extra_charges_cold(p[0], p[1], p[2], p[3]);
            let q2 = self.lp_q_fast[0].eval_compact_anchored_extra(
                c_lp,
                self.lp.hq[0],
                self.lp.hq[1],
                &mut q01,
                &mut dq01,
                p[0],
                p[1],
                &mut y01,
                e2,
            );
            let q3 = self.lp_q_fast[1].eval_compact_anchored_extra(
                c_lp,
                self.lp.hq[2],
                self.lp.hq[3],
                &mut q23,
                &mut dq23,
                p[2],
                p[3],
                &mut y23,
                e3,
            );
            (q2, q3)
        };
        self.lp.q[0] = q01[0];
        self.lp.q[1] = q01[1];
        self.lp.q[2] = q23[0];
        self.lp.q[3] = q23[1];
        self.lp.dq[0] = dq01[0];
        self.lp.dq[1] = dq01[1];
        self.lp.dq[2] = dq23[0];
        self.lp.dq[3] = dq23[1];
        y[0] = y01[0];
        y[1] = y01[1];
        y[2] = y23[0];
        y[3] = y23[1];
        let [q1_be, q1_bc] = &mut self.lp_q1_dep;
        let (i1, g1, q1, cq1) = self.lp.q1.eval_fast(p[4], q1_be, q1_bc);
        y[4] = i1 + c_lp * q1 - self.lp.hq[4];
        self.lp.q[4] = q1;
        self.lp.dq[4] = [cq1, 0.0];
        let (id, gd, qd, cqd) = self.lp.d.eval_fast_anchored(p[5]);
        self.lp.id_now = id;
        y[5] = id + c_lp * qd - self.lp.hq[5];
        self.lp.q[5] = qd;
        self.lp.dq[5] = [cqd, 0.0];
        let c_v = self.c;
        let (mut y67, mut y89) = ([0.0; 2], [0.0; 2]);
        let (mut qv01, mut qv23) = ([0.0; 2], [0.0; 2]);
        let (mut dqv01, mut dqv23) = ([[0.0; 2]; 2], [[0.0; 2]; 2]);
        let v3 = self.vca_q_fast[0].eval_compact_anchored(
            c_v, self.hq[0], self.hq[1], &mut qv01, &mut dqv01, p[6], p[7], &mut y67,
        );
        let v4 = self.vca_q_fast[1].eval_compact_anchored(
            c_v, self.hq[2], self.hq[3], &mut qv23, &mut dqv23, p[8], p[9], &mut y89,
        );
        self.qv[0] = qv01[0];
        self.qv[1] = qv01[1];
        self.qv[2] = qv23[0];
        self.qv[3] = qv23[1];
        self.dq[0] = dqv01[0];
        self.dq[1] = dqv01[1];
        self.dq[2] = dqv23[0];
        self.dq[3] = dqv23[1];
        y[6] = y67[0];
        y[7] = y67[1];
        y[8] = y89[0];
        y[9] = y89[1];
        Klm307Jac {
            q2,
            q3,
            q1: g1 + c_lp * cq1,
            d: gd + c_lp * cqd,
            v3,
            v4,
        }
    }

    #[inline]
    fn commit_compact(&mut self, dp: &[f64; 10]) {
        self.lp.commit_from(dp);
        self.hq_prev = self.hq;
        for i in 0..4 {
            let at = 6 + 2 * (i / 2);
            let q = self.qv[i] - self.dq[i][0] * dp[at] - self.dq[i][1] * dp[at + 1];
            self.hq[i] = 2.0 * self.c * q - self.hq[i];
        }
    }

    /// Each control's charge's companion factor (the low-pass's six, the VCA's four), for the
    /// block's linearisation ([`Block::linearised_each`]).
    pub fn companions(&self) -> [f64; 10] {
        std::array::from_fn(|i| if i < 6 { self.lp.c } else { self.c })
    }
}

impl Devices<10> for Klm307Devices {
    const BLOCKS: &'static [(usize, usize)] = &[(0, 2), (2, 2), (4, 1), (5, 1), (6, 2), (8, 2)];
    #[inline]
    fn eval(&mut self, p: &[f64; 10], y: &mut [f64; 10], f: &mut [[f64; 10]; 10]) {
        self.lp.eval_into(p, y, f);
        for k in 0..2 {
            bjt_into(
                &self.q[k],
                self.c,
                &self.hq[2 * k..2 * k + 2],
                &mut self.qv[2 * k..2 * k + 2],
                &mut self.dq[2 * k..2 * k + 2],
                p,
                6 + 2 * k,
                y,
                f,
                [(0.0, 0.0); 2],
            );
        }
    }

    /// Both parts at one factor (the trait's); [`Klm307Devices::recompanion_each`] sets each.
    fn recompanion(&mut self, c: f64) {
        self.recompanion_each(c, c);
    }

    fn limit(&self, old: &[f64; 10], new: &mut [f64; 10]) -> bool {
        self.lp.limit_into(old, new)
    }

    fn guess(&self, p: &mut [f64; 10]) {
        self.lp.guess_into(p);
    }

    fn commit(&mut self, dp: &[f64; 10]) {
        self.lp.commit_from(dp);
        self.hq_prev = self.hq;
        for i in 0..4 {
            let at = 6 + 2 * (i / 2);
            let q = self.qv[i] - self.dq[i][0] * dp[at] - self.dq[i][1] * dp[at + 1];
            self.hq[i] = 2.0 * self.c * q - self.hq[i];
        }
    }

    fn rest(&mut self, p: &[f64; 10]) {
        self.lp.rest_at(p);
        let (mut y, mut f) = ([0.0; 10], [[0.0; 10]; 10]);
        self.eval(p, &mut y, &mut f);
        for i in 0..4 {
            self.hq[i] = self.c * self.qv[i];
        }
        self.hq_prev = self.hq;
    }

    fn linear(&mut self, p: &[f64; 10]) -> Linear<10> {
        let (mut y, mut f) = ([0.0; 10], [[0.0; 10]; 10]);
        self.eval(p, &mut y, &mut f);
        let (mut dq, mut gh) = ([[0.0; 10]; 10], [[0.0; 10]; 10]);
        self.lp.linear_into(&mut dq, &mut gh);
        for i in 0..4 {
            let at = 6 + 2 * (i / 2);
            dq[6 + i][at] = self.dq[i][0];
            dq[6 + i][at + 1] = self.dq[i][1];
        }
        bjt_histories(&mut gh, 6);
        bjt_histories(&mut gh, 8);
        (f, dq, gh)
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
    /// Newton's tolerance, V ([`TOL`] unless a study sets it).
    pub tol: f64,
    /// Each capacitor's companion conductance.
    gcap: [f64; S],
    /// Rest capacitor voltages and port voltages for zero-allocation real-time resets.
    rest_v: [f64; S],
    rest_p: [f64; P],
    /// The next step's first guess: 0 the last solution, 1 the line through the last two, 2
    /// the parabola through the last three (whichever guessed best at this step).
    guess: u8,
    p3: [f64; P],
    /// The options' Newton limit, guesses allowed (1 or 2) and chord tolerance.
    limit: f64,
    order: u8,
    chord: f64,
    /// Whether to guess one oscillation period back ([`Options::period`]): the solutions'
    /// history, the step count, the tracked control's mean and its last two rising crossings
    /// of it (in steps). The tracked control is the last ([`Block::tracking`]).
    periodic: bool,
    track: usize,
    hist: [[f64; P]; 32],
    count: u64,
    mean: f64,
    crossings: [f64; 2],
    /// The last factorised Jacobian (LU with its pivots), controls, and rank-1 diode column data.
    lu: [[f64; P]; P],
    piv: [usize; P],
    piv_u8: [u8; P],
    p_lu: [f64; P],
    lu_w: [f64; P],
    lu_d: f64,
    have_lu: bool,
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
            tol: TOL,
            gcap: std::array::from_fn(|i| r.gcap[i]),
            rest_v: [0.0; S],
            rest_p: [0.0; P],
            guess: 1,
            p3: [0.0; P],
            periodic: false,
            track: P - 1,
            hist: [[0.0; P]; 32],
            count: 0,
            mean: 0.0,
            crossings: [f64::NAN; 2],
            limit: Options::DEFAULT.limit,
            order: 1,
            chord: 0.0,
            lu: [[0.0; P]; P],
            piv: [0; P],
            piv_u8: [0; P],
            p_lu: [0.0; P],
            lu_w: [0.0; P],
            lu_d: 0.0,
            have_lu: false,
        }
    }

    /// The block with the solve's `options`.
    pub fn with(mut self, o: Options) -> Self {
        self.limit = o.limit;
        self.order = match o.start {
            Start::Line => 1,
            Start::Parabola => 2,
        };
        self.chord = o.chord;
        self.periodic = o.period;
        self
    }

    /// The block with the period start tracking control `i` (the last by default): the one that
    /// swings with an oscillation, a Korg35's limiting diodes.
    pub fn tracking(mut self, i: usize) -> Self {
        assert!(i < P, "control {i} of {P}");
        self.track = i;
        self
    }

    /// Initialise a newly prepared block at rest, without extrapolating its first guess
    /// from zero. Device charge histories must be initialised by the caller as well.
    pub fn initialise_at_rest(&mut self, history: [f64; S], controls: [f64; P]) {
        for i in 0..S {
            self.rest_v[i] = if self.gcap[i] != 0.0 {
                history[i] / self.gcap[i]
            } else {
                0.0
            };
        }
        self.rest_p = controls;
        self.h = history;
        self.h_prev = history;
        self.p1 = controls;
        self.p2 = controls;
        self.p3 = controls;
        self.guess = 0;
        self.have_lu = false;
        self.count = 0;
        self.crossings = [f64::NAN; 2];
    }

    /// Resets capacitor and control histories back to the cached rest operating point
    /// (zero allocations). Device charge histories must be reset by the caller as well.
    pub fn reset_to_rest(&mut self) {
        for i in 0..S {
            self.h[i] = self.gcap[i] * self.rest_v[i];
        }
        self.h_prev = self.h;
        self.p1 = self.rest_p;
        self.p2 = self.rest_p;
        self.p3 = self.rest_p;
        self.y = [0.0; P];
        self.guess = 0;
        self.have_lu = false;
        self.count = 0;
        self.crossings = [f64::NAN; 2];
    }

    /// The guess one oscillation period back: the period from the tracked control's last two
    /// rising crossings of its mean, steady within 5 %, between 3 and 28 steps; the solutions'
    /// history interpolated there by the cubic through four steps.
    #[inline(always)]
    fn period_guess(&self) -> Option<[f64; P]> {
        if !self.periodic || self.count < 34 {
            return None;
        }
        let t = self.crossings[1] - self.crossings[0];
        let last = self.count as f64 - self.crossings[1];
        if !(3.0..=28.0).contains(&t) || !(0.0..=1.5 * t).contains(&last) {
            return None;
        }
        self.period_guess_interp(t)
    }

    #[inline(never)]
    fn period_guess_interp(&self, t: f64) -> Option<[f64; P]> {
        // The step being solved is `count`; one period back lies between steps.
        let back = self.count as f64 - t;
        let k = back.floor();
        let x = back - k;
        let at = |j: f64| -> &[f64; P] { &self.hist[(j as u64 % 32) as usize] };
        if k + 2.0 > self.count as f64 - 1.0 {
            return None;
        }
        // Lagrange's cubic through steps k - 1 to k + 2, at k + x.
        let w = [
            -x * (x - 1.0) * (x - 2.0) / 6.0,
            (x + 1.0) * (x - 1.0) * (x - 2.0) / 2.0,
            -(x + 1.0) * x * (x - 2.0) / 2.0,
            (x + 1.0) * x * (x - 1.0) / 6.0,
        ];
        let (a, b, c, d) = (at(k - 1.0), at(k), at(k + 1.0), at(k + 2.0));
        Some(std::array::from_fn(|i| {
            w[0] * a[i] + w[1] * b[i] + w[2] * c[i] + w[3] * d[i]
        }))
    }

    #[cold]
    #[inline(never)]
    fn select_guess_order2(&mut self, p: &[f64; P], period: Option<[f64; P]>) {
        let mut err = [0.0f64, 0.0, 0.0, f64::INFINITY];
        for i in 0..P {
            err[0] = err[0].max((p[i] - self.p1[i]).abs());
            err[1] = err[1].max((p[i] - 2.0 * self.p1[i] + self.p2[i]).abs());
            err[2] = err[2].max((p[i] - 3.0 * (self.p1[i] - self.p2[i]) - self.p3[i]).abs());
        }
        self.p3 = self.p2;
        if let Some(q) = period {
            err[3] = (0..P).fold(0.0f64, |m, i| m.max((p[i] - q[i]).abs()));
        }
        self.guess = (0..=self.order as usize)
            .chain(self.periodic.then_some(3))
            .min_by(|&a, &b| err[a].total_cmp(&err[b]))
            .unwrap_or(1) as u8;
    }

    /// After a change of step by `ratio` (new over old): the line and parabola through the last
    /// solutions rescaled to the new step, the period start's crossings forgotten.
    pub fn rescale(&mut self, ratio: f64) {
        for i in 0..P {
            self.p2[i] = self.p1[i] - (self.p1[i] - self.p2[i]) * ratio;
            self.p3[i] = self.p1[i] - (self.p1[i] - self.p3[i]) * ratio;
        }
        self.crossings = [f64::NAN; 2];
    }

    /// The last period the start tracked, steps (NaN before two crossings).
    pub fn period_steps(&self) -> f64 {
        self.crossings[1] - self.crossings[0]
    }

    /// Records the step's solution and the tracked control's crossings.
    #[inline]
    fn track(&mut self, p: &[f64; P]) {
        if !self.periodic {
            return;
        }
        let tr = self.track.min(P - 1);
        let v = p[tr];
        let prev = self.hist[((self.count + 31) % 32) as usize][tr];
        self.mean += 0.01 * (v - self.mean);
        if self.count > 0 && prev < self.mean && v >= self.mean {
            let at = self.count as f64 - 1.0 + (self.mean - prev) / (v - prev);
            self.crossings = [self.crossings[1], at];
        }
        self.hist[(self.count % 32) as usize] = *p;
        self.count += 1;
    }

    /// The same block with new equations (a pot moved), its state kept: each capacitor's
    /// history is its own voltage and current, whatever the network around it.
    pub fn retarget(&mut self, r: &Reduced) {
        let mut b = Block::new(r);
        // Each capacitor's voltage and current from its last two histories, then its history
        // at the new conductance.
        for i in 0..S {
            let v = (self.h[i] + self.h_prev[i]) / (2.0 * self.gcap[i]);
            let cur = (self.h[i] - self.h_prev[i]) / 2.0;
            b.h[i] = b.gcap[i] * v + cur;
            b.h_prev[i] = b.gcap[i] * v - cur;
        }
        b.p1 = self.p1;
        b.p2 = self.p2;
        b.y = self.y;
        b.tol = self.tol;
        b.rest_v = self.rest_v;
        b.rest_p = self.rest_p;
        b.p3 = self.p3;
        b.limit = self.limit;
        b.order = self.order;
        b.chord = self.chord;
        b.periodic = self.periodic;
        b.track = self.track;
        b.hist = self.hist;
        b.count = self.count;
        b.mean = self.mean;
        b.crossings = self.crossings;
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
        // The first guess: the last solution, or the line or parabola through the last ones,
        // whichever guessed best at the step before (a filter oscillating at a few samples a
        // period is better held).
        let period = self.period_guess();
        let taken = match (self.guess, period) {
            (3, None) => 1,
            (g, _) => g as usize,
        };
        n.guesses[taken] += 1;
        let mut p: [f64; P] = match (self.guess, period) {
            (0, _) => self.p1,
            (1, _) => std::array::from_fn(|i| 2.0 * self.p1[i] - self.p2[i]),
            (3, Some(q)) => q,
            _ => std::array::from_fn(|i| 3.0 * (self.p1[i] - self.p2[i]) + self.p3[i]),
        };
        d.guess(&mut p);
        let (mut y, mut f) = ([0.0; P], [[0.0; P]; P]);
        let mut it = 0;
        let mut retried = false;
        loop {
            d.eval(&p, &mut y, &mut f);
            it += 1;
            let mut r = [0.0; P];
            for i in 0..P {
                let mut s = p[i] - p0[i];
                for l in 0..P {
                    s -= self.k[i][l] * y[l];
                }
                r[i] = s;
            }
            let moved = (0..P).fold(0.0f64, |m, i| m.max((p[i] - self.p_lu[i]).abs()));
            if !(self.have_lu && moved < self.chord) {
                // `I - K dy/dp`, each column through its device's block alone.
                let mut jm = [[0.0; P]; P];
                for i in 0..P {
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
                factor(&mut jm, &mut self.piv);
                self.lu = jm;
                self.p_lu = p;
                self.have_lu = true;
            }
            back(&self.lu, &self.piv, &mut r);
            let big = r.iter().fold(0.0f64, |m, v| m.max(v.abs()));
            if big > self.limit {
                let s = self.limit / big;
                r.iter_mut().for_each(|v| *v *= s);
            }
            let before = p;
            for i in 0..P {
                p[i] -= r[i];
            }
            let limited = d.limit(&before, &mut p);
            if limited && it < CAP {
                continue;
            }
            // A start that has not converged in RETRY iterations (a guess from a filter
            // oscillating at few samples a period can land where Newton cycles) is dropped once
            // for the last solution.
            if it == RETRY && big > self.tol && !retried && self.guess != 0 {
                p = self.p1;
                retried = true;
                n.retries += 1;
                continue;
            }
            if big <= self.tol || it >= CAP || !big.is_finite() {
                if big > self.tol || !big.is_finite() {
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
        let mut err = [0.0f64, 0.0, 0.0, f64::INFINITY];
        for i in 0..P {
            err[0] = err[0].max((p[i] - self.p1[i]).abs());
            err[1] = err[1].max((p[i] - 2.0 * self.p1[i] + self.p2[i]).abs());
            err[2] = err[2].max((p[i] - 3.0 * (self.p1[i] - self.p2[i]) - self.p3[i]).abs());
        }
        if let Some(q) = period {
            err[3] = (0..P).fold(0.0f64, |m, i| m.max((p[i] - q[i]).abs()));
        }
        self.guess = (0..=self.order as usize)
            .chain(self.periodic.then_some(3))
            .min_by(|&a, &b| err[a].total_cmp(&err[b]))
            .unwrap_or(1) as u8;
        self.track(&p);
        self.p3 = self.p2;
        self.p2 = self.p1;
        self.p1 = p;
        self.y = y;
        o
    }
}

impl Block<8, 6, 4, 2> {
    /// Verifies the topological zero entries of the REV 1 high-pass Korg35 linear network.
    pub(crate) fn check_hp_sparsity(&self) {
        for i in [1, 4] {
            for j in 0..8 {
                assert!(self.ap[i][j] == 0.0, "hp ap[{i}][{j}] = {}", self.ap[i][j]);
            }
        }
        for j in 1..6 {
            assert!(self.ap[2][j] == 0.0, "hp ap[2][{j}] = {}", self.ap[2][j]);
        }
        for i in [0, 2, 3, 5] {
            assert!(self.bp[i][2] == 0.0, "hp bp[{i}][2] = {}", self.bp[i][2]);
        }
        assert!(self.bp[1][1] == 0.0 && self.bp[1][2] == 0.0 && self.bp[1][3] == 0.0);
        assert!(self.bp[4][1] == 0.0);
        assert!(self.k[1][2] == 0.0 && self.k[1][5] == 0.0);
        assert!(self.k[2][0] == 0.0 && self.k[2][5] == 0.0);
        assert!(self.k[4][0] == 0.0 && self.k[4][2] == 0.0 && self.k[4][5] == 0.0);
        assert!(self.k[5][4] == 0.0);
        for i in [0, 6, 7] {
            for j in 1..6 {
                assert!(self.phi[i][j] == 0.0);
            }
            for j in [0, 1, 4, 5] {
                assert!(self.psi[i][j] == 0.0);
            }
        }
        for i in 1..6 {
            assert!(self.psi[i][4] == 0.0);
        }
        for i in 0..8 {
            assert!(self.gam[i][2] == 0.0);
        }
        for j in 1..6 {
            assert!(self.ao[1][j] == 0.0);
        }
        assert!(self.bo[0][2] == 0.0);
        assert!(self.ko[0][4] == 0.0);
        assert!(self.ko[1][0] == 0.0 && self.ko[1][1] == 0.0 && self.ko[1][5] == 0.0);
    }

    #[cold]
    #[inline(never)]
    fn chord_solve_6x6(&mut self, jac: &Korg35Jac, p: &[f64; 6], r: &mut [f64; 6]) {
        let moved = (0..6).fold(0.0f64, |m, i| m.max((p[i] - self.p_lu[i]).abs()));
        if !(self.have_lu && moved < self.chord) {
            let mut jm = [[0.0; 6]; 6];
            for i in 0..6 {
                let row = &self.k[i];
                jm[i][0] = -(row[0] * jac.q2[0][0] + row[1] * jac.q2[1][0]);
                jm[i][1] = -(row[0] * jac.q2[0][1] + row[1] * jac.q2[1][1]);
                jm[i][2] = -(row[2] * jac.q3[0][0] + row[3] * jac.q3[1][0]);
                jm[i][3] = -(row[2] * jac.q3[0][1] + row[3] * jac.q3[1][1]);
                jm[i][4] = -(row[4] * jac.q1);
                jm[i][5] = -(row[5] * jac.d);
                jm[i][i] += 1.0;
            }
            factor(&mut jm, &mut self.piv);
            self.lu = jm;
            self.p_lu = *p;
            self.have_lu = true;
        }
        back(&self.lu, &self.piv, r);
    }

    #[inline(never)]
    fn refactor_hp_and_solve(&mut self, jac: &Korg35Jac, p: &[f64; 6], r: &mut [f64; 6]) {
        let k = &self.k;
        let jm = &mut self.lu;
        jm[0][0] = 1.0 - (k[0][0] * jac.q2[0][0] + k[0][1] * jac.q2[1][0]);
        jm[0][1] = -(k[0][0] * jac.q2[0][1] + k[0][1] * jac.q2[1][1]);
        jm[0][2] = -(k[0][2] * jac.q3[0][0] + k[0][3] * jac.q3[1][0]);
        jm[0][3] = -(k[0][2] * jac.q3[0][1] + k[0][3] * jac.q3[1][1]);
        jm[0][4] = -(k[0][4] * jac.q1);
        jm[0][5] = -(k[0][5] * jac.d);

        jm[1][0] = -(k[1][0] * jac.q2[0][0] + k[1][1] * jac.q2[1][0]);
        jm[1][1] = 1.0 - (k[1][0] * jac.q2[0][1] + k[1][1] * jac.q2[1][1]);
        jm[1][2] = -(k[1][3] * jac.q3[1][0]);
        jm[1][3] = -(k[1][3] * jac.q3[1][1]);
        jm[1][4] = -(k[1][4] * jac.q1);
        jm[1][5] = 0.0;

        jm[2][0] = -(k[2][1] * jac.q2[1][0]);
        jm[2][1] = -(k[2][1] * jac.q2[1][1]);
        jm[2][2] = 1.0 - (k[2][2] * jac.q3[0][0] + k[2][3] * jac.q3[1][0]);
        jm[2][3] = -(k[2][2] * jac.q3[0][1] + k[2][3] * jac.q3[1][1]);
        jm[2][4] = -(k[2][4] * jac.q1);
        jm[2][5] = 0.0;

        jm[3][0] = -(k[3][0] * jac.q2[0][0] + k[3][1] * jac.q2[1][0]);
        jm[3][1] = -(k[3][0] * jac.q2[0][1] + k[3][1] * jac.q2[1][1]);
        jm[3][2] = -(k[3][2] * jac.q3[0][0] + k[3][3] * jac.q3[1][0]);
        jm[3][3] = 1.0 - (k[3][2] * jac.q3[0][1] + k[3][3] * jac.q3[1][1]);
        jm[3][4] = -(k[3][4] * jac.q1);
        jm[3][5] = -(k[3][5] * jac.d);

        jm[4][0] = -(k[4][1] * jac.q2[1][0]);
        jm[4][1] = -(k[4][1] * jac.q2[1][1]);
        jm[4][2] = -(k[4][3] * jac.q3[1][0]);
        jm[4][3] = -(k[4][3] * jac.q3[1][1]);
        jm[4][4] = 1.0 - k[4][4] * jac.q1;
        jm[4][5] = 0.0;

        jm[5][0] = -(k[5][0] * jac.q2[0][0] + k[5][1] * jac.q2[1][0]);
        jm[5][1] = -(k[5][0] * jac.q2[0][1] + k[5][1] * jac.q2[1][1]);
        jm[5][2] = -(k[5][2] * jac.q3[0][0] + k[5][3] * jac.q3[1][0]);
        jm[5][3] = -(k[5][2] * jac.q3[0][1] + k[5][3] * jac.q3[1][1]);
        jm[5][4] = 0.0;
        jm[5][5] = 1.0 - k[5][5] * jac.d;

        let mut w = [k[0][5], 0.0, 0.0, k[3][5], 0.0, k[5][5]];
        factor_solve_recip_two(jm, &mut self.piv_u8, r, &mut w);
        self.lu_w = w;
        self.lu_d = jac.d;
        self.p_lu = *p;
        self.have_lu = true;
    }

    /// Specialised step for the REV 1 high-pass Korg35 block exploiting its exact topological
    /// zeros in `ap`, `bp`, `k`, `phi`, `gam`, `psi`, `ao`, `bo`, `ko`.
    pub fn step_hp_korg35(
        &mut self,
        d: &mut Korg35Devices,
        u: &[f64; 4],
        n: &mut Counters,
    ) -> [f64; 2] {
        let u1 = u[1];
        let u2 = u[2];
        let u3 = u[3];
        let h0 = self.h;
        let mut p0 = [0.0; 6];
        for i in [0, 3, 5] {
            p0[i] = fma(self.bp[i][3], u3, fma(self.bp[i][1], u1, self.bp[i][0]))
                + dot8(&self.ap[i], &h0);
        }
        p0[1] = self.bp[1][0];
        p0[2] = self.bp[2][0]
            + self.bp[2][1] * u1
            + self.bp[2][3] * u3
            + self.ap[2][0] * h0[0]
            + self.ap[2][6] * h0[6]
            + self.ap[2][7] * h0[7];
        p0[4] = self.bp[4][0] + self.bp[4][2] * u2 + self.bp[4][3] * u3;

        let period = self.period_guess();
        let taken = match (self.guess, period) {
            (3, None) => 1,
            (g, _) => (g as usize) & 3,
        };
        n.guesses[taken] += 1;
        let mut p: [f64; 6] = match (self.guess, period) {
            (0, _) => self.p1,
            (1, _) => std::array::from_fn(|i| 2.0 * self.p1[i] - self.p2[i]),
            (3, Some(q)) => q,
            _ => std::array::from_fn(|i| 3.0 * (self.p1[i] - self.p2[i]) + self.p3[i]),
        };
        d.guess_into(&mut p);
        let mut y = [0.0; 6];
        let mut it = 0;
        let mut retried = false;
        let use_chord = self.chord > 0.0;
        let mut prev_reused = false;
        let mut prev_big = f64::INFINITY;
        loop {
            let jac = d.eval_compact(&p, &mut y);
            it += 1;
            let k = &self.k;
            let mut r = [
                p[0] - p0[0] - dot6(&k[0], &y),
                p[1] - p0[1]
                    - (fma(k[1][0], y[0], k[1][1] * y[1]) + fma(k[1][3], y[3], k[1][4] * y[4])),
                p[2] - p0[2]
                    - (fma(k[2][1], y[1], k[2][2] * y[2]) + fma(k[2][3], y[3], k[2][4] * y[4])),
                p[3] - p0[3] - dot6(&k[3], &y),
                p[4] - p0[4] - fma(k[4][1], y[1], fma(k[4][3], y[3], k[4][4] * y[4])),
                p[5] - p0[5] - (dot4(&k[5][0..4], &y[0..4]) + k[5][5] * y[5]),
            ];
            let mut reused_lu = false;
            let mut moved_lu = 0.0f64;
            if use_chord {
                self.chord_solve_6x6(&jac, &p, &mut r);
            } else {
                if self.have_lu {
                    let moved_04 = (p[0] - self.p_lu[0])
                        .abs()
                        .max((p[1] - self.p_lu[1]).abs())
                        .max((p[2] - self.p_lu[2]).abs())
                        .max((p[3] - self.p_lu[3]).abs())
                        .max((p[4] - self.p_lu[4]).abs());
                    if moved_04 <= 0.0005 && (!prev_reused || prev_big <= 1e-4) {
                        let delta = jac.d - self.lu_d;
                        let den = 1.0 - delta * self.lu_w[5];
                        if den.abs() >= 0.05 {
                            back_recip(&self.lu, &self.piv_u8, &mut r);
                            if delta != 0.0 {
                                let scale = (delta * r[5]) / den;
                                for i in 0..6 {
                                    r[i] += self.lu_w[i] * scale;
                                }
                            }
                            moved_lu = moved_04;
                            reused_lu = true;
                        }
                    }
                }
                if !reused_lu {
                    self.refactor_hp_and_solve(&jac, &p, &mut r);
                }
            }
            let big = r.iter().copied().fold(0.0, max_abs);
            if big > self.limit {
                let s = self.limit / big;
                r.iter_mut().for_each(|v| *v *= s);
            }
            let before = p;
            for i in 0..6 {
                p[i] -= r[i];
            }
            let limited = d.limit_into(&before, &mut p);
            prev_reused = reused_lu;
            prev_big = big;
            if limited && it < CAP {
                continue;
            }
            if it == RETRY && big > self.tol && !retried && self.guess != 0 {
                p = self.p1;
                retried = true;
                n.retries += 1;
                continue;
            }
            let converged = big <= self.tol && (!reused_lu || big * moved_lu <= 2e-9);
            if converged || it >= CAP || !big.is_finite() {
                if !converged || !big.is_finite() {
                    n.capped += 1;
                }
                y[0] -= jac.q2[0][0] * r[0] + jac.q2[0][1] * r[1];
                y[1] -= jac.q2[1][0] * r[0] + jac.q2[1][1] * r[1];
                y[2] -= jac.q3[0][0] * r[2] + jac.q3[0][1] * r[3];
                y[3] -= jac.q3[1][0] * r[2] + jac.q3[1][1] * r[3];
                y[4] -= jac.q1 * r[4];
                y[5] -= jac.d * r[5];
                d.commit_from(&r);
                break;
            }
        }
        n.steps += 1;
        n.iterations += it as u64;
        n.most = n.most.max(it);

        let o0 = fma(self.bo[0][3], u3, fma(self.bo[0][1], u1, self.bo[0][0]))
            + dot8(&self.ao[0], &h0)
            + (dot4(&self.ko[0][0..4], &y[0..4]) + self.ko[0][5] * y[5]);
        let o1 = fma(
            self.bo[1][3],
            u3,
            fma(self.bo[1][2], u2, fma(self.bo[1][1], u1, self.bo[1][0])),
        ) + fma(
            self.ao[1][0],
            h0[0],
            fma(self.ao[1][6], h0[6], self.ao[1][7] * h0[7]),
        ) + fma(
            self.ko[1][2],
            y[2],
            fma(self.ko[1][3], y[3], self.ko[1][4] * y[4]),
        );

        let mut h = [0.0; 8];
        for i in [0, 6, 7] {
            h[i] = fma(self.gam[i][3], u3, fma(self.gam[i][1], u1, self.gam[i][0]))
                + fma(
                    self.phi[i][0],
                    h0[0],
                    fma(self.phi[i][6], h0[6], self.phi[i][7] * h0[7]),
                )
                + fma(self.psi[i][2], y[2], self.psi[i][3] * y[3]);
        }
        for i in 1..6 {
            h[i] = fma(self.gam[i][3], u3, fma(self.gam[i][1], u1, self.gam[i][0]))
                + dot8(&self.phi[i], &h0)
                + (dot4(&self.psi[i][0..4], &y[0..4]) + self.psi[i][5] * y[5]);
        }
        self.h_prev = h0;
        self.h = h;
        if self.order >= 2 {
            self.select_guess_order2(&p, period);
        } else {
            let (mut e0, mut e1) = (0.0f64, 0.0f64);
            for i in 0..6 {
                e0 = max_abs(e0, p[i] - self.p1[i]);
                e1 = max_abs(e1, p[i] - 2.0 * self.p1[i] + self.p2[i]);
            }
            let mut best = if e1 < e0 { 1u8 } else { 0u8 };
            let best_e = if e1 < e0 { e1 } else { e0 };
            if let Some(q) = period {
                let e3 = (0..6).fold(0.0f64, |m, i| m.max((p[i] - q[i]).abs()));
                if e3 < best_e {
                    best = 3;
                }
            }
            self.guess = best;
        }
        self.track(&p);
        self.p2 = self.p1;
        self.p1 = p;
        self.y = y;
        [o0, o1]
    }

    /// Specialised step for a standalone Korg35 block (`HP` or early-VCA `LP`): compact device
    /// Jacobian + fused 6x6 reciprocal-pivot solver (`solve_6x6`) when chord reuse is off.
    #[inline]
    pub fn step_korg35(
        &mut self,
        d: &mut Korg35Devices,
        u: &[f64; 4],
        n: &mut Counters,
    ) -> [f64; 2] {
        let mut p0 = [0.0; 6];
        for i in 0..6 {
            let mut s = self.bp[i][0] * u[0]
                + self.bp[i][1] * u[1]
                + self.bp[i][2] * u[2]
                + self.bp[i][3] * u[3];
            for j in 0..8 {
                s += self.ap[i][j] * self.h[j];
            }
            p0[i] = s;
        }
        let period = self.period_guess();
        let taken = match (self.guess, period) {
            (3, None) => 1,
            (g, _) => g as usize,
        };
        n.guesses[taken] += 1;
        let mut p: [f64; 6] = match (self.guess, period) {
            (0, _) => self.p1,
            (1, _) => std::array::from_fn(|i| 2.0 * self.p1[i] - self.p2[i]),
            (3, Some(q)) => q,
            _ => std::array::from_fn(|i| 3.0 * (self.p1[i] - self.p2[i]) + self.p3[i]),
        };
        d.guess_into(&mut p);
        let mut y = [0.0; 6];
        let mut it = 0;
        let mut retried = false;
        let use_chord = self.chord > 0.0;
        loop {
            let jac = d.eval_compact(&p, &mut y);
            it += 1;
            let mut r = [0.0; 6];
            for i in 0..6 {
                let row = &self.k[i];
                r[i] = p[i]
                    - p0[i]
                    - (row[0] * y[0]
                        + row[1] * y[1]
                        + row[2] * y[2]
                        + row[3] * y[3]
                        + row[4] * y[4]
                        + row[5] * y[5]);
            }
            if use_chord {
                let moved = (0..6).fold(0.0f64, |m, i| m.max((p[i] - self.p_lu[i]).abs()));
                if !(self.have_lu && moved < self.chord) {
                    let mut jm = [[0.0; 6]; 6];
                    for i in 0..6 {
                        let row = &self.k[i];
                        jm[i][0] = -(row[0] * jac.q2[0][0] + row[1] * jac.q2[1][0]);
                        jm[i][1] = -(row[0] * jac.q2[0][1] + row[1] * jac.q2[1][1]);
                        jm[i][2] = -(row[2] * jac.q3[0][0] + row[3] * jac.q3[1][0]);
                        jm[i][3] = -(row[2] * jac.q3[0][1] + row[3] * jac.q3[1][1]);
                        jm[i][4] = -(row[4] * jac.q1);
                        jm[i][5] = -(row[5] * jac.d);
                        jm[i][i] += 1.0;
                    }
                    factor(&mut jm, &mut self.piv);
                    self.lu = jm;
                    self.p_lu = p;
                    self.have_lu = true;
                }
                back(&self.lu, &self.piv, &mut r);
            } else {
                let mut jm = [[0.0; 6]; 6];
                for i in 0..6 {
                    let row = &self.k[i];
                    jm[i][0] = -(row[0] * jac.q2[0][0] + row[1] * jac.q2[1][0]);
                    jm[i][1] = -(row[0] * jac.q2[0][1] + row[1] * jac.q2[1][1]);
                    jm[i][2] = -(row[2] * jac.q3[0][0] + row[3] * jac.q3[1][0]);
                    jm[i][3] = -(row[2] * jac.q3[0][1] + row[3] * jac.q3[1][1]);
                    jm[i][4] = -(row[4] * jac.q1);
                    jm[i][5] = -(row[5] * jac.d);
                    jm[i][i] += 1.0;
                }
                solve_6x6(&mut jm, &mut r);
            }
            let big = r.iter().fold(0.0f64, |m, v| m.max(v.abs()));
            if big > self.limit {
                let s = self.limit / big;
                r.iter_mut().for_each(|v| *v *= s);
            }
            let before = p;
            for i in 0..6 {
                p[i] -= r[i];
            }
            let limited = d.limit_into(&before, &mut p);
            if limited && it < CAP {
                continue;
            }
            if it == RETRY && big > self.tol && !retried && self.guess != 0 {
                p = self.p1;
                retried = true;
                n.retries += 1;
                continue;
            }
            if big <= self.tol || it >= CAP || !big.is_finite() {
                if big > self.tol || !big.is_finite() {
                    n.capped += 1;
                }
                y[0] -= jac.q2[0][0] * r[0] + jac.q2[0][1] * r[1];
                y[1] -= jac.q2[1][0] * r[0] + jac.q2[1][1] * r[1];
                y[2] -= jac.q3[0][0] * r[2] + jac.q3[0][1] * r[3];
                y[3] -= jac.q3[1][0] * r[2] + jac.q3[1][1] * r[3];
                y[4] -= jac.q1 * r[4];
                y[5] -= jac.d * r[5];
                d.commit_from(&r);
                break;
            }
        }
        n.steps += 1;
        n.iterations += it as u64;
        n.most = n.most.max(it);
        let mut o = [0.0; 2];
        for i in 0..2 {
            let mut s = self.bo[i][0] * u[0]
                + self.bo[i][1] * u[1]
                + self.bo[i][2] * u[2]
                + self.bo[i][3] * u[3];
            for j in 0..8 {
                s += self.ao[i][j] * self.h[j];
            }
            for j in 0..6 {
                s += self.ko[i][j] * y[j];
            }
            o[i] = s;
        }
        let mut h = [0.0; 8];
        for i in 0..8 {
            let mut s = self.gam[i][0] * u[0]
                + self.gam[i][1] * u[1]
                + self.gam[i][2] * u[2]
                + self.gam[i][3] * u[3];
            for j in 0..8 {
                s += self.phi[i][j] * self.h[j];
            }
            for j in 0..6 {
                s += self.psi[i][j] * y[j];
            }
            h[i] = s;
        }
        self.h_prev = self.h;
        self.h = h;
        if self.order >= 2 {
            self.select_guess_order2(&p, period);
        } else {
            let (mut e0, mut e1) = (0.0f64, 0.0f64);
            for i in 0..6 {
                e0 = e0.max((p[i] - self.p1[i]).abs());
                e1 = e1.max((p[i] - 2.0 * self.p1[i] + self.p2[i]).abs());
            }
            let mut best = if e1 < e0 { 1u8 } else { 0u8 };
            let best_e = if e1 < e0 { e1 } else { e0 };
            if let Some(q) = period {
                let e3 = (0..6).fold(0.0f64, |m, i| m.max((p[i] - q[i]).abs()));
                if e3 < best_e {
                    best = 3;
                }
            }
            self.guess = best;
        }
        self.track(&p);
        self.p2 = self.p1;
        self.p1 = p;
        self.y = y;
        o
    }
}

impl<const S: usize, const P: usize, const U: usize, const O: usize> Block<S, P, U, O> {
    /// The step's linearisation about its last solution, for input `input` and output `out`:
    /// `x' = A x + B u`, `o = C x + D u`, the state `x` the capacitors' and charges' histories,
    /// every charge at companion factor `c`.
    pub fn linearised<D: Devices<P>>(
        &self,
        d: &mut D,
        input: usize,
        out: usize,
        c: f64,
    ) -> (Mat, Vec<f64>, Vec<f64>, f64) {
        self.linearised_each(d, input, out, &[c; P])
    }

    /// As [`Block::linearised`], charge `i` (control `i`'s) at companion factor `cs[i]`.
    pub fn linearised_each<D: Devices<P>>(
        &self,
        d: &mut D,
        input: usize,
        out: usize,
        cs: &[f64; P],
    ) -> (Mat, Vec<f64>, Vec<f64>, f64) {
        let (f, dq, gh) = d.linear(&self.p1);
        let n = S + P;
        // M = (I - K F)^-1.
        let mut ikf = Mat::zeros(P, P);
        for i in 0..P {
            for j in 0..P {
                let mut v = if i == j { 1.0 } else { 0.0 };
                for l in 0..P {
                    v -= self.k[i][l] * f[l][j];
                }
                ikf[(i, j)] = v;
            }
        }
        let m = Lu::new(&ikf).inverse();
        // dp = M (Ap dh + Bp du + K Gh dhq); dy = F dp + Gh dhq.
        let mut dp_x = Mat::zeros(P, n);
        let mut dp_u = vec![0.0; P];
        for i in 0..P {
            for l in 0..P {
                for j in 0..S {
                    dp_x[(i, j)] += m[(i, l)] * self.ap[l][j];
                }
                let mut kg = [0.0; P];
                for (q, kg) in kg.iter_mut().enumerate() {
                    for r in 0..P {
                        *kg += self.k[l][r] * gh[r][q];
                    }
                }
                for q in 0..P {
                    dp_x[(i, S + q)] += m[(i, l)] * kg[q];
                }
                dp_u[i] += m[(i, l)] * self.bp[l][input];
            }
        }
        let mut dy_x = Mat::zeros(P, n);
        let mut dy_u = vec![0.0; P];
        for i in 0..P {
            for l in 0..P {
                for j in 0..n {
                    dy_x[(i, j)] += f[i][l] * dp_x[(l, j)];
                }
                dy_u[i] += f[i][l] * dp_u[l];
            }
            for q in 0..P {
                dy_x[(i, S + q)] += gh[i][q];
            }
        }
        let mut a = Mat::zeros(n, n);
        let mut b = vec![0.0; n];
        for i in 0..S {
            for j in 0..S {
                a[(i, j)] += self.phi[i][j];
            }
            for l in 0..P {
                for j in 0..n {
                    a[(i, j)] += self.psi[i][l] * dy_x[(l, j)];
                }
                b[i] += self.psi[i][l] * dy_u[l];
            }
            b[i] += self.gam[i][input];
        }
        for i in 0..P {
            let c = cs[i];
            for l in 0..P {
                for j in 0..n {
                    a[(S + i, j)] += 2.0 * c * dq[i][l] * dp_x[(l, j)];
                }
                b[S + i] += 2.0 * c * dq[i][l] * dp_u[l];
            }
            a[(S + i, S + i)] -= 1.0;
        }
        let mut cc = vec![0.0; n];
        let mut dd = self.bo[out][input];
        for j in 0..S {
            cc[j] += self.ao[out][j];
        }
        for l in 0..P {
            for j in 0..n {
                cc[j] += self.ko[out][l] * dy_x[(l, j)];
            }
            dd += self.ko[out][l] * dy_u[l];
        }
        (a, b, cc, dd)
    }
}

/// `C (z I - A)^-1 B + D` at `z = e^(j w)`, `w` radians a step.
pub fn response(sys: &(Mat, Vec<f64>, Vec<f64>, f64), w: f64) -> (f64, f64) {
    let (a, b, c, d) = sys;
    let n = b.len();
    // (z I - A) as a real 2n system: [Re -Im; Im Re].
    let (zr, zi) = (w.cos(), w.sin());
    let mut m = Mat::zeros(2 * n, 2 * n);
    for i in 0..n {
        for j in 0..n {
            let re = if i == j { zr } else { 0.0 } - a[(i, j)];
            let im = if i == j { zi } else { 0.0 };
            m[(i, j)] = re;
            m[(i, n + j)] = -im;
            m[(n + i, j)] = im;
            m[(n + i, n + j)] = re;
        }
    }
    let mut rhs = vec![0.0; 2 * n];
    rhs[..n].copy_from_slice(b);
    let x = Lu::new(&m).solve(&rhs);
    let (mut re, mut im) = (*d, 0.0);
    for i in 0..n {
        re += c[i] * x[i];
        im += c[i] * x[n + i];
    }
    (re, im)
}

/// Solves `a x = b` in place (`b` becomes `x`) by [`factor`] and [`back`].
#[inline]
pub(crate) fn solve_dense<const P: usize>(a: &mut [[f64; P]; P], b: &mut [f64; P]) {
    let mut piv = [0; P];
    factor(a, &mut piv);
    back(a, &piv, b);
}

/// Factorises `a` in place (LU, partial pivoting), its row order in `piv`.
#[inline]
fn factor<const P: usize>(a: &mut [[f64; P]; P], piv: &mut [usize; P]) {
    for (i, v) in piv.iter_mut().enumerate() {
        *v = i;
    }
    for k in 0..P {
        let mut p = k;
        let mut best = a[k][k].abs();
        for i in k + 1..P {
            if a[i][k].abs() > best {
                best = a[i][k].abs();
                p = i;
            }
        }
        if p != k {
            a.swap(k, p);
            piv.swap(k, p);
        }
        let inv = 1.0 / a[k][k];
        for i in k + 1..P {
            let m = a[i][k] * inv;
            a[i][k] = m;
            if m != 0.0 {
                for j in k + 1..P {
                    a[i][j] -= m * a[k][j];
                }
            }
        }
    }
}

/// Solves with [`factor`]'s result in place.
#[inline]
fn back<const P: usize>(lu: &[[f64; P]; P], piv: &[usize; P], b: &mut [f64; P]) {
    let x: [f64; P] = std::array::from_fn(|i| b[piv[i]]);
    *b = x;
    for i in 0..P {
        let mut s = b[i];
        for j in 0..i {
            s -= lu[i][j] * b[j];
        }
        b[i] = s;
    }
    for i in (0..P).rev() {
        let mut s = b[i];
        for j in i + 1..P {
            s -= lu[i][j] * b[j];
        }
        b[i] = s / lu[i][i];
    }
}

/// Fused partial-pivoting LU factorisation + two-RHS solve storing reciprocal diagonal pivots.
#[inline]
pub(crate) fn factor_solve_recip_two<const P: usize>(
    a: &mut [[f64; P]; P],
    piv: &mut [u8; P],
    b0: &mut [f64; P],
    b1: &mut [f64; P],
) {
    for (i, v) in piv.iter_mut().enumerate() {
        *v = i as u8;
    }
    for k in 0..P - 1 {
        let mut p = k;
        let mut best = a[k][k].abs();
        for i in k + 1..P {
            let v = a[i][k].abs();
            if v > best {
                best = v;
                p = i;
            }
        }
        if p != k {
            a.swap(k, p);
            piv.swap(k, p);
            b0.swap(k, p);
            b1.swap(k, p);
        }
        let inv = 1.0 / a[k][k];
        a[k][k] = inv;
        for i in k + 1..P {
            let m = a[i][k] * inv;
            a[i][k] = m;
            for j in k + 1..P {
                a[i][j] = fma(-m, a[k][j], a[i][j]);
            }
            b0[i] = fma(-m, b0[k], b0[i]);
            b1[i] = fma(-m, b1[k], b1[i]);
        }
    }
    a[P - 1][P - 1] = 1.0 / a[P - 1][P - 1];
    for i in (0..P).rev() {
        let mut s0 = b0[i];
        let mut s1 = b1[i];
        for j in i + 1..P {
            let aij = a[i][j];
            s0 = fma(-aij, b0[j], s0);
            s1 = fma(-aij, b1[j], s1);
        }
        let inv = a[i][i];
        b0[i] = s0 * inv;
        b1[i] = s1 * inv;
    }
}

/// Zero-division forward/back substitution using a reciprocal-pivot LU from [`factor_solve_recip`].
#[inline]
pub(crate) fn back_recip<const P: usize>(lu: &[[f64; P]; P], piv: &[u8; P], b: &mut [f64; P]) {
    let x: [f64; P] = std::array::from_fn(|i| b[(piv[i] as usize).min(P - 1)]);
    *b = x;
    for i in 1..P {
        let mut s = b[i];
        for j in 0..i {
            s = fma(-lu[i][j], b[j], s);
        }
        b[i] = s;
    }
    for i in (0..P).rev() {
        let mut s = b[i];
        for j in i + 1..P {
            s = fma(-lu[i][j], b[j], s);
        }
        b[i] = s * lu[i][i];
    }
}

/// Reusable rank-1 Schur factorisation for the joined LP + KLM-307 VCA block, with exact
/// Sherman-Morrison rank-1 update for the LP limiting diode column (port 5).
#[derive(Debug, Clone)]
struct Klm307SchurLu {
    jv: [[f64; 4]; 4],
    piv_v: [u8; 4],
    q_v: [f64; 4],
    v3_0: [f64; 2],
    alpha: f64,
    v: [f64; 6],
    s: [[f64; 6]; 6],
    piv_l: [u8; 6],
    w_l: [f64; 6],
    d_l: f64,
}

impl Klm307SchurLu {
    const fn zeroed() -> Self {
        Klm307SchurLu {
            jv: [[0.0; 4]; 4],
            piv_v: [0; 4],
            q_v: [0.0; 4],
            v3_0: [0.0; 2],
            alpha: 0.0,
            v: [0.0; 6],
            s: [[0.0; 6]; 6],
            piv_l: [0; 6],
            w_l: [0.0; 6],
            d_l: 0.0,
        }
    }

    #[inline(never)]
    fn solve_schur_lp(
        &mut self,
        k: &[[f64; 10]; 10],
        jac: &Klm307Jac,
        z_v: [f64; 4],
        beta: f64,
        r: &mut [f64; 10],
    ) {
        let alpha = self.alpha;
        let k7 = &k[7];
        let v = [
            -(k7[0] * jac.q2[0][0] + k7[1] * jac.q2[1][0]),
            -(k7[0] * jac.q2[0][1] + k7[1] * jac.q2[1][1]),
            -(k7[2] * jac.q3[0][0] + k7[3] * jac.q3[1][0]),
            -(k7[2] * jac.q3[0][1] + k7[3] * jac.q3[1][1]),
            -(k7[4] * jac.q1),
            -(k7[5] * jac.d),
        ];
        self.v = v;

        let mut rl = [0.0; 6];
        let mut w_l = [0.0; 6];
        let k75 = k7[5];
        for i in 0..6 {
            let row = &k[i];
            let k6 = row[6];
            let ak = alpha * k6;
            self.s[i][0] = -(row[0] * jac.q2[0][0] + row[1] * jac.q2[1][0]) + ak * v[0];
            self.s[i][1] = -(row[0] * jac.q2[0][1] + row[1] * jac.q2[1][1]) + ak * v[1];
            self.s[i][2] = -(row[2] * jac.q3[0][0] + row[3] * jac.q3[1][0]) + ak * v[2];
            self.s[i][3] = -(row[2] * jac.q3[0][1] + row[3] * jac.q3[1][1]) + ak * v[3];
            self.s[i][4] = -(row[4] * jac.q1) + ak * v[4];
            let u5 = row[5] + ak * k75;
            self.s[i][5] = -u5 * jac.d;
            self.s[i][i] += 1.0;
            rl[i] = r[i] + beta * k6;
            w_l[i] = u5;
        }
        factor_solve_recip_two(&mut self.s, &mut self.piv_l, &mut rl, &mut w_l);
        self.w_l = w_l;
        self.d_l = jac.d;

        let coupling =
            v[0] * rl[0] + v[1] * rl[1] + v[2] * rl[2] + v[3] * rl[3] + v[4] * rl[4] + v[5] * rl[5];
        r[0..6].copy_from_slice(&rl);
        r[6] = z_v[0] - coupling * self.q_v[0];
        r[7] = z_v[1] - coupling * self.q_v[1];
        r[8] = z_v[2] - coupling * self.q_v[2];
        r[9] = z_v[3] - coupling * self.q_v[3];
    }

    #[inline(never)]
    fn factor_and_solve_into(&mut self, k: &[[f64; 10]; 10], jac: &Klm307Jac, r: &mut [f64; 10]) {
        let v3 = jac.v3;
        let v4 = jac.v4;
        for i in 0..4 {
            let row = &k[6 + i];
            self.jv[i][0] = -(row[6] * v3[0][0] + row[7] * v3[1][0]);
            self.jv[i][1] = -(row[6] * v3[0][1] + row[7] * v3[1][1]);
            self.jv[i][2] = -(row[8] * v4[0][0] + row[9] * v4[1][0]);
            self.jv[i][3] = -(row[8] * v4[0][1] + row[9] * v4[1][1]);
            self.jv[i][i] += 1.0;
        }
        let mut z_v = [r[6], r[7], r[8], r[9]];
        self.q_v = [0.0, 1.0, 0.0, 0.0];
        factor_solve_recip_two(&mut self.jv, &mut self.piv_v, &mut z_v, &mut self.q_v);

        let alpha = v3[0][0] * self.q_v[0] + v3[0][1] * self.q_v[1];
        let beta = v3[0][0] * z_v[0] + v3[0][1] * z_v[1];
        self.v3_0 = v3[0];
        self.alpha = alpha;
        self.solve_schur_lp(k, jac, z_v, beta, r);
    }

    /// Reuses the cached 4x4 VCA factorisation while refactoring only the 6x6 LP Schur complement.
    #[inline(never)]
    fn refactor_lp_and_solve(&mut self, k: &[[f64; 10]; 10], jac: &Klm307Jac, r: &mut [f64; 10]) {
        let mut z_v = [r[6], r[7], r[8], r[9]];
        back_recip(&self.jv, &self.piv_v, &mut z_v);
        let beta = self.v3_0[0] * z_v[0] + self.v3_0[1] * z_v[1];
        self.solve_schur_lp(k, jac, z_v, beta, r);
    }

    #[inline]
    fn solve_with_d(
        &self,
        k: &[[f64; 10]; 10],
        jac_d: f64,
        delta: f64,
        den: f64,
        r: &mut [f64; 10],
    ) {
        let mut z_v = [r[6], r[7], r[8], r[9]];
        back_recip(&self.jv, &self.piv_v, &mut z_v);
        let beta = self.v3_0[0] * z_v[0] + self.v3_0[1] * z_v[1];
        let mut rl = [
            r[0] + beta * k[0][6],
            r[1] + beta * k[1][6],
            r[2] + beta * k[2][6],
            r[3] + beta * k[3][6],
            r[4] + beta * k[4][6],
            r[5] + beta * k[5][6],
        ];
        back_recip(&self.s, &self.piv_l, &mut rl);
        if delta != 0.0 {
            let scale = (delta * rl[5]) / den;
            for i in 0..6 {
                rl[i] += self.w_l[i] * scale;
            }
        }
        let v5 = -k[7][5] * jac_d;
        let coupling = self.v[0] * rl[0]
            + self.v[1] * rl[1]
            + self.v[2] * rl[2]
            + self.v[3] * rl[3]
            + self.v[4] * rl[4]
            + v5 * rl[5];
        r[0..6].copy_from_slice(&rl);
        r[6] = z_v[0] - coupling * self.q_v[0];
        r[7] = z_v[1] - coupling * self.q_v[1];
        r[8] = z_v[2] - coupling * self.q_v[2];
        r[9] = z_v[3] - coupling * self.q_v[3];
    }
}

/// Fused partial-pivoting Gaussian elimination for a 6x6 system with reciprocal pivots.
#[inline]
fn solve_6x6(a: &mut [[f64; 6]; 6], b: &mut [f64; 6]) {
    for k in 0..5 {
        let mut p = k;
        let mut best = a[k][k].abs();
        for i in k + 1..6 {
            let v = a[i][k].abs();
            if v > best {
                best = v;
                p = i;
            }
        }
        if p != k {
            a.swap(k, p);
            b.swap(k, p);
        }
        let inv = 1.0 / a[k][k];
        a[k][k] = inv;
        for i in k + 1..6 {
            let m = a[i][k] * inv;
            for j in k + 1..6 {
                a[i][j] -= m * a[k][j];
            }
            b[i] -= m * b[k];
        }
    }
    a[5][5] = 1.0 / a[5][5];
    for i in (0..6).rev() {
        let mut s = b[i];
        for j in i + 1..6 {
            s -= a[i][j] * b[j];
        }
        b[i] = s * a[i][i];
    }
}

// --- Building the blocks from the transcription --------------------------------------------

/// The parts of the three sections, each taken by its reference once per block.
struct Parts<'a> {
    all: &'a [Part],
    /// The build's VCA, whose input loads LP OUT ([`vca_input`]).
    vca: Vca,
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
    fn new(typed: &[Part], controls: Controls, input: f64) -> Result<Point, String> {
        let mut parts = adapt::parts(typed)?;
        let sources = ["mixed", "eg2_vcf", "to_vcf", "eg2_vca"];
        let inputs: Vec<String> = sources
            .iter()
            .map(|s| adapt::drive(&mut parts, s))
            .collect();
        let names: Vec<&str> = inputs.iter().map(String::as_str).collect();
        let net = Net::build(&parts, &adapt::opts(&names), &adapt::circuit());
        let u = vec![
            1.0,
            input,
            controls.eg2_vcf,
            controls.to_vcf,
            controls.eg2_vca,
        ];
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
    /// Whether the block's output carries the VCA's input as its load ([`vca_input`]: LP OUT).
    vca_load: bool,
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
    vca_load: false,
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
    borrowed: &[(Section::HighPass, "R108"), (Section::HighPass, "R109")],
    vca_load: true,
    inputs: ["hp_out", "lp_fc", "filter_negative"],
    out: "lp_out",
};

/// The VCA's input divider, which loads LP OUT, by the build's VCA: the early stage's R123 and R121
/// to Q19's collector, or the KLM-307's R38 and R39 to Q3's (3.52 kΩ, against 6.42 kΩ). The
/// low-pass block takes it as a linear load. With the early VCA the collector's current is left
/// out (the VCA block is solved after the low-pass; 0.009 dB at PEAK 10 on 2026-11-06); with the
/// KLM-307's, Q3 is solved with the low-pass ([`Klm307Stage`]), its current included.
pub fn vca_input(vca: Vca) -> [&'static str; 2] {
    match vca {
        Vca::Early => ["R123", "R121"],
        Vca::Klm307 => ["R38", "R39"],
    }
}

/// The parts each filter's control sum (IC12) is built from, and the shared rail's.
pub const HP_CONTROL: [&str; 13] = [
    "R93",
    "R96",
    "R98",
    "IC12.a",
    "VR20",
    "R91",
    "VR7",
    "R76",
    "VR17",
    "R78",
    "VR18",
    "R79",
    "J14.normal",
];
pub const LP_CONTROL: [&str; 13] = [
    "R94",
    "R95",
    "R97",
    "IC12.b",
    "VR21",
    "R129",
    "VR8",
    "R128",
    "VR24",
    "R130",
    "VR23",
    "R131",
    "J21.normal",
];
pub const RAIL: [&str; 2] = ["R110", "C25"];
pub const VCA_LINEAR: [&str; 15] = [
    "R123",
    "R121",
    "IC11.b",
    "R124",
    "R125",
    "R122",
    "R120",
    "C35",
    "R118",
    "C34",
    "C33",
    "R119",
    "VOLUME_UNNUMBERED",
    "R42",
    "R47",
];
/// The VCA's parts left out: D22, whose anode is J22's open tip (no current, no charge path).
pub const VCA_OPEN: [&str; 1] = ["D22"];
/// The KLM-307 VCA's linear parts beside its input divider ([`vca_input`], in the low-pass's
/// network): R40 and C8 at Q3's emitter, IC-5 with R41, C9 and R42 across it, C10 and R43 to
/// VOLUME, the bases' network from EG2 (R47, R44, R48), and SIGNAL OUT's KLM-128 load (R42, R47).
pub const KLM307_LINEAR: [&str; 14] = [
    "R40",
    "C8",
    "IC5.b",
    "R41",
    "C9",
    "R42.KLM307",
    "C10",
    "R43",
    "R44",
    "R47.KLM307",
    "R48",
    "VOLUME_UNNUMBERED",
    "R42",
    "R47",
];
/// The KLM-307 VCA's nonlinear devices, Newton's controls in the joined block.
pub const KLM307_DEVICES: [&str; 2] = ["Q3", "Q4"];
/// The KLM-307 VCA's parts left out: D15, whose anode is INITIAL GAIN's open jack tip (as the
/// early VCA's D22: no current, no charge path).
pub const KLM307_OPEN: [&str; 1] = ["D15"];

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
    let [c5, b5, _] = internal(l, q5, bjt_card(q5name)?);
    let pnp = point.linearise(l, q5, "")?;
    // Q5's collector junction charge at its operating point's capacitance (it moves HP 8
    // PEAK 7's resonance half a cent in ngspice); its emitter junction's, on a node held by
    // 3.3 kohm, moves nothing in the band (0.00 cent there) and is left out.
    l.c(
        &format!("{}.Q5.Cbc", k.ic),
        &b5,
        &c5,
        pnp.dcharge[pnp.nv + 1],
    );
    Ok(jfet)
}

/// A Korg35 block's network and its devices, with its reads: the output, and the current it
/// takes from the shared rail.
fn korg35_lin(
    parts: &Parts,
    k: &Korg35,
    point: &Point,
    c: f64,
    charges: Charges,
    current_guess: bool,
    current_limit: bool,
) -> Result<(Lin, Korg35Devices), String> {
    let mut l = Lin::new(&k.inputs);
    let d = korg35_into(
        &mut l,
        parts,
        k,
        point,
        c,
        charges,
        current_guess,
        current_limit,
    )?;
    Ok((l, d))
}

/// A Korg35's network and devices added to `l` (whose inputs after the constant begin with the
/// Korg35's own three), its controls and reads first.
#[allow(clippy::too_many_arguments)]
fn korg35_into(
    l: &mut Lin,
    parts: &Parts,
    k: &Korg35,
    point: &Point,
    c: f64,
    charges: Charges,
    current_guess: bool,
    current_limit: bool,
) -> Result<Korg35Devices, String> {
    korg35_into_ex(
        l,
        parts,
        k,
        point,
        c,
        charges,
        current_guess,
        current_limit,
        None,
    )
}

#[allow(clippy::too_many_arguments)]
fn korg35_into_ex(
    l: &mut Lin,
    parts: &Parts,
    k: &Korg35,
    point: &Point,
    c: f64,
    charges: Charges,
    current_guess: bool,
    current_limit: bool,
    skip_linear: Option<&str>,
) -> Result<Korg35Devices, String> {
    if l.inputs.len() < 4 || l.inputs[1..4] != k.inputs.map(str::to_string) {
        return Err("the block's inputs must begin with the Korg35's".into());
    }
    l.fixed("vp", 15.0);
    l.fixed("vn", -15.0);
    for name in k.linear {
        if skip_linear == Some(name) {
            continue;
        }
        linear(l, parts.get(k.section, name)?)?;
    }
    for &(section, name) in k.borrowed {
        linear(l, parts.get(section, name)?)?;
    }
    if k.vca_load {
        for name in vca_input(parts.vca) {
            linear(l, parts.get(Section::VcaOutput, name)?)?;
        }
    }
    linear(l, parts.get(k.section, k.amp)?)?;
    let ic = |r: &str| format!("{}.{r}", k.ic);
    for r in ["R1", "R2", "R3"] {
        linear(l, parts.get(k.section, &ic(r))?)?;
    }
    // Controls in order: Q2's, Q3's, Q1's, the diodes'.
    let q2 = bjt_port(l, parts.get(k.section, &ic("Q2"))?)?;
    let q3 = bjt_port(l, parts.get(k.section, &ic("Q3"))?)?;
    let q1p = parts.get(k.section, &ic("Q1"))?;
    let Kind::Q(q1name) = q1p.kind else {
        return Err("Q1 is not a transistor".into());
    };
    let q1m = bjt_card(q1name)?;
    let [c1, b1, _] = internal_of(l, q1p, q1m, false);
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
    let jfet = buffer(l, parts, k, point)?;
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
    // Q2 and Q3 share a card: their depletion charges as the options choose.
    let Kind::Q(qname) = parts.get(k.section, &ic("Q2"))?.kind else {
        return Err("Q2 is not a transistor".into());
    };
    let card = bjt_card(qname)?;
    let Kind::Q(q1name) = parts.get(k.section, &ic("Q1"))?.kind else {
        return Err("Q1 is not a transistor".into());
    };
    let q1_card = bjt_card(q1name)?;
    let q_fast_one = if charges == Charges::Full {
        FastBjt::new(card)
    } else {
        FastBjt::new(&md::Bjt {
            cje: 0.0,
            cjc: 0.0,
            ..*card
        })
    };
    let (q2, q3) = if charges == Charges::Full {
        (q2, q3)
    } else {
        let bare = md::Bjt {
            cje: 0.0,
            cjc: 0.0,
            ..*card
        };
        let b = BjtP::new(&adapt::bjt(&bare));
        (b, b)
    };
    let devices = Korg35Devices {
        q2,
        q3,
        q_fast: [q_fast_one, q_fast_one],
        q1_dep: [
            FastDepletion::new(q1_card.cje, q1_card.vje, q1_card.mje),
            FastDepletion::new(q1_card.cjc, q1_card.vjc, q1_card.mjc),
        ],
        charges,
        dep: (charges == Charges::Table).then(|| {
            Box::new([
                DepletionTable::new(card.cje, card.vje, card.mje),
                DepletionTable::new(card.cjc, card.vjc, card.mjc),
            ])
        }),
        laws: [
            Depletion::new(card.cje, card.vje, card.mje),
            Depletion::new(card.cjc, card.vjc, card.mjc),
        ],
        at_rest: [[(0.0, 0.0, 0.0); 2]; 2],
        id: [0.0; 2],
        id_now: 0.0,
        current_guess,
        current_limit,
        q1: OpenEmitter::new(q1m),
        d: DiodePair::new(dcard)?,
        c,
        hq: [0.0; 6],
        hq_prev: [0.0; 6],
        q: [0.0; 6],
        dq: [[0.0; 2]; 6],
    };
    Ok(devices)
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
            hq_prev: [0.0; 2],
            q: [0.0; 2],
            dq: [[0.0; 2]; 2],
        },
    ))
}

/// The low-pass joined to the KLM-307's VCA, one network ([`Klm307Stage`]): the low-pass's
/// Korg35 as its own block builds it (LP OUT carrying R38 and R39), then the VCA's parts, with
/// Q3's collector at the divider's node. Its inputs are the low-pass's and EG2's VCA control; its
/// reads LP OUT, the rail current and SIGNAL OUT. The low-pass's capacitors come first, at
/// companion factor `c_lp`, then the VCA's (the count returned) at `c_vca`.
fn klm307_lin(
    parts: &Parts,
    point: &Point,
    c_lp: f64,
    c_vca: f64,
    o: Options,
) -> Result<(Lin, Klm307Devices, usize), String> {
    if parts.vca != Vca::Klm307 {
        return Err("the joined block is the KLM-307 VCA's".into());
    }
    let mut l = Lin::new(&["hp_out", "lp_fc", "filter_negative", "eg2_vca"]);
    let lp = korg35_into(
        &mut l,
        parts,
        &LP,
        point,
        c_lp,
        o.charges,
        o.current_guess,
        o.current_limit,
    )?;
    let n_lp = l.caps.len();
    for name in KLM307_LINEAR {
        linear(&mut l, parts.get(Section::VcaOutput, name)?)?;
    }
    let q3_part = parts.get(Section::VcaOutput, KLM307_DEVICES[0])?;
    let q4_part = parts.get(Section::VcaOutput, KLM307_DEVICES[1])?;
    let q3 = bjt_port(&mut l, q3_part)?;
    let q4 = bjt_port(&mut l, q4_part)?;
    let card_of = |p: &Part| -> Result<&'static md::Bjt, String> {
        let Kind::Q(name) = p.kind else {
            return Err(format!("{} is not a transistor", p.refdes));
        };
        bjt_card(name)
    };
    let lp_q2_card = card_of(parts.get(Section::LowPass, "IC10.Q2")?)?;
    let lp_q3_card = card_of(parts.get(Section::LowPass, "IC10.Q3")?)?;
    let lp_q1_card = card_of(parts.get(Section::LowPass, "IC10.Q1")?)?;
    let vca_q3_card = card_of(q3_part)?;
    let vca_q4_card = card_of(q4_part)?;
    let lp_fast_of = |card: &md::Bjt| {
        if o.charges == Charges::Full {
            FastBjt::new(card)
        } else {
            FastBjt::new(&md::Bjt {
                cje: 0.0,
                cjc: 0.0,
                ..*card
            })
        }
    };
    l.read(&[("signal_output", 1.0)]);
    Ok((
        l,
        Klm307Devices {
            lp,
            q: [q3, q4],
            lp_q_fast: [lp_fast_of(lp_q2_card), lp_fast_of(lp_q3_card)],
            lp_q1_dep: [
                FastDepletion::new(lp_q1_card.cje, lp_q1_card.vje, lp_q1_card.mje),
                FastDepletion::new(lp_q1_card.cjc, lp_q1_card.vjc, lp_q1_card.mjc),
            ],
            vca_q_fast: [FastBjt::new(vca_q3_card), FastBjt::new(vca_q4_card)],
            c: c_vca,
            hq: [0.0; 4],
            hq_prev: [0.0; 4],
            qv: [0.0; 4],
            dq: [[0.0; 2]; 4],
        },
        n_lp,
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
    let r = l
        .reduce(0.0)
        .map_err(|e| format!("{} control: {e}", section.id()))?;
    Ok([r.bo[(0, 0)], r.bo[(0, 1)], r.bo[(0, 2)]])
}

// --- The path ------------------------------------------------------------------------------

/// A Korg35: 8 capacitors, 6 controls, 4 inputs (1, its input, its pin 1, the rail), 2 reads.
pub type Korg35Block = Block<8, 6, 4, 2>;
/// The VCA: 4 capacitors, 2 controls, 3 inputs (1, lp_out, eg2_vca), 1 read.
pub type VcaBlock = Block<4, 2, 3, 1>;
/// The low-pass joined to the KLM-307's VCA: the low-pass's 8 capacitors and the VCA's 4 (C8, C9,
/// C10 and IC-5's pole), the low-pass's 6 controls and Q3's and Q4's 4, 5 inputs (1, hp_out,
/// lp_fc, the rail, eg2_vca), 3 reads (LP OUT, the rail current, SIGNAL OUT).
pub type Klm307Block = Block<12, 10, 5, 3>;
/// The joined block's control the period start tracks: the low-pass's limiting diodes.
const KLM307_TRACK: usize = 5;

/// The REV 1 filters and the early VCA, stepped at one rate.
#[derive(Debug, Clone)]
pub struct Rev1 {
    /// The exponential blocks, when the options choose them (the trapezoidal blocks then only
    /// carry the starting point).
    pub exp: Option<Box<ExpSet>>,
    pub hp: Korg35Block,
    hpd: Korg35Devices,
    pub lp: Korg35Block,
    lpd: Korg35Devices,
    /// The early VCA's block (`Vca::Early`).
    pub vca: Option<VcaStage>,
    /// The low-pass joined to the KLM-307's VCA (`Vca::Klm307`): then it is stepped in place of
    /// [`Rev1::lp`] (built alone at the operating point, not prewarped and never stepped), and
    /// its solves are counted as the low-pass's.
    pub klm307: Option<Box<Klm307Stage>>,
    /// The circuit modelled.
    cal: Calibration,
    fc_hp: [f64; 3],
    fc_lp: [f64; 3],
    controls: Controls,
    fc: [f64; 2],
    /// The shared rail (C25's negative terminal): its voltage, the factor it keeps a step,
    /// and R110 with the rail it hangs from.
    pub fneg: f64,
    rest_fneg: f64,
    keep: f64,
    r110: f64,
    vn: f64,
    /// The solves' counts: high-pass, low-pass, VCA.
    pub counters: [Counters; 3],
    rate: f64,
    /// Each block's companion factor, and whether the filters are prewarped.
    c: [f64; 3],
    warp: bool,
    options: Options,
    /// The filters' networks (the VCA's is its stage's).
    lins: [Lin; 2],
    /// The last step's inputs to each block.
    pub inputs: ([f64; 4], [f64; 4], [f64; 3]),
    /// Each filter's reduced equations at the rate it runs at (the VCA's are its stage's), and
    /// the second rate it can change to ([`Rev1::switch_rate`]) with its own.
    reduced: [Reduced; 2],
    alt: Option<Box<RateSet>>,
    c25: f64,
    /// Each filter's least damped pair against its control voltage, where a second rate is
    /// built ([`Rev1::predicted_pairs`]).
    table: Option<Box<PairTable>>,
    /// Zero-allocation real-time pot update basis (populated by [`Rev1::enable_realtime_pots`]).
    rt: Option<Box<rt::RealtimePots>>,
}

/// The low-pass and the KLM-307's VCA solved together, because Q3 loads LP OUT's divider inside
/// the low-pass's PEAK loop: the block, its devices, reduced equations and network.
#[derive(Debug, Clone)]
pub struct Klm307Stage {
    pub block: Klm307Block,
    d: Klm307Devices,
    reduced: Reduced,
    lin: Lin,
    /// How many of the network's capacitors (the first) are the low-pass's.
    n_lp: usize,
    /// The last step's inputs.
    pub u: [f64; 5],
    /// Control-constant input sums `M[:,0]*1 + M[:,2]*fc_lp + M[:,4]*eg2_vca`, refreshed on
    /// control, panel and rate changes so the per-sample step multiplies only `hp_out` and `fneg`.
    bp_ctrl: [f64; 10],
    gam_ctrl: [f64; 12],
    bo_ctrl: [f64; 3],
    ctrl_fc: f64,
    ctrl_eg2: f64,
    /// Cross-step cached rank-1 Schur LU factorisation (valid while `block.have_lu` is true).
    schur_lu: Klm307SchurLu,
    have_schur_lu: bool,
}

impl Klm307Stage {
    /// Each capacitor's companion factor: the low-pass's prewarped, the VCA's `2 rate`.
    fn cap_companions(&self) -> Vec<f64> {
        (0..self.lin.caps.len())
            .map(|i| if i < self.n_lp { self.d.lp.c } else { self.d.c })
            .collect()
    }

    /// Verifies the topological zero blocks of the joined LP + KLM-307 VCA linear network
    /// (the three disconnected linear subgraphs once Q3 and Q4 are extracted as ports).
    fn check_sparsity(b: &Klm307Block) {
        for i in [0, 2, 3, 5, 7] {
            for j in 8..12 {
                assert!(b.ap[i][j] == 0.0, "ap[{i}][{j}] = {}", b.ap[i][j]);
            }
        }
        for i in [1, 4, 8] {
            for j in 0..12 {
                assert!(b.ap[i][j] == 0.0, "ap[{i}][{j}] = {}", b.ap[i][j]);
            }
        }
        for i in [6, 9] {
            for j in 0..8 {
                assert!(b.ap[i][j] == 0.0, "ap[{i}][{j}] = {}", b.ap[i][j]);
            }
        }
        for i in 0..10 {
            if i != 1 {
                assert!(b.bp[i][1] == 0.0, "bp[{i}][1] = {}", b.bp[i][1]);
            }
        }
        for i in [6, 8, 9] {
            assert!(b.bp[i][3] == 0.0, "bp[{i}][3] = {}", b.bp[i][3]);
        }
        for i in 0..6 {
            for j in 7..10 {
                assert!(b.k[i][j] == 0.0, "k[{i}][{j}] = {}", b.k[i][j]);
            }
        }
        for i in [6, 9] {
            for j in 0..6 {
                assert!(b.k[i][j] == 0.0, "k[{i}][{j}] = {}", b.k[i][j]);
            }
        }
        assert!(b.k[7][8] == 0.0, "k[7][8] = {}", b.k[7][8]);
        for j in 0..7 {
            assert!(b.k[8][j] == 0.0, "k[8][{j}] = {}", b.k[8][j]);
        }
        for i in 0..8 {
            for j in 8..12 {
                assert!(b.phi[i][j] == 0.0, "phi[{i}][{j}] = {}", b.phi[i][j]);
            }
            assert!(b.gam[i][1] == 0.0, "gam[{i}][1] = {}", b.gam[i][1]);
            for j in 7..10 {
                assert!(b.psi[i][j] == 0.0, "psi[{i}][{j}] = {}", b.psi[i][j]);
            }
        }
        for i in 8..12 {
            for j in 0..8 {
                assert!(b.phi[i][j] == 0.0, "phi[{i}][{j}] = {}", b.phi[i][j]);
            }
            assert!(b.gam[i][1] == 0.0, "gam[{i}][1] = {}", b.gam[i][1]);
            assert!(b.gam[i][3] == 0.0, "gam[{i}][3] = {}", b.gam[i][3]);
            for j in 0..6 {
                assert!(b.psi[i][j] == 0.0, "psi[{i}][{j}] = {}", b.psi[i][j]);
            }
            assert!(b.psi[i][9] == 0.0, "psi[{i}][9] = {}", b.psi[i][9]);
        }
        for i in 0..2 {
            for j in 8..12 {
                assert!(b.ao[i][j] == 0.0, "ao[{i}][{j}] = {}", b.ao[i][j]);
            }
            assert!(b.bo[i][1] == 0.0, "bo[{i}][1] = {}", b.bo[i][1]);
            for j in 7..10 {
                assert!(b.ko[i][j] == 0.0, "ko[{i}][{j}] = {}", b.ko[i][j]);
            }
        }
        for j in 0..8 {
            assert!(b.ao[2][j] == 0.0, "ao[2][{j}] = {}", b.ao[2][j]);
        }
        assert!(b.bo[2][1] == 0.0 && b.bo[2][3] == 0.0);
        for j in 0..6 {
            assert!(b.ko[2][j] == 0.0, "ko[2][{j}] = {}", b.ko[2][j]);
        }
        assert!(b.ko[2][9] == 0.0, "ko[2][9] = {}", b.ko[2][9]);
    }

    /// Recomputes the hoisted control-constant input sums for `(fc_lp, eg2_vca)`.
    fn set_ctrl(&mut self, fc_lp: f64, eg2_vca: f64) {
        self.ctrl_fc = fc_lp;
        self.ctrl_eg2 = eg2_vca;
        let b = &self.block;
        for i in 0..10 {
            self.bp_ctrl[i] = b.bp[i][0] + b.bp[i][2] * fc_lp + b.bp[i][4] * eg2_vca;
        }
        for i in 0..12 {
            self.gam_ctrl[i] = b.gam[i][0] + b.gam[i][2] * fc_lp + b.gam[i][4] * eg2_vca;
        }
        for i in 0..3 {
            self.bo_ctrl[i] = b.bo[i][0] + b.bo[i][2] * fc_lp + b.bo[i][4] * eg2_vca;
        }
    }

    #[cold]
    #[inline(never)]
    fn chord_solve_10x10(b: &mut Klm307Block, jac: &Klm307Jac, p: &[f64; 10], r: &mut [f64; 10]) {
        let moved = (0..10).fold(0.0f64, |m, i| m.max((p[i] - b.p_lu[i]).abs()));
        if !(b.have_lu && moved < b.chord) {
            let mut jm = [[0.0; 10]; 10];
            for i in 0..10 {
                let row = &b.k[i];
                jm[i][0] = -(row[0] * jac.q2[0][0] + row[1] * jac.q2[1][0]);
                jm[i][1] = -(row[0] * jac.q2[0][1] + row[1] * jac.q2[1][1]);
                jm[i][2] = -(row[2] * jac.q3[0][0] + row[3] * jac.q3[1][0]);
                jm[i][3] = -(row[2] * jac.q3[0][1] + row[3] * jac.q3[1][1]);
                jm[i][4] = -(row[4] * jac.q1);
                jm[i][5] = -(row[5] * jac.d);
                jm[i][6] = -(row[6] * jac.v3[0][0] + row[7] * jac.v3[1][0]);
                jm[i][7] = -(row[6] * jac.v3[0][1] + row[7] * jac.v3[1][1]);
                jm[i][8] = -(row[8] * jac.v4[0][0] + row[9] * jac.v4[1][0]);
                jm[i][9] = -(row[8] * jac.v4[0][1] + row[9] * jac.v4[1][1]);
                jm[i][i] += 1.0;
            }
            factor(&mut jm, &mut b.piv);
            b.lu = jm;
            b.p_lu = *p;
            b.have_lu = true;
        }
        back(&b.lu, &b.piv, r);
    }

    /// Specialised step for the joined LP + KLM-307 VCA block exploiting its exact linear
    /// block-sparsity and hoisted control-constant terms.
    fn step(&mut self, hp_out: f64, fneg: f64, n: &mut Counters) -> [f64; 3] {
        let b = &mut self.block;
        let d = &mut self.d;

        // 1. Block-sparse p0 = ap * h + bp * u (with u[0], u[2], u[4] hoisted into bp_ctrl).
        let mut p0 = self.bp_ctrl;
        p0[1] += b.bp[1][1] * hp_out;
        for i in [0, 2, 3, 5, 7] {
            p0[i] += fma(b.bp[i][3], fneg, dot8(&b.ap[i][0..8], &b.h[0..8]));
        }
        p0[1] += b.bp[1][3] * fneg;
        p0[4] += b.bp[4][3] * fneg;
        for i in [6, 9] {
            p0[i] += dot4(&b.ap[i][8..12], &b.h[8..12]);
        }

        // 2. First guess.
        let period = b.period_guess();
        let taken = match (b.guess, period) {
            (3, None) => 1,
            (g, _) => (g as usize) & 3,
        };
        n.guesses[taken] += 1;
        let mut p: [f64; 10] = match (b.guess, period) {
            (0, _) => b.p1,
            (1, _) => std::array::from_fn(|i| 2.0 * b.p1[i] - b.p2[i]),
            (3, Some(q)) => q,
            _ => std::array::from_fn(|i| 3.0 * (b.p1[i] - b.p2[i]) + b.p3[i]),
        };
        d.lp.guess_into(&mut p);

        // 3. Newton loop: compact device Jacobian + block-sparse residual + exact rank-1 Schur
        // solve (4x4 VCA + 6x6 LP with reciprocal-pivot LU, cached across steps within 0.5 mV).
        let mut y = [0.0; 10];
        let mut it = 0;
        let mut retried = false;
        let use_chord = b.chord > 0.0;
        if !b.have_lu {
            self.have_schur_lu = false;
        }
        let mut prev_reused = false;
        let mut prev_big = f64::INFINITY;
        loop {
            let jac = d.eval_compact(&p, &mut y);
            it += 1;
            let mut r = [0.0; 10];
            for i in 0..6 {
                r[i] = p[i] - p0[i] - dot7(&b.k[i][0..7], &y[0..7]);
            }
            r[6] = p[6] - p0[6] - dot4(&b.k[6][6..10], &y[6..10]);
            r[7] = p[7] - p0[7] - (dot8(&b.k[7][0..8], &y[0..8]) + b.k[7][9] * y[9]);
            r[8] = p[8] - p0[8] - fma(b.k[8][7], y[7], fma(b.k[8][8], y[8], b.k[8][9] * y[9]));
            r[9] = p[9] - p0[9] - dot4(&b.k[9][6..10], &y[6..10]);

            let mut reused_lu = false;
            let mut moved_lu = 0.0f64;
            if use_chord {
                Self::chord_solve_10x10(b, &jac, &p, &mut r);
            } else {
                let mut solved = false;
                if self.have_schur_lu {
                    let moved_vca = (p[6] - b.p_lu[6])
                        .abs()
                        .max((p[7] - b.p_lu[7]).abs())
                        .max((p[8] - b.p_lu[8]).abs())
                        .max((p[9] - b.p_lu[9]).abs());
                    if moved_vca <= 0.00005 && (!prev_reused || prev_big <= 1e-4) {
                        let moved_lp04 = (p[0] - b.p_lu[0])
                            .abs()
                            .max((p[1] - b.p_lu[1]).abs())
                            .max((p[2] - b.p_lu[2]).abs())
                            .max((p[3] - b.p_lu[3]).abs())
                            .max((p[4] - b.p_lu[4]).abs());
                        let mut reused_lp = false;
                        if moved_lp04 <= 0.0005 {
                            let delta = jac.d - self.schur_lu.d_l;
                            let den = 1.0 - delta * self.schur_lu.w_l[5];
                            if den.abs() >= 0.05 {
                                self.schur_lu.solve_with_d(&b.k, jac.d, delta, den, &mut r);
                                moved_lu = (4.0 * moved_vca).max(moved_lp04);
                                reused_lp = true;
                            }
                        }
                        if !reused_lp {
                            self.schur_lu.refactor_lp_and_solve(&b.k, &jac, &mut r);
                            b.p_lu[0..6].copy_from_slice(&p[0..6]);
                            moved_lu = 4.0 * moved_vca;
                        }
                        reused_lu = true;
                        solved = true;
                    }
                }
                if !solved {
                    self.schur_lu.factor_and_solve_into(&b.k, &jac, &mut r);
                    self.have_schur_lu = true;
                    b.p_lu = p;
                    b.have_lu = true;
                }
            }

            let big = r.iter().copied().fold(0.0, max_abs);
            if big > b.limit {
                let s = b.limit / big;
                r.iter_mut().for_each(|v| *v *= s);
            }
            let before = p;
            for i in 0..10 {
                p[i] -= r[i];
            }
            let limited = d.lp.limit_into(&before, &mut p);
            prev_reused = reused_lu;
            prev_big = big;
            if limited && it < CAP {
                continue;
            }
            if it == RETRY && big > b.tol && !retried && b.guess != 0 {
                p = b.p1;
                retried = true;
                n.retries += 1;
                continue;
            }
            let converged = big <= b.tol && (!reused_lu || big * moved_lu <= 2e-9);
            if converged || it >= CAP || !big.is_finite() {
                if !converged || !big.is_finite() {
                    n.capped += 1;
                }
                y[0] -= jac.q2[0][0] * r[0] + jac.q2[0][1] * r[1];
                y[1] -= jac.q2[1][0] * r[0] + jac.q2[1][1] * r[1];
                y[2] -= jac.q3[0][0] * r[2] + jac.q3[0][1] * r[3];
                y[3] -= jac.q3[1][0] * r[2] + jac.q3[1][1] * r[3];
                y[4] -= jac.q1 * r[4];
                y[5] -= jac.d * r[5];
                y[6] -= jac.v3[0][0] * r[6] + jac.v3[0][1] * r[7];
                y[7] -= jac.v3[1][0] * r[6] + jac.v3[1][1] * r[7];
                y[8] -= jac.v4[0][0] * r[8] + jac.v4[0][1] * r[9];
                y[9] -= jac.v4[1][0] * r[8] + jac.v4[1][1] * r[9];
                d.commit_compact(&r);
                break;
            }
        }
        n.steps += 1;
        n.iterations += it as u64;
        n.most = n.most.max(it);

        // 4. Block-sparse outputs o = ao * h + bo * u + ko * y.
        let mut o = self.bo_ctrl;
        for i in 0..2 {
            o[i] += fma(b.bo[i][3], fneg, dot8(&b.ao[i][0..8], &b.h[0..8]))
                + dot7(&b.ko[i][0..7], &y[0..7]);
        }
        o[2] += dot4(&b.ao[2][8..12], &b.h[8..12])
            + fma(b.ko[2][6], y[6], fma(b.ko[2][7], y[7], b.ko[2][8] * y[8]));

        // 5. Block-sparse state update h = phi * h + gam * u + psi * y.
        let mut h = self.gam_ctrl;
        for i in 0..8 {
            h[i] += fma(b.gam[i][3], fneg, dot8(&b.phi[i][0..8], &b.h[0..8]))
                + dot7(&b.psi[i][0..7], &y[0..7]);
        }
        for i in 8..12 {
            h[i] += dot4(&b.phi[i][8..12], &b.h[8..12])
                + fma(
                    b.psi[i][6],
                    y[6],
                    fma(b.psi[i][7], y[7], b.psi[i][8] * y[8]),
                );
        }
        b.h_prev = b.h;
        b.h = h;

        // 6. Next-step guess selection.
        if b.order >= 2 {
            b.select_guess_order2(&p, period);
        } else {
            let (mut e0, mut e1) = (0.0f64, 0.0f64);
            for i in 0..10 {
                e0 = max_abs(e0, p[i] - b.p1[i]);
                e1 = max_abs(e1, p[i] - 2.0 * b.p1[i] + b.p2[i]);
            }
            let mut best = if e1 < e0 { 1u8 } else { 0u8 };
            let best_e = if e1 < e0 { e1 } else { e0 };
            if let Some(q) = period {
                let e3 = (0..10).fold(0.0f64, |m, i| m.max((p[i] - q[i]).abs()));
                if e3 < best_e {
                    best = 3;
                }
            }
            b.guess = best;
        }
        b.track(&p);
        b.p2 = b.p1;
        b.p1 = p;
        b.y = y;
        o
    }
}

/// The VCA block (the early Q19 stage), with its devices, reduced equations and network.
#[derive(Debug, Clone)]
pub struct VcaStage {
    pub block: VcaBlock,
    d: VcaDevices,
    reduced: Reduced,
    lin: Lin,
}

/// What a rate holds beyond the blocks' states: each block's reduced equations, companion
/// factor and network, and the rail's factor a step.
#[derive(Debug, Clone)]
struct RateSet {
    rate: f64,
    reduced: [Reduced; 2],
    c: [f64; 3],
    lins: [Lin; 2],
    /// The early VCA's, or the low-pass joined to the KLM-307's, where the build has it.
    vca: Option<(Reduced, Lin)>,
    klm307: Option<(Reduced, Lin)>,
    keep: f64,
}

/// Each filter's least damped pair ([`pairs`]) tabulated against its control voltage `fc` over
/// the range EG2 (0 to 10 V) and the other modulation (-10 to 10 V) can move it at the panel:
/// rows of (fc, the pair's natural logarithm in Hz, or NaN where it has none).
#[derive(Debug, Clone)]
pub struct PairTable {
    pub rows: [Vec<(f64, f64)>; 2],
}

impl PairTable {
    /// The pair at control voltage `fc`, Hz, interpolated linearly in its logarithm (held at
    /// the table's ends), or `None` where the nearer row has none.
    pub fn at(&self, filter: usize, fc: f64) -> Option<f64> {
        let r = &self.rows[filter];
        let i = r
            .partition_point(|x| x.0 <= fc)
            .clamp(1, r.len().max(2) - 1);
        if r.len() == 1 {
            return r[0].1.is_finite().then(|| r[0].1.exp());
        }
        let ((x0, y0), (x1, y1)) = (r[i - 1], r[i]);
        let t = ((fc - x0) / (x1 - x0)).clamp(0.0, 1.0);
        match (y0.is_finite(), y1.is_finite()) {
            (true, true) => Some((y0 + (y1 - y0) * t).exp()),
            (true, false) if t < 0.5 => Some(y0.exp()),
            (false, true) if t >= 0.5 => Some(y1.exp()),
            _ => None,
        }
    }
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
    /// `panel` and `controls`, from the circuit's operating point, on [`calibration::DEFAULT`].
    pub fn new(rate: f64, panel: &Panel, controls: Controls) -> Result<Rev1, String> {
        Rev1::with(rate, panel, controls, true, 0.0)
    }

    /// As [`Rev1::with`] with the solve's and devices' `options`.
    pub fn with_options(
        rate: f64,
        panel: &Panel,
        controls: Controls,
        input: f64,
        options: Options,
    ) -> Result<Rev1, String> {
        Rev1::on(
            calibration::DEFAULT,
            rate,
            None,
            panel,
            controls,
            true,
            input,
            options,
        )
    }

    /// As [`Rev1::with_options`], with a second rate `alt` built beside `rate` for
    /// [`Rev1::switch_rate`], and each filter's pair tabulated against its control voltage.
    pub fn with_rates(
        rate: f64,
        alt: f64,
        panel: &Panel,
        controls: Controls,
        input: f64,
        options: Options,
    ) -> Result<Rev1, String> {
        Rev1::on(
            calibration::DEFAULT,
            rate,
            Some(alt),
            panel,
            controls,
            true,
            input,
            options,
        )
    }

    /// As [`Rev1::new`], each filter prewarped ([`prewarp`]) when `warp`, at rest with `input`
    /// held at the high-pass's input (as ngspice starts a transient at its sources' first
    /// values).
    pub fn with(
        rate: f64,
        panel: &Panel,
        controls: Controls,
        warp: bool,
        input: f64,
    ) -> Result<Rev1, String> {
        Rev1::on(
            calibration::DEFAULT,
            rate,
            None,
            panel,
            controls,
            warp,
            input,
            Options::DEFAULT,
        )
    }

    /// The model of the circuit `cal` (its build and trims) at `rate` Hz, with a second rate
    /// `alt` where one is asked for ([`Rev1::with_rates`]), each filter prewarped when `warp`,
    /// at rest with `input` held at the high-pass's input. Every other constructor is this one on
    /// [`calibration::DEFAULT`].
    #[allow(clippy::too_many_arguments)]
    pub fn on(
        cal: Calibration,
        rate: f64,
        alt: Option<f64>,
        panel: &Panel,
        controls: Controls,
        warp: bool,
        input: f64,
        options: Options,
    ) -> Result<Rev1, String> {
        if !(8_000.0..=super::MAX_SAMPLE_RATE).contains(&rate) {
            return Err(format!("unsupported filter solve rate {rate} Hz"));
        }
        check(&controls)?;
        check_calibration(&cal)?;
        let typed = cal.parts(&SECTIONS, panel)?;
        let parts = Parts {
            all: &typed,
            vca: cal.build.vca,
        };
        if !input.is_finite() {
            return Err("the filters' input must be finite".into());
        }
        if cal.build.vca != Vca::Early && options.disc == Disc::Exponential {
            return Err("the exponential blocks are built for the early VCA only".into());
        }
        let point = Point::new(&typed, controls, input)?;
        let b = Built::new(&parts, &point, rate, warp, options)?;
        b.hp.check_hp_sparsity();
        let r110 = value(&parts, Section::HighPass, "R110")?;
        let c25 = value(&parts, Section::HighPass, "C25")?;
        if alt.is_some() && options.disc == Disc::Exponential {
            return Err("the exponential blocks do not change rate".into());
        }
        let alt = match alt {
            Some(a) => {
                if !(8_000.0..=super::MAX_SAMPLE_RATE).contains(&a) || a == rate {
                    return Err(format!("invalid alternate filter solve rate {a} Hz"));
                }
                Some(Box::new(rate_set(
                    &parts,
                    &point,
                    a,
                    warp,
                    options,
                    r110 * c25,
                )?))
            }
            None => None,
        };
        let rest_fneg = point.v("filter_negative")?;
        let mut f = Rev1 {
            exp: b.exp,
            hp: b.hp,
            hpd: b.hpd,
            lp: b.lp,
            lpd: b.lpd,
            vca: b.vca,
            klm307: b.klm307,
            cal,
            fc_hp: fc(&parts, Section::HighPass, &HP_CONTROL)?,
            fc_lp: fc(&parts, Section::LowPass, &LP_CONTROL)?,
            controls,
            fc: [0.0; 2],
            fneg: rest_fneg,
            rest_fneg,
            keep: libm::exp(-1.0 / (rate * r110 * c25)),
            r110,
            vn: point.v("vn")?,
            counters: [Counters::default(); 3],
            rate,
            c: b.c,
            warp,
            options,
            lins: b.lins,
            inputs: ([0.0; 4], [0.0; 4], [0.0; 3]),
            reduced: b.reduced,
            table: None,
            rt: None,
            alt,
            c25,
        };
        if f.alt.is_some() {
            f.table = Some(Box::new(pair_table(
                &typed,
                cal.build.vca,
                &f.fc_hp,
                &f.fc_lp,
                controls,
            )?));
        }
        f.set_controls(controls)?;
        Ok(f)
    }

    /// The circuit modelled.
    pub fn calibration(&self) -> Calibration {
        self.cal
    }

    /// Resets filter and VCA circuit states back to their rest operating point (zero allocations).
    pub fn reset_to_rest(&mut self) {
        self.hp.reset_to_rest();
        self.hpd.rest(&self.hp.p1);
        self.lp.reset_to_rest();
        self.lpd.rest(&self.lp.p1);
        if let Some(v) = &mut self.vca {
            v.block.reset_to_rest();
            v.d.rest(&v.block.p1);
        }
        if let Some(k) = &mut self.klm307 {
            k.block.reset_to_rest();
            k.d.rest(&k.block.p1);
            k.have_schur_lu = false;
            k.u = [0.0; 5];
        }
        self.fneg = self.rest_fneg;
        self.inputs = ([0.0; 4], [0.0; 4], [0.0; 3]);
        let _ = self.set_controls(Controls::default());
    }

    /// A 4x high-pass oscillation at or above the host's Nyquist frequency has at most
    /// eight solver steps per cycle. Require a recent crossing and at least 0.5 V across
    /// the diode voltage's extrema to distinguish strong limiting from small-signal ringing.
    fn hp_is_limiting_above_host_nyquist(&self) -> bool {
        let hp = &self.hp;
        let period = hp.period_steps();
        let since_crossing = hp.count as f64 - hp.crossings[1];
        if !(2.0..=8.0).contains(&period) || since_crossing > period + 1.0 {
            return false;
        }
        let (min, max) = hp
            .hist
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(min, max), p| {
                (min.min(p[hp.track]), max.max(p[hp.track]))
            });
        max - min >= 0.5
    }

    /// Changes to the second rate built beside this one ([`Rev1::with_rates`]), carrying the
    /// state: each capacitor's voltage and current, and each junction charge's, mapped exactly to
    /// the new step's companions (as a new prewarping does); Newton's last solutions kept, its
    /// line through them rescaled to the new step, the period start's crossings forgotten.
    /// Allocates nothing.
    pub fn switch_rate(&mut self) -> Result<(), String> {
        let Some(mut alt) = self.alt.take() else {
            return Err("no second rate is built".into());
        };
        let ratio = self.rate / alt.rate;
        std::mem::swap(&mut self.rate, &mut alt.rate);
        std::mem::swap(&mut self.reduced, &mut alt.reduced);
        std::mem::swap(&mut self.c, &mut alt.c);
        std::mem::swap(&mut self.lins, &mut alt.lins);
        std::mem::swap(&mut self.keep, &mut alt.keep);
        self.hp.retarget(&self.reduced[0]);
        self.hp.rescale(ratio);
        self.hpd.recompanion(self.c[0]);
        if let (Some(k), Some((r, l))) = (&mut self.klm307, &mut alt.klm307) {
            std::mem::swap(&mut k.reduced, r);
            std::mem::swap(&mut k.lin, l);
            k.block.retarget(&k.reduced);
            k.block.rescale(ratio);
            k.d.recompanion_each(self.c[1], self.c[2]);
            Klm307Stage::check_sparsity(&k.block);
            k.set_ctrl(self.fc[1], self.controls.eg2_vca);
        } else {
            self.lp.retarget(&self.reduced[1]);
            self.lp.rescale(ratio);
            self.lpd.recompanion(self.c[1]);
        }
        if let (Some(v), Some((r, l))) = (&mut self.vca, &mut alt.vca) {
            std::mem::swap(&mut v.reduced, r);
            std::mem::swap(&mut v.lin, l);
            v.block.retarget(&v.reduced);
            v.block.rescale(ratio);
            v.d.recompanion(self.c[2]);
        }
        self.alt = Some(alt);
        if let Some(rt) = &mut self.rt {
            if let Some(alt_basis) = &mut rt.alt {
                std::mem::swap(&mut rt.active, alt_basis);
            }
            if rt.hp_dirty {
                rt::RealtimePots::apply_hp(
                    &rt.active,
                    rt.r_hp_peak,
                    rt.hp_peak,
                    &mut self.hp,
                    &mut self.hpd,
                    &mut self.c[0],
                )?;
            }
            if rt.lp_dirty {
                rt::RealtimePots::apply_lp_vca(
                    &rt.active,
                    rt.r_lp_peak,
                    rt.r_volume,
                    rt.lp_peak,
                    rt.volume,
                    self.fc[1],
                    self.controls.eg2_vca,
                    &mut self.lp,
                    &mut self.lpd,
                    &mut self.vca,
                    &mut self.klm307,
                    &mut self.c,
                )?;
            }
        }
        Ok(())
    }

    /// The second rate, Hz, where one is built.
    pub fn alt_rate(&self) -> Option<f64> {
        self.alt.as_ref().map(|a| a.rate)
    }

    /// High-pass least damped pair alone (avoids evaluating LP's pair when `Path::decide` only
    /// needs the high-pass's).
    #[inline]
    pub fn predicted_hp_pair(&self) -> Option<f64> {
        if let Some(rt) = &self.rt
            && rt.hp_dirty
        {
            return if rt.hp_peak > 0.02 {
                rt.hp_pair_full.as_ref().and_then(|t| t.at(0, self.fc[0]))
            } else {
                None
            };
        }
        self.table.as_ref().and_then(|t| t.at(0, self.fc[0]))
    }

    /// Each filter's least damped pair at its control voltage now, Hz (high-pass, low-pass),
    /// from the table built with a second rate; `None` without one or where a filter has none.
    pub fn predicted_pairs(&self) -> [Option<f64>; 2] {
        [
            self.predicted_hp_pair(),
            self.table.as_ref().and_then(|t| t.at(1, self.fc[1])),
        ]
    }

    /// New pots and switches (CUTOFF, PEAK, the depths, VOLUME): the blocks' equations rebuilt
    /// (and the filters prewarped again), their states kept. Not for the audio thread (it
    /// builds from the transcription and finds the new operating point).
    pub fn set_panel(&mut self, panel: &Panel) -> Result<(), String> {
        if self.exp.is_some() {
            return Err("the exponential blocks are not yet rebuilt in place".into());
        }
        let typed = self.cal.parts(&SECTIONS, panel)?;
        let parts = Parts {
            all: &typed,
            vca: self.cal.build.vca,
        };
        let point = Point::new(&typed, self.controls, 0.0)?;
        let b = Built::new(&parts, &point, self.rate, self.warp, self.options)?;
        self.hp.retarget(&b.reduced[0]);
        self.hp.check_hp_sparsity();
        self.hpd.recompanion(b.c[0]);
        if let (Some(k), Some(n)) = (&mut self.klm307, b.klm307) {
            k.block.retarget(&n.reduced);
            k.d.recompanion_each(b.c[1], b.c[2]);
            Klm307Stage::check_sparsity(&k.block);
            k.reduced = n.reduced;
            k.lin = n.lin;
        } else {
            self.lp.retarget(&b.reduced[1]);
            self.lpd.recompanion(b.c[1]);
        }
        if let (Some(v), Some(n)) = (&mut self.vca, b.vca) {
            v.block.retarget(&n.reduced);
            v.d.recompanion(b.c[2]);
            v.reduced = n.reduced;
            v.lin = n.lin;
        }
        self.c = b.c;
        self.fc_hp = fc(&parts, Section::HighPass, &HP_CONTROL)?;
        self.fc_lp = fc(&parts, Section::LowPass, &LP_CONTROL)?;
        self.lins = b.lins;
        self.reduced = b.reduced;
        if let Some(a) = &self.alt {
            let rc = self.r110 * self.c25;
            let set = rate_set(&parts, &point, a.rate, self.warp, self.options, rc)?;
            self.alt = Some(Box::new(set));
            self.table = Some(Box::new(pair_table(
                &typed,
                self.cal.build.vca,
                &self.fc_hp,
                &self.fc_lp,
                self.controls,
            )?));
        }
        if self.rt.is_some() {
            self.rt = Some(Box::new(rt::RealtimePots::build(self, panel)?));
        }
        self.set_controls(self.controls)
    }

    /// Prepares the pre-reduced Schur-complement pot basis off the audio thread so
    /// [`Rev1::set_panel_realtime`] can sweep HP/LP Cutoff, Peak, Mod Depth, and Volume with
    /// zero allocations and sub-microsecond latency. Does not alter current block matrices.
    pub fn enable_realtime_pots(&mut self, panel: &Panel) -> Result<(), String> {
        if self.exp.is_some() {
            return Err("realtime pots are not supported on exponential blocks".into());
        }
        self.rt = Some(Box::new(rt::RealtimePots::build(self, panel)?));
        Ok(())
    }

    /// Updates HP/LP Cutoff, Peak, Mod Depth, EG Depth, and Volume in place with zero
    /// allocations (exact closed-form `IC12` control summing + exact Schur-complement pot
    /// updates on `VR19`, `VR22`, and `VOLUME_UNNUMBERED`). Requires [`Rev1::enable_realtime_pots`].
    pub fn set_panel_realtime(&mut self, panel: &Panel) -> Result<(), String> {
        let Some(rt) = &mut self.rt else {
            return Err("enable_realtime_pots must be called before set_panel_realtime".into());
        };
        let fc_hp = rt.fc_hp.eval(
            panel.high_pass.cutoff,
            panel.high_pass.eg_depth,
            panel.high_pass.modulation_depth,
        )?;
        let fc_lp = rt.fc_lp.eval(
            panel.low_pass.cutoff,
            panel.low_pass.eg_depth,
            panel.low_pass.modulation_depth,
        )?;
        self.fc_hp = fc_hp;
        self.fc_lp = fc_lp;

        let at = |k: &[f64; 3], c: &Controls| k[0] + k[1] * c.eg2_vcf + k[2] * c.to_vcf;
        let new_fc_hp = at(&self.fc_hp, &self.controls);
        let new_fc_lp = at(&self.fc_lp, &self.controls);

        let hp_peak_changed = (panel.high_pass.peak - rt.hp_peak).abs() > 1e-12;
        let hp_cut_changed = (panel.high_pass.cutoff - rt.hp_cutoff).abs() > 1e-12;
        let hp_warped = ((self.c[0] / rt.active.c0) - 1.0).abs() >= 0.005;
        if hp_peak_changed || (hp_cut_changed && hp_warped) {
            rt.hp_peak = panel.high_pass.peak;
            rt.hp_cutoff = panel.high_pass.cutoff;
            rt.hp_dirty = true;
            rt::RealtimePots::apply_hp(
                &rt.active,
                rt.r_hp_peak,
                rt.hp_peak,
                &mut self.hp,
                &mut self.hpd,
                &mut self.c[0],
            )?;
        } else if hp_cut_changed {
            rt.hp_cutoff = panel.high_pass.cutoff;
            rt.hp_dirty = true;
        }

        let lp_peak_changed = (panel.low_pass.peak - rt.lp_peak).abs() > 1e-12;
        let vol_changed = (panel.volume - rt.volume).abs() > 1e-12;
        let lp_cut_changed = (panel.low_pass.cutoff - rt.lp_cutoff).abs() > 1e-12;
        let lp_warped = ((self.c[1] / rt.active.c0) - 1.0).abs() >= 0.005;
        if lp_peak_changed || vol_changed || (lp_cut_changed && lp_warped) {
            rt.lp_peak = panel.low_pass.peak;
            rt.volume = panel.volume;
            rt.lp_cutoff = panel.low_pass.cutoff;
            rt.lp_dirty = true;
            rt::RealtimePots::apply_lp_vca(
                &rt.active,
                rt.r_lp_peak,
                rt.r_volume,
                rt.lp_peak,
                rt.volume,
                new_fc_lp,
                self.controls.eg2_vca,
                &mut self.lp,
                &mut self.lpd,
                &mut self.vca,
                &mut self.klm307,
                &mut self.c,
            )?;
        } else if lp_cut_changed {
            rt.lp_cutoff = panel.low_pass.cutoff;
            rt.lp_dirty = true;
        }

        self.fc = [new_fc_hp, new_fc_lp];
        if let Some(k) = &mut self.klm307 {
            k.set_ctrl(new_fc_lp, self.controls.eg2_vca);
        }
        Ok(())
    }

    /// Each block's companion factor (`2 rate`, or a filter's prewarped one).
    pub fn companions(&self) -> [f64; 3] {
        self.c
    }

    pub fn set_controls(&mut self, controls: Controls) -> Result<(), String> {
        self.set_controls_split(
            controls.eg2_vcf,
            controls.eg2_vcf,
            controls.to_vcf,
            controls.eg2_vca,
        )
    }

    /// Like [`Rev1::set_controls`], with independent HP and LP EG/EXT CV inputs (for patchbay
    /// `HPF CUTOFF FREQ` / `LPF CUTOFF FREQ` break jacks).
    pub fn set_controls_split(
        &mut self,
        hp_eg2_vcf: f64,
        lp_eg2_vcf: f64,
        to_vcf: f64,
        eg2_vca: f64,
    ) -> Result<(), String> {
        let c_lp = Controls {
            eg2_vcf: lp_eg2_vcf,
            to_vcf,
            eg2_vca,
        };
        check(&c_lp)?;
        if !hp_eg2_vcf.is_finite() {
            return Err("non-finite hp_eg2_vcf".into());
        }
        self.controls = c_lp;
        let hp_fc = self.fc_hp[0] + self.fc_hp[1] * hp_eg2_vcf + self.fc_hp[2] * to_vcf;
        let lp_fc = self.fc_lp[0] + self.fc_lp[1] * lp_eg2_vcf + self.fc_lp[2] * to_vcf;
        self.fc = [hp_fc, lp_fc];
        if let Some(k) = &mut self.klm307
            && (self.fc[1] != k.ctrl_fc || eg2_vca != k.ctrl_eg2)
        {
            k.set_ctrl(self.fc[1], eg2_vca);
        }
        Ok(())
    }

    /// Diagnostics: the largest eigenvalue magnitude of each block's linearised step.
    pub fn spectral_radii(&mut self) -> [f64; 3] {
        let c = self.c;
        let rad = |m: &Mat| {
            let e = plugin_kit_circuit::la::eig(m);
            e.d.iter()
                .zip(&e.e)
                .map(|(a, b)| a.hypot(*b))
                .fold(0.0f64, f64::max)
        };
        if let (Some(e), Some(v)) = (&self.exp, &mut self.vca) {
            return [
                rad(&e.hp.linearised(&mut self.hpd, 0, c[0]).0),
                rad(&e.lp.linearised(&mut self.lpd, 0, c[1]).0),
                rad(&e.vca.linearised(&mut v.d, 0, c[2]).0),
            ];
        }
        if let Some(k) = &mut self.klm307 {
            let cs = k.d.companions();
            let joined = rad(&k.block.linearised_each(&mut k.d, 1, 0, &cs).0);
            return [
                rad(&self.hp.linearised(&mut self.hpd, 1, 0, c[0]).0),
                joined,
                joined,
            ];
        }
        [
            rad(&self.hp.linearised(&mut self.hpd, 1, 0, c[0]).0),
            rad(&self.lp.linearised(&mut self.lpd, 1, 0, c[1]).0),
            self.vca.as_mut().map_or(f64::NAN, |v| {
                rad(&v.block.linearised(&mut v.d, 1, 0, c[2]).0)
            }),
        ]
    }

    /// How many steps each output (`[hp_out, lp_out, signal_output]`) lags the input: the
    /// exponential blocks' look-ahead, one a block.
    pub fn delays(&self) -> [usize; 3] {
        if self.exp.is_some() {
            [1, 2, 3]
        } else {
            [0; 3]
        }
    }

    /// Newton's tolerance for every block (a study's; [`TOL`] otherwise).
    pub fn set_tolerance(&mut self, tol: f64) {
        if let Some(e) = &mut self.exp {
            e.hp.tol = tol;
            e.lp.tol = tol;
            e.vca.tol = tol;
        }
        self.hp.tol = tol;
        self.lp.tol = tol;
        if let Some(v) = &mut self.vca {
            v.block.tol = tol;
        }
        if let Some(k) = &mut self.klm307 {
            k.block.tol = tol;
        }
    }

    /// The small-signal response at `hz` from the high-pass's input to
    /// `[hp_out, lp_out, signal_output]`, as (re, im): the model's own discrete-time
    /// linearisation about its last step (the trapezoidal rule's warping included).
    pub fn small_signal(&mut self, hz: f64) -> [(f64, f64); 3] {
        let c = self.c;
        let w = std::f64::consts::TAU * hz / self.rate;
        if let (Some(e), Some(vs)) = (&self.exp, &mut self.vca) {
            let h = response(&e.hp.linearised(&mut self.hpd, 0, c[0]), w);
            let l = response(&e.lp.linearised(&mut self.lpd, 0, c[1]), w);
            let v = response(&e.vca.linearised(&mut vs.d, 0, c[2]), w);
            let mul = |a: (f64, f64), b: (f64, f64)| (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0);
            let hl = mul(h, l);
            return [h, hl, mul(hl, v)];
        }
        let h = response(&self.hp.linearised(&mut self.hpd, 1, 0, c[0]), w);
        let mul = |a: (f64, f64), b: (f64, f64)| (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0);
        if let Some(k) = &mut self.klm307 {
            // One block from HP OUT to both LP OUT and SIGNAL OUT.
            let cs = k.d.companions();
            let l = response(&k.block.linearised_each(&mut k.d, 1, 0, &cs), w);
            let v = response(&k.block.linearised_each(&mut k.d, 1, 2, &cs), w);
            return [h, mul(h, l), mul(h, v)];
        }
        let l = response(&self.lp.linearised(&mut self.lpd, 1, 0, c[1]), w);
        let hl = mul(h, l);
        let Some(vs) = &mut self.vca else {
            return [h, hl, (f64::NAN, f64::NAN)];
        };
        let v = response(&vs.block.linearised(&mut vs.d, 1, 0, c[2]), w);
        [h, hl, mul(hl, v)]
    }

    /// The filters' control voltages at pin 1 (IC12's outputs), V.
    pub fn fc(&self) -> [f64; 2] {
        self.fc
    }

    /// Each filter's control-voltage law at the present pots (high-pass, low-pass):
    /// `fc = k[0] + k[1] eg2_vcf + k[2] to_vcf`, V (read-only; for the LO path's cutoff law).
    pub fn fc_coefficients(&self) -> [[f64; 3]; 2] {
        [self.fc_hp, self.fc_lp]
    }

    pub fn rate(&self) -> f64 {
        self.rate
    }

    #[cold]
    #[inline(never)]
    fn step_exp(&mut self, mixed: f64) -> [f64; 3] {
        let (Some(e), Some(vs)) = (&mut self.exp, &mut self.vca) else {
            return [0.0; 3];
        };
        let uh = [1.0, mixed, self.fc[0], self.fneg];
        let h = e.hp.step(&mut self.hpd, &uh, &mut self.counters[0]);
        let ul = [1.0, h[0], self.fc[1], self.fneg];
        let l = e.lp.step(&mut self.lpd, &ul, &mut self.counters[1]);
        let uv = [1.0, l[0], self.controls.eg2_vca];
        let v = e.vca.step(&mut vs.d, &uv, &mut self.counters[2]);
        let target = self.vn + self.r110 * (h[1] + l[1]);
        self.fneg = target + (self.fneg - target) * self.keep;
        [h[0], l[0], v[0]]
    }

    #[cold]
    #[inline(never)]
    fn step_early(&mut self, uh: [f64; 4], h: [f64; 2]) -> [f64; 3] {
        let ul = [1.0, h[0], self.fc[1], self.fneg];
        let l = self
            .lp
            .step_korg35(&mut self.lpd, &ul, &mut self.counters[1]);
        let uv = [1.0, l[0], self.controls.eg2_vca];
        let v = match &mut self.vca {
            Some(vs) => vs.block.step(&mut vs.d, &uv, &mut self.counters[2])[0],
            None => f64::NAN,
        };
        // C25 from ground to the rail, R110 from vn: the rail a step behind the filters' pull.
        let target = self.vn + self.r110 * (h[1] + l[1]);
        self.fneg = target + (self.fneg - target) * self.keep;
        self.inputs = (uh, ul, uv);
        [h[0], l[0], v]
    }

    /// One step with `mixed` at the high-pass's input: `[hp_out, lp_out, signal_output]`.
    #[inline]
    pub fn step(&mut self, mixed: f64) -> [f64; 3] {
        if self.exp.is_some() && self.vca.is_some() {
            return self.step_exp(mixed);
        }
        let uh = [1.0, mixed, self.fc[0], self.fneg];
        let h = self
            .hp
            .step_hp_korg35(&mut self.hpd, &uh, &mut self.counters[0]);
        if let Some(k) = &mut self.klm307 {
            let uj = [1.0, h[0], self.fc[1], self.fneg, self.controls.eg2_vca];
            let j = k.step(h[0], self.fneg, &mut self.counters[1]);
            let target = self.vn + self.r110 * (h[1] + j[1]);
            self.fneg = target + (self.fneg - target) * self.keep;
            self.inputs.0 = uh;
            k.u = uj;
            return [h[0], j[0], j[2]];
        }
        self.step_early(uh, h)
    }

    /// Every node of a block (0 high-pass, 1 low-pass, 2 VCA) at the last step, by name.
    pub fn nodes(&self, block: usize) -> Result<Vec<(String, f64)>, String> {
        let c = *self.c.get(block).ok_or("blocks are 0, 1 and 2")?;
        // The low-pass and the KLM-307's VCA are one block: both read its network.
        if let (1 | 2, Some(k)) = (block, &self.klm307) {
            let v =
                k.lin
                    .solve_nodes_each(&k.cap_companions(), &k.block.h_prev, &k.u, &k.block.y)?;
            return Ok(k.lin.names.iter().cloned().zip(v).collect());
        }
        let vca = self.vca.as_ref();
        let l = match block {
            0 | 1 => &self.lins[block],
            _ => &vca.ok_or("no VCA block")?.lin,
        };
        if let Some(e) = &self.exp {
            let v = match block {
                0 => e.hp.nodes(),
                1 => e.lp.nodes(),
                _ => e.vca.nodes(),
            };
            return Ok(l.names.iter().cloned().zip(v).collect());
        }
        let v = match (block, vca) {
            (0, _) => l.solve_nodes(c, &self.hp.h_prev, &self.inputs.0, &self.hp.y)?,
            (1, _) => l.solve_nodes(c, &self.lp.h_prev, &self.inputs.1, &self.lp.y)?,
            (_, Some(v)) => l.solve_nodes(c, &v.block.h_prev, &self.inputs.2, &v.block.y)?,
            (_, None) => return Err("no VCA block".into()),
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
            t.retries += c.retries;
            for k in 0..4 {
                t.guesses[k] += c.guesses[k];
            }
            t.most = t.most.max(c.most);
        }
        t
    }
}

/// The three blocks built at an operating point and started there, each filter prewarped.
/// The exponential blocks ([`Disc::Exponential`]).
#[derive(Debug, Clone)]
pub struct ExpSet {
    /// (The capacitors and each device charge's operating-point capacitance; in the low-pass
    /// C28 and the JFET's gate capacitance in parallel are one state.)
    pub hp: super::exp::ExpBlock<14, 6, 4, 2>,
    pub lp: super::exp::ExpBlock<13, 6, 4, 2>,
    pub vca: super::exp::ExpBlock<6, 2, 3, 1>,
}

struct Built {
    exp: Option<Box<ExpSet>>,
    hp: Korg35Block,
    hpd: Korg35Devices,
    lp: Korg35Block,
    lpd: Korg35Devices,
    vca: Option<VcaStage>,
    klm307: Option<Box<Klm307Stage>>,
    reduced: [Reduced; 2],
    c: [f64; 3],
    lins: [Lin; 2],
}

/// The low-pass joined to the KLM-307's VCA at `rate`, started at the operating point and, when
/// `warp`, prewarped as the low-pass alone is ([`prewarp`], on the joined network's own
/// linearisation from HP OUT to LP OUT, so Q3's load counts): the low-pass's capacitors and charges
/// at the prewarped factor, the VCA's at `2 rate`.
fn klm307_stage(
    parts: &Parts,
    point: &Point,
    rate: f64,
    warp: bool,
    o: Options,
) -> Result<Klm307Stage, String> {
    let c0 = 2.0 * rate;
    let (lin, mut d, n_lp) = klm307_lin(parts, point, c0, c0, o)?;
    let mut reduced = lin
        .reduce(c0)
        .map_err(|e| format!("low-pass and VCA: {e}"))?;
    let mut block = Klm307Block::new(&reduced).with(o).tracking(KLM307_TRACK);
    start(&mut block, &mut d, &lin, &reduced, point)?;
    if warp {
        let ck = prewarp(&block, &mut d, rate, c0, true);
        if ck != c0 {
            let cs: Vec<f64> = (0..lin.caps.len())
                .map(|i| if i < n_lp { ck } else { c0 })
                .collect();
            reduced = lin
                .reduce_each(&cs)
                .map_err(|e| format!("low-pass and VCA: {e}"))?;
            block = Klm307Block::new(&reduced).with(o).tracking(KLM307_TRACK);
            d.lp.c = ck;
            start(&mut block, &mut d, &lin, &reduced, point)?;
        }
    }
    Klm307Stage::check_sparsity(&block);
    Ok(Klm307Stage {
        block,
        d,
        reduced,
        lin,
        n_lp,
        u: [0.0; 5],
        bp_ctrl: [0.0; 10],
        gam_ctrl: [0.0; 12],
        bo_ctrl: [0.0; 3],
        ctrl_fc: 0.0,
        ctrl_eg2: 0.0,
        schur_lu: Klm307SchurLu::zeroed(),
        have_schur_lu: false,
    })
}

impl Built {
    fn new(
        parts: &Parts,
        point: &Point,
        rate: f64,
        warp: bool,
        o: Options,
    ) -> Result<Built, String> {
        let c0 = 2.0 * rate;
        let (hl, mut hpd) = korg35_lin(
            parts,
            &HP,
            point,
            c0,
            o.charges,
            o.current_guess,
            o.current_limit,
        )?;
        let (ll, mut lpd) = korg35_lin(
            parts,
            &LP,
            point,
            c0,
            o.charges,
            o.current_guess,
            o.current_limit,
        )?;
        let mut hr = hl.reduce(c0).map_err(|e| format!("high-pass: {e}"))?;
        let mut lr = ll.reduce(c0).map_err(|e| format!("low-pass: {e}"))?;
        let mut hp = Korg35Block::new(&hr).with(o);
        let mut lp = Korg35Block::new(&lr).with(o);
        start(&mut hp, &mut hpd, &hl, &hr, point)?;
        start(&mut lp, &mut lpd, &ll, &lr, point)?;
        // The VCA block only where the build's VCA is the early stage, which it models.
        let mut vca = if parts.vca == Vca::Early {
            let (vl, mut vcad) = vca_lin(parts, c0)?;
            let vr = vl.reduce(c0).map_err(|e| format!("VCA: {e}"))?;
            let mut vb = VcaBlock::new(&vr).with(o);
            start(&mut vb, &mut vcad, &vl, &vr, point)?;
            Some(VcaStage {
                block: vb,
                d: vcad,
                reduced: vr,
                lin: vl,
            })
        } else {
            None
        };
        // The KLM-307's VCA solved with the low-pass, which it loads.
        let klm307 = if parts.vca == Vca::Klm307 {
            Some(Box::new(klm307_stage(parts, point, rate, warp, o)?))
        } else {
            None
        };
        let mut c = [c0; 3];
        let exp = if o.disc == Disc::Exponential {
            let Some(VcaStage {
                block: vca,
                d: vcad,
                lin: vl,
                ..
            }) = vca.as_mut()
            else {
                return Err("the exponential blocks are built for the early VCA only".into());
            };
            let h = 1.0 / rate;
            fn at_rest<const P: usize, D: Devices<P>>(d: &mut D, p: &[f64; P]) -> [f64; P] {
                let (mut y, mut f) = ([0.0; P], [[0.0; P]; P]);
                d.eval(p, &mut y, &mut f);
                y
            }
            fn caps<const M: usize, const P: usize, const U: usize, const O: usize>(
                b: &super::exp::ExpBlock<M, P, U, O>,
                point: &Point,
            ) -> Result<[f64; M], String> {
                let mut x = [0.0; M];
                for (i, (a, k)) in b.states.iter().enumerate() {
                    x[i] = point.v(a)? - point.v(k)?;
                }
                Ok(x)
            }
            let mut e = Box::new(ExpSet {
                hp: super::exp::ExpBlock::new(
                    &hl,
                    &hpd.linear(&hp.p1),
                    c0,
                    at_rest(&mut hpd, &hp.p1),
                    hp.p1,
                    h,
                    o,
                )
                .map_err(|e| format!("high-pass: {e}"))?,
                lp: super::exp::ExpBlock::new(
                    &ll,
                    &lpd.linear(&lp.p1),
                    c0,
                    at_rest(&mut lpd, &lp.p1),
                    lp.p1,
                    h,
                    o,
                )
                .map_err(|e| format!("low-pass: {e}"))?,
                vca: super::exp::ExpBlock::new(
                    vl,
                    &vcad.linear(&vca.p1),
                    c0,
                    at_rest(vcad, &vca.p1),
                    vca.p1,
                    h,
                    o,
                )
                .map_err(|e| format!("VCA: {e}"))?,
            });
            let (xh, xl, xv) = (
                caps(&e.hp, point)?,
                caps(&e.lp, point)?,
                caps(&e.vca, point)?,
            );
            e.hp.rest(xh, point.v("mixed").unwrap_or(0.0));
            e.lp.rest(xl, point.v("hp_out")?);
            e.vca.rest(xv, point.v("lp_out")?);
            hpd.rest(&hp.p1);
            lpd.rest(&lp.p1);
            vcad.rest(&vca.p1);
            Some(e)
        } else {
            None
        };
        if warp && exp.is_none() {
            // The low-pass alone is not prewarped where the joined block steps in its place.
            for k in 0..if klm307.is_some() { 1 } else { 2 } {
                let (b, d, l, r) = if k == 0 {
                    (&mut hp, &mut hpd, &hl, &mut hr)
                } else {
                    (&mut lp, &mut lpd, &ll, &mut lr)
                };
                let ck = prewarp(b, d, rate, c0, k == 1);
                if ck != c0 {
                    *r = l.reduce(ck)?;
                    *b = Korg35Block::new(r).with(o);
                    d.c = ck;
                    start(b, d, l, r, point)?;
                    c[k] = ck;
                }
            }
        }
        if let Some(k) = &klm307 {
            c[1] = k.d.lp.c;
            c[2] = k.d.c;
        }
        Ok(Built {
            exp,
            hp,
            hpd,
            lp,
            lpd,
            vca,
            klm307,
            reduced: [hr, lr],
            c,
            lins: [hl, ll],
        })
    }
}

fn rate_set(
    parts: &Parts,
    point: &Point,
    rate: f64,
    warp: bool,
    options: Options,
    rc: f64,
) -> Result<RateSet, String> {
    let b = Built::new(parts, point, rate, warp, options)?;
    Ok(RateSet {
        rate,
        reduced: b.reduced,
        c: b.c,
        lins: b.lins,
        vca: b.vca.map(|v| (v.reduced, v.lin)),
        klm307: b.klm307.map(|k| (k.reduced, k.lin)),
        keep: libm::exp(-1.0 / (rate * rc)),
    })
}

/// The rows a [`PairTable`] holds a filter at.
const PAIR_ROWS: usize = 25;

fn pair_table(
    typed: &[Part],
    vca: Vca,
    fc_hp: &[f64; 3],
    fc_lp: &[f64; 3],
    controls: Controls,
) -> Result<PairTable, String> {
    let parts = Parts { all: typed, vca };
    let mut rows: [Vec<(f64, f64)>; 2] = [Vec::new(), Vec::new()];
    for (k, f) in [fc_hp, fc_lp].into_iter().enumerate() {
        // The control voltage's range: EG2 0 to 10 V, the other modulation -10 to 10 V.
        let lo = f[0] + (10.0 * f[1]).min(0.0) - 10.0 * f[2].abs();
        let hi = f[0] + (10.0 * f[1]).max(0.0) + 10.0 * f[2].abs();
        let n = if hi - lo > 1e-9 { PAIR_ROWS } else { 1 };
        for j in 0..n {
            let fc = if n == 1 {
                f[0]
            } else {
                lo + (hi - lo) * j as f64 / (n - 1) as f64
            };
            // Reached by whichever control moves it more.
            let mut c = Controls {
                eg2_vcf: 0.0,
                to_vcf: 0.0,
                ..controls
            };
            if n > 1 {
                if f[1].abs() >= f[2].abs() {
                    c.eg2_vcf = (fc - f[0]) / f[1];
                } else {
                    c.to_vcf = (fc - f[0]) / f[2];
                }
            }
            let point = Point::new(typed, c, 0.0)?;
            let p = pairs_at(&parts, &point)?[k];
            rows[k].push((fc, p.map_or(f64::NAN, f64::ln)));
        }
    }
    Ok(PairTable { rows })
}

/// Each filter's least damped pole pair (the pair with the largest real part), Hz, high-pass
/// then low-pass: the circuit linearised at its operating point at `controls`, its poles read
/// from the trapezoidal step's and mapped back (exact for the linearisation, whatever the step).
/// It is the resonance below PEAK's oscillation and the oscillation's pair above it. `None`
/// where a filter has no complex pair. Not for the audio thread.
pub fn pairs(panel: &Panel, controls: Controls) -> Result<[Option<f64>; 2], String> {
    pairs_on(calibration::DEFAULT, panel, controls)
}

/// As [`pairs`], on the circuit `cal`.
pub fn pairs_on(
    cal: Calibration,
    panel: &Panel,
    controls: Controls,
) -> Result<[Option<f64>; 2], String> {
    check(&controls)?;
    check_calibration(&cal)?;
    let typed = cal.parts(&SECTIONS, panel)?;
    let parts = Parts {
        all: &typed,
        vca: cal.build.vca,
    };
    let point = Point::new(&typed, controls, 0.0)?;
    pairs_at(&parts, &point)
}

fn least_damped_pair(
    a: &Mat,
    c0: f64,
    keep: impl Fn(&plugin_kit_circuit::la::Eig, usize) -> bool,
) -> Option<f64> {
    use plugin_kit_circuit::la::C64;
    let e = plugin_kit_circuit::la::eig(a);
    let mut best: Option<C64> = None;
    let mut j = 0;
    while j < e.d.len() {
        let im = e.e[j];
        if im > 0.0 {
            let z = C64::new(e.d[j], im);
            let den = z + C64::ONE;
            if den.abs() >= 1e-12 && keep(&e, j) {
                let s = ((z - C64::ONE) / den).scale(c0);
                if best.is_none_or(|b| s.re > b.re) {
                    best = Some(s);
                }
            }
            j += 2;
        } else {
            j += 1;
        }
    }
    best.map(|s| s.abs() / std::f64::consts::TAU)
}

fn pairs_at(parts: &Parts, point: &Point) -> Result<[Option<f64>; 2], String> {
    let c0 = 2.0 * 192_000.0;
    let mut out = [None; 2];
    for (k, filter) in [&HP, &LP].into_iter().enumerate() {
        if k == 1 && parts.vca == Vca::Klm307 {
            // Include Q3's load on LP OUT via the joined block, ignoring modes that live
            // solely in the VCA's own states (e.g. IC-5 with C9 when Q3 is cut off).
            let (l, mut d, n_lp) = klm307_lin(parts, point, c0, c0, Options::DEFAULT)?;
            let r = l.reduce(c0)?;
            let mut b = Klm307Block::new(&r);
            start(&mut b, &mut d, &l, &r, point)?;
            let sys = b.linearised(&mut d, 1, 0, c0);
            let n_caps = r.gcap.len();
            out[k] = least_damped_pair(&sys.0, c0, |e, col| {
                // Compare eigenvector energy in capacitor voltages (h / gcap) between LP and VCA.
                let (mut lp2, mut vca2) = (0.0, 0.0);
                for i in 0..n_caps {
                    let inv_g = 1.0 / r.gcap[i];
                    let vr = e.v[(i, col)] * inv_g;
                    let vi = e.v[(i, col + 1)] * inv_g;
                    let mag2 = vr * vr + vi * vi;
                    if i < n_lp {
                        lp2 += mag2;
                    } else {
                        vca2 += mag2;
                    }
                }
                lp2 > 0.01 * (lp2 + vca2)
            });
            continue;
        }
        let (l, mut d) = korg35_lin(parts, filter, point, c0, Charges::Full, false, false)?;
        let r = l.reduce(c0)?;
        let mut b = Korg35Block::new(&r);
        start(&mut b, &mut d, &l, &r, point)?;
        let sys = b.linearised(&mut d, 1, 0, c0);
        out[k] = least_damped_pair(&sys.0, c0, |_, _| true);
    }
    Ok(out)
}

/// The highest frequency a filter is prewarped at, Hz (above it the band would bend).
pub const PREWARP_MAX: f64 = 20_000.0;

/// A filter's response feature, from its level (dB) on a rising frequency grid: its resonant
/// peak, or its -3 dB corner where it has none.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Feature {
    /// The grid index of the largest level.
    Peak(usize),
    /// The grid index after which the level crosses 3 dB under the passband's.
    Corner(usize),
    None,
}

/// The feature of a filter's response (a low-pass's passband at the grid's start, a
/// high-pass's at its end): a peak where the largest level is inside the grid and 3 dB over
/// the passband's end, otherwise the -3 dB corner from the largest level, falling away from
/// the passband. The tests find ngspice's features by the same rule.
pub fn feature(levels: &[f64], low_pass: bool) -> Feature {
    let n = levels.len();
    if n < 4 {
        return Feature::None;
    }
    let (imax, &max) = levels
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))
        .expect("levels");
    let pass = if low_pass { levels[0] } else { levels[n - 1] };
    if imax > 0 && imax < n - 1 && max > pass + 3.0 {
        return Feature::Peak(imax);
    }
    let target = max - 3.0;
    if low_pass {
        (imax..n - 1)
            .find(|&i| levels[i] >= target && levels[i + 1] < target)
            .map_or(Feature::None, Feature::Corner)
    } else {
        (1..=imax)
            .rev()
            .find(|&i| levels[i] >= target && levels[i - 1] < target)
            .map_or(Feature::None, |i| Feature::Corner(i - 1))
    }
}

/// A filter's companion factor prewarped as the CA-72's filter is: the trapezoidal rule maps
/// the continuous circuit's frequency `w` to `(2 / step) atan(w step / 2)`; with the factor
/// `w0 / tan(w0 step / 2)` in place of `2 / step` the frequency `w0` maps to itself. `w0` is
/// the block's small-signal [`feature`] (its resonance, or its corner) between 20 Hz and
/// [`PREWARP_MAX`], found on its own linearisation and mapped back through the bilinear map
/// (exact for the trapezoidal rule); where PEAK makes it oscillate by itself, its growing pole
/// pair's frequency instead. Under modulation the factor stays the knob's.
fn prewarp<const S: usize, const P: usize, const U: usize, const O: usize, D: Devices<P>>(
    b: &Block<S, P, U, O>,
    d: &mut D,
    rate: f64,
    c0: f64,
    low_pass: bool,
) -> f64 {
    let sys = b.linearised(d, 1, 0, c0);
    // Where PEAK makes the filter oscillate by itself (a pole pair in the right half plane, in
    // the band), its oscillation is what is heard: prewarp at that pair's frequency.
    {
        use plugin_kit_circuit::la::C64;
        let e = plugin_kit_circuit::la::eig(&sys.0);
        let mut unstable: Option<f64> = None;
        for (&re, &im) in e.d.iter().zip(&e.e) {
            let z = C64::new(re, im);
            let den = z + C64::ONE;
            if im <= 0.0 || den.abs() < 1e-12 || z.abs() <= 1.0 {
                continue;
            }
            let s = ((z - C64::ONE) / den).scale(c0);
            let f = s.abs() / std::f64::consts::TAU;
            if (20.0..=PREWARP_MAX).contains(&f) && unstable.is_none_or(|u| f < u) {
                unstable = Some(f);
            }
        }
        if let Some(fa) = unstable {
            if std::env::var_os("MS20_HI_PREWARP_TRACE").is_some() {
                eprintln!("prewarp: oscillation's pair {fa:.4} Hz");
            }
            let w = std::f64::consts::TAU * fa;
            return w / (w / (2.0 * rate)).tan();
        }
    }
    let level = |hz: f64| {
        let (re, im) = response(&sys, std::f64::consts::TAU * hz / rate);
        20.0 * re.hypot(im).log10()
    };
    let top = (0.45 * rate).min(PREWARP_MAX);
    let n = (200.0 * (top / 20.0).log10()) as usize;
    let freqs: Vec<f64> = (0..=n)
        .map(|i| 20.0 * (top / 20.0).powf(i as f64 / n as f64))
        .collect();
    let levels: Vec<f64> = freqs.iter().map(|&f| level(f)).collect();
    let fd = match feature(&levels, low_pass) {
        Feature::Peak(i) => {
            // By golden section in log frequency.
            let (mut lo, mut hi) = (freqs[i - 1].ln(), freqs[i + 1].ln());
            let r = 0.618_033_988_749_894_9;
            for _ in 0..50 {
                let (x1, x2) = (hi - r * (hi - lo), lo + r * (hi - lo));
                if level(x1.exp()) > level(x2.exp()) {
                    hi = x2;
                } else {
                    lo = x1;
                }
            }
            (0.5 * (lo + hi)).exp()
        }
        Feature::Corner(i) => {
            let target = levels.iter().copied().fold(f64::NEG_INFINITY, f64::max) - 3.0;
            let (mut lo, mut hi) = (freqs[i], freqs[i + 1]);
            for _ in 0..50 {
                let mid = (lo * hi).sqrt();
                if (level(mid) - target) * (level(lo) - target) <= 0.0 {
                    hi = mid;
                } else {
                    lo = mid;
                }
            }
            (lo * hi).sqrt()
        }
        Feature::None => return c0,
    };
    // The continuous circuit's frequency that the model shows at fd.
    let fa = rate / std::f64::consts::PI * (std::f64::consts::PI * fd / rate).tan();
    if std::env::var_os("MS20_HI_PREWARP_TRACE").is_some() {
        eprintln!("prewarp: model {fd:.4} Hz, circuit {fa:.4} Hz");
    }
    let w = std::f64::consts::TAU * fa.min(PREWARP_MAX);
    w / (w / (2.0 * rate)).tan()
}

/// Pre-warms the process-wide cached full-range HP pole-pair table used during live sweeps.
pub fn warm_realtime_tables(cal: &Calibration) -> Result<(), String> {
    let _ = rt::cached_hp_pair_full(cal)?;
    Ok(())
}

pub(super) fn shared_hp_pair_full(cal: &Calibration) -> Result<std::sync::Arc<PairTable>, String> {
    rt::cached_hp_pair_full(cal)
}

pub(super) fn install_hp_pair_full(
    cal: &Calibration,
    table: std::sync::Arc<PairTable>,
) -> Result<(), String> {
    rt::install_hp_pair_full(cal, table)
}

/// The filter path's quality, as the CA-72's modes (D113). Each runs the trapezoidal rule with
/// the period-back start ([`Options::DEFAULT`]); they differ in the rate, and so in their
/// guarded distances from ngspice (`docs/realtime/fidelity.md`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Quality {
    /// HI: the model at twice the host's rate, and at four times where the settings make the
    /// filters oscillate too near twice's limit (D115, [`Path`]).
    #[default]
    Hi,
    /// The higher quality: four times the host's rate, every figure the model was accepted on.
    Higher,
}

impl Quality {
    /// The model's rate over the host's (HI's where it does not change rate).
    pub const fn factor(self) -> usize {
        match self {
            Quality::Hi => 2,
            Quality::Higher => 4,
        }
    }
}

/// HI runs at four times where the high-pass's least damped pair ([`Rev1::predicted_pairs`])
/// reaches this, Hz: there the filters oscillate at a few steps a period at twice the rate, and
/// four times takes fewer iterations a block (`docs/realtime/cost.md`).
pub const SWITCH_UP: f64 = 32_200.0;
/// HI returns to twice where the high-pass's pair falls below this, Hz.
pub const SWITCH_DOWN: f64 = 31_900.0;
/// The least time between HI's changes of rate, s.
pub const SWITCH_HOLD: f64 = 0.01;
/// The ring of twice-rate inputs and outputs HI keeps for a change of rate (a power of two).
const RING: usize = 64;

/// HI's change of rate between twice and four times the host's. The path runs the host's
/// samples up to twice the rate as always; at four times an inner interpolator and decimator
/// pair takes them up and down again, each with a delay of `d` whole samples at twice the rate.
/// At twice, the model reads its input `d` samples back and its output is read `d` samples
/// later, so the model's time is the same at either rate and its state carries across
/// ([`Rev1::switch_rate`]). Going up, the inner interpolator is loaded from the ring of inputs and
/// the model takes the half step the four-times path would have taken; the output is read from
/// the ring until the inner decimator holds only four-times outputs. Going down, the inner
/// decimator keeps filtering its four-times history. The new input pairs come from the twice-rate
/// solve with an interpolated half-step. Once the old samples leave the filter, the output fades
/// to the ring at the same latency.
#[derive(Debug, Clone)]
struct Switch {
    up: super::up::Up2,
    down: super::up::Down2,
    d: usize,
    xin: [f64; RING],
    yout: [f64; RING],
    at: usize,
    four: bool,
    want_four: bool,
    pending: f64,
    /// Twice-rate samples left in the current output handoff.
    handoff: usize,
    smooth_return: bool,
    hold: usize,
    hold_steps: usize,
    switches: u64,
    forced: Option<bool>,
    /// Last `fc[0]` passed to `Path::decide` (`NaN` when invalidated by panel/force change).
    last_fc0: f64,
    /// The model's output read ([`Read::index`]).
    read: usize,
}

impl Switch {
    fn back(r: &[f64; RING], at: usize, n: usize) -> f64 {
        r[(at + RING - n) & (RING - 1)]
    }

    #[inline(never)]
    fn step_four(&mut self, m: &mut Rev1, x: f64) -> f64 {
        let read = self.read.min(2);
        let (a, b) = self.up.push(x);
        let ya = m.step(a)[read];
        self.yout[self.at] = ya;
        let o = self.down.push(self.pending, ya);
        let out = if self.handoff > 0 {
            self.handoff -= 1;
            Switch::back(&self.yout, self.at, self.d)
        } else {
            o
        };
        if !self.want_four && self.hold == 0 {
            let smooth = m.hp_is_limiting_above_host_nyquist();
            if m.switch_rate().is_ok() {
                self.four = false;
                self.pending = ya;
                // Allow 2*d+1 steps to replace the FIR history, then d to fade it out.
                self.handoff = 3 * self.d + 1;
                self.smooth_return = smooth;
                self.hold = self.hold_steps;
                self.switches += 1;
                return out;
            }
        }
        self.pending = m.step(b)[read];
        out
    }

    #[cold]
    #[inline(never)]
    fn step_two_handoff(&mut self, y: f64, delayed: f64) -> f64 {
        let next = if self.smooth_return {
            // The first twice-rate steps can re-lock the ultrasonic oscillation
            // and create a broadband transient. A short binomial FIR rounds that
            // transient before decimation. Its four-step delay lasts only until
            // the handoff fades to the normal ring.
            let at = |n| Switch::back(&self.yout, self.at, n);
            (y + at(8)
                + 8.0 * (at(1) + at(7))
                + 28.0 * (at(2) + at(6))
                + 56.0 * (at(3) + at(5))
                + 70.0 * at(4))
                / 256.0
        } else {
            y
        };
        let filtered = self.down.push((self.pending + next) * 0.5, next);
        self.pending = next;
        let mix = self.handoff.min(self.d) as f64 / self.d as f64;
        self.handoff -= 1;
        delayed + mix * (filtered - delayed)
    }

    #[cold]
    #[inline(never)]
    fn try_switch_to_four(&mut self, m: &mut Rev1, x: f64) {
        if m.switch_rate().is_ok() {
            // The interpolator holds the inputs to the last one, then interpolates it: its
            // on-grid output is the input the model just took, its other the half step on.
            let len = self.up.len();
            for j in (1..=len).rev() {
                self.up.load(Switch::back(&self.xin, self.at, j));
            }
            let (_, b) = self.up.push(x);
            self.pending = m.step(b)[self.read.min(2)];
            self.handoff = 2 * self.d + 1;
            self.four = true;
            self.hold = self.hold_steps;
            self.switches += 1;
        }
    }

    /// One sample at twice the host's rate.
    #[inline]
    fn step(&mut self, m: &mut Rev1, x: f64) -> f64 {
        self.at = (self.at + 1) & (RING - 1);
        self.xin[self.at] = x;
        self.hold = self.hold.saturating_sub(1);
        if self.four {
            return self.step_four(m, x);
        }
        let y = m.step(Switch::back(&self.xin, self.at, self.d))[self.read.min(2)];
        self.yout[self.at] = y;
        let delayed = Switch::back(&self.yout, self.at, self.d);
        let out = if self.handoff > 0 {
            self.step_two_handoff(y, delayed)
        } else {
            delayed
        };
        if self.want_four && self.hold == 0 {
            self.try_switch_to_four(m, x);
        }
        out
    }
}

/// The path as the plug-in would run it: the host's samples at the high-pass's input
/// upsampled by [`Up2`] stages, the filters and VCA at `factor` times the host's rate, SIGNAL OUT
/// decimated by the kit's `over::Half` stages. HI ([`Path::with_quality`]) changes between twice
/// and four times as its settings ask ([`SWITCH_UP`]) when the solver can use both rates.
#[derive(Debug, Clone)]
pub struct Path {
    pub model: Rev1,
    up: Vec<super::up::Up2>,
    down: Vec<super::up::Down2>,
    factor: usize,
    buf: [f64; MAX_HI_FACTOR],
    switch: Option<Box<Switch>>,
    /// The model's output read ([`Read::index`]).
    read: usize,
    /// Rest output value for zero-allocation resets.
    rest_out: f64,
}

/// The output a [`Path`] reads.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Read {
    /// SIGNAL OUT, through the VCA: the voice's output.
    #[default]
    SignalOut,
    /// LP OUT, the low-pass's output loaded by the build's VCA ([`vca_input`]), for studies.
    LpOut,
}

impl Read {
    /// Its index in [`Rev1::step`]'s outputs.
    pub const fn index(self) -> usize {
        match self {
            Read::SignalOut => 2,
            Read::LpOut => 1,
        }
    }
}

/// A [`Path`]'s rate: HI's, which changes between twice and four times the host's as its settings
/// ask, or a fixed factor (2, 4 or 8).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rate {
    Hi,
    Fixed(usize),
}

// Keep the prewarp ceiling (20 kHz) below the solver's Nyquist frequency.
const MIN_HI_SOLVE_RATE: f64 = 48_000.0;
pub(super) const MAX_HI_FACTOR: usize = 64;

impl Rate {
    pub(super) fn fixed_factor(self, host: f64) -> Result<usize, String> {
        match self {
            // At high host rates the native rate is already above the circuit bandwidth.
            Self::Hi if host * 2.0 > super::MAX_SAMPLE_RATE => Ok(1),
            Self::Hi => [2, 4, 8, 16, 32, MAX_HI_FACTOR]
                .into_iter()
                .find(|&factor| host * factor as f64 >= MIN_HI_SOLVE_RATE)
                .ok_or_else(|| format!("unsupported filter host rate {host} Hz")),
            Self::Fixed(factor @ (2 | 4 | 8)) => Ok(factor),
            Self::Fixed(_) => Err("the oversampling factor is 2, 4 or 8".into()),
        }
    }
}

impl Path {
    /// `factor` 2, 4 or 8.
    pub fn new(
        host: f64,
        factor: usize,
        panel: &Panel,
        controls: Controls,
    ) -> Result<Path, String> {
        Path::with_options(host, factor, panel, controls, Options::DEFAULT)
    }

    /// The path on the circuit `cal`, reading `read`, at `rate`; every other constructor is this
    /// one on [`calibration::DEFAULT`] reading SIGNAL OUT.
    #[allow(clippy::too_many_arguments)]
    pub fn on(
        cal: Calibration,
        read: Read,
        host: f64,
        rate: Rate,
        panel: &Panel,
        controls: Controls,
        options: Options,
    ) -> Result<Path, String> {
        if rate == Rate::Hi
            && (MIN_HI_SOLVE_RATE / 2.0..=super::MAX_SAMPLE_RATE / 4.0).contains(&host)
        {
            Path::switching_on(cal, read, host, panel, controls, options)
        } else {
            let factor = rate.fixed_factor(host)?;
            Path::fixed_on(cal, read, host, factor, panel, controls, options)
        }
    }

    /// The output the path reads.
    pub fn read(&self) -> Read {
        if self.read == Read::LpOut.index() {
            Read::LpOut
        } else {
            Read::SignalOut
        }
    }

    /// The path at a [`Quality`]: HI changes rate as its settings ask.
    pub fn with_quality(
        host: f64,
        quality: Quality,
        panel: &Panel,
        controls: Controls,
    ) -> Result<Path, String> {
        match quality {
            Quality::Hi => Path::switching(host, panel, controls, Options::DEFAULT),
            Quality::Higher => {
                Path::with_options(host, quality.factor(), panel, controls, Options::DEFAULT)
            }
        }
    }

    /// HI's path: twice the host's rate, four times where the high-pass's pair asks,
    /// or a fixed factor when that range would put the solver outside its operating rates.
    pub fn switching(
        host: f64,
        panel: &Panel,
        controls: Controls,
        options: Options,
    ) -> Result<Path, String> {
        Path::on(
            calibration::DEFAULT,
            Read::SignalOut,
            host,
            Rate::Hi,
            panel,
            controls,
            options,
        )
    }

    fn switching_on(
        cal: Calibration,
        read: Read,
        host: f64,
        panel: &Panel,
        controls: Controls,
        options: Options,
    ) -> Result<Path, String> {
        let mut model = Rev1::on(
            cal,
            2.0 * host,
            Some(4.0 * host),
            panel,
            controls,
            true,
            0.0,
            options,
        )?;
        let read = read.index();
        let rest = model.step(0.0)[read];
        let inner = super::up::Up2::new();
        let mut down = super::up::Down2::new();
        if inner.delay().fract() != 0.0 || inner.delay() as usize != down.delay() {
            return Err("the inner pair's delays must be equal whole samples".into());
        }
        down.fill(rest);
        let mut outer = super::up::Down2::new();
        outer.fill(rest);
        let mut p = Path {
            model,
            up: vec![super::up::Up2::new()],
            down: vec![outer],
            factor: 2,
            buf: [0.0; MAX_HI_FACTOR],
            switch: Some(Box::new(Switch {
                d: down.delay(),
                up: inner,
                down,
                xin: [0.0; RING],
                yout: [rest; RING],
                at: 0,
                four: false,
                want_four: false,
                pending: rest,
                handoff: 0,
                smooth_return: false,
                hold: 0,
                hold_steps: (SWITCH_HOLD * 2.0 * host).ceil() as usize,
                switches: 0,
                forced: None,
                last_fc0: f64::NAN,
                read,
            })),
            read,
            rest_out: rest,
        };
        p.decide();
        Ok(p)
    }

    /// New controls (EG2's and the other modulation's voltages): HI chooses its rate again.
    pub fn set_controls(&mut self, controls: Controls) -> Result<(), String> {
        self.model.set_controls(controls)?;
        self.decide_if_moved();
        Ok(())
    }

    /// Independent HP and LP EG/EXT CV inputs (for patchbay `hp_cv` / `lp_cv` break jacks).
    pub fn set_controls_split(
        &mut self,
        hp_eg2_vcf: f64,
        lp_eg2_vcf: f64,
        to_vcf: f64,
        eg2_vca: f64,
    ) -> Result<(), String> {
        self.model
            .set_controls_split(hp_eg2_vcf, lp_eg2_vcf, to_vcf, eg2_vca)?;
        self.decide_if_moved();
        Ok(())
    }

    /// New pots and switches ([`Rev1::set_panel`]: not for the audio thread); HI chooses its
    /// rate again.
    pub fn set_panel(&mut self, panel: &Panel) -> Result<(), String> {
        self.model.set_panel(panel)?;
        self.decide();
        Ok(())
    }

    /// Prepares the real-time Schur-complement pot basis off the audio thread (see
    /// [`Rev1::enable_realtime_pots`]).
    pub fn enable_realtime_pots(&mut self, panel: &Panel) -> Result<(), String> {
        self.model.enable_realtime_pots(panel)
    }

    /// Zero-allocation real-time update of HP/LP Cutoff, Peak, Mod Depth, EG Depth, and Volume;
    /// HI re-evaluates its 2x/4x rate choice immediately.
    pub fn set_panel_realtime(&mut self, panel: &Panel) -> Result<(), String> {
        self.model.set_panel_realtime(panel)?;
        self.decide();
        Ok(())
    }

    #[inline]
    fn decide_if_moved(&mut self) {
        if let Some(s) = &mut self.switch {
            let fc0 = self.model.fc[0];
            if fc0 == s.last_fc0 {
                return;
            }
            s.last_fc0 = fc0;
            let p = self.model.predicted_hp_pair().unwrap_or(0.0);
            s.want_four = s
                .forced
                .unwrap_or(p >= if s.want_four { SWITCH_DOWN } else { SWITCH_UP });
        }
    }

    fn decide(&mut self) {
        if let Some(s) = &mut self.switch {
            s.last_fc0 = self.model.fc[0];
            let p = self.model.predicted_hp_pair().unwrap_or(0.0);
            s.want_four = s
                .forced
                .unwrap_or(p >= if s.want_four { SWITCH_DOWN } else { SWITCH_UP });
        }
    }

    /// For studies and tests: HI held at four times (`Some(true)`) or twice (`Some(false)`)
    /// whatever its settings, from its next sample (after the hold), or `None` to choose again.
    pub fn force(&mut self, four: Option<bool>) {
        if let Some(s) = &mut self.switch {
            s.forced = four;
        }
        self.decide();
    }

    /// Whether HI runs at four times now.
    pub fn four(&self) -> bool {
        self.switch.as_ref().is_some_and(|s| s.four)
    }

    /// HI's changes of rate so far.
    pub fn switches(&self) -> u64 {
        self.switch.as_ref().map_or(0, |s| s.switches)
    }

    /// The underlying model's solver counters.
    pub fn total(&self) -> Counters {
        self.model.total()
    }

    /// The circuit calibration this path renders.
    pub fn calibration(&self) -> Calibration {
        self.model.calibration()
    }

    /// As [`Path::new`] with the solve's and devices' `options`.
    pub fn with_options(
        host: f64,
        factor: usize,
        panel: &Panel,
        controls: Controls,
        options: Options,
    ) -> Result<Path, String> {
        Path::on(
            calibration::DEFAULT,
            Read::SignalOut,
            host,
            Rate::Fixed(factor),
            panel,
            controls,
            options,
        )
    }

    fn fixed_on(
        cal: Calibration,
        read: Read,
        host: f64,
        factor: usize,
        panel: &Panel,
        controls: Controls,
        options: Options,
    ) -> Result<Path, String> {
        let mut model = Rev1::on(
            cal,
            host * factor as f64,
            None,
            panel,
            controls,
            true,
            0.0,
            options,
        )?;
        let read = read.index();
        let stages = factor.trailing_zeros() as usize;
        let rest = model.step(0.0)[read];
        let up = (0..stages).map(|_| super::up::Up2::new()).collect();
        let down = (0..stages)
            .map(|_| {
                let mut h = super::up::Down2::new();
                h.fill(rest);
                h
            })
            .collect();
        Ok(Path {
            model,
            up,
            down,
            factor,
            buf: [0.0; MAX_HI_FACTOR],
            switch: None,
            read,
            rest_out: rest,
        })
    }

    /// Resets the filter + VCA model and oversampling delay lines to rest (zero allocations).
    pub fn reset_to_rest(&mut self) {
        self.model.reset_to_rest();
        for u in &mut self.up {
            u.fill(0.0);
        }
        for d in &mut self.down {
            d.fill(self.rest_out);
        }
        self.buf.fill(0.0);
        if let Some(s) = &mut self.switch {
            s.up.fill(0.0);
            s.down.fill(self.rest_out);
            s.xin.fill(0.0);
            s.yout.fill(self.rest_out);
            s.pending = self.rest_out;
            s.handoff = 0;
        }
        self.decide();
    }

    /// The delay at the host's rate, samples (up and down).
    pub fn latency(&self) -> f64 {
        // HI's inner pair: its whole delay at twice the rate, at either rate.
        let mut d = self.switch.as_ref().map_or(0.0, |s| s.d as f64);
        let mut scale = 1.0;
        for (u, h) in self.up.iter().zip(&self.down) {
            // Each stage's delay at its lower rate.
            d += (u.delay() + h.delay() as f64) * scale;
            scale *= 0.5;
        }
        d
    }

    /// One host sample in, one out.
    #[inline]
    pub fn process(&mut self, x: f64) -> f64 {
        if let (Some(s), Some(up), Some(down)) =
            (&mut self.switch, self.up.first_mut(), self.down.first_mut())
        {
            let (a, b) = up.push(x);
            let ya = s.step(&mut self.model, a);
            let yb = s.step(&mut self.model, b);
            return down.push(ya, yb);
        }
        if self.factor == 4
            && let ([u0, u1], [d0, d1]) = (self.up.as_mut_slice(), self.down.as_mut_slice())
        {
            let (x0, x1) = u0.push(x);
            // Match the reverse-order loop below so stateful `u1` sees `x1` then `x0`.
            let (b0, b1) = u1.push(x1);
            let (a0, a1) = u1.push(x0);
            let read = self.read.min(2);
            let y0 = self.model.step(a0)[read];
            let y1 = self.model.step(a1)[read];
            let y2 = self.model.step(b0)[read];
            let y3 = self.model.step(b1)[read];
            let z0 = d0.push(y0, y1);
            let z1 = d0.push(y2, y3);
            return d1.push(z0, z1);
        }
        self.process_fixed(x)
    }

    #[inline(never)]
    fn process_fixed(&mut self, x: f64) -> f64 {
        let n = self.factor;
        let read = self.read.min(2);
        // Up: each stage doubles the samples in `buf`.
        self.buf[0] = x;
        let mut len = 1;
        for u in &mut self.up {
            for i in (0..len).rev() {
                let (a, b) = u.push(self.buf[i]);
                self.buf[2 * i] = a;
                self.buf[2 * i + 1] = b;
            }
            len *= 2;
        }
        debug_assert_eq!(len, n);
        for i in 0..n {
            self.buf[i] = self.model.step(self.buf[i])[read];
        }
        // Down: each stage halves them.
        for h in &mut self.down {
            len /= 2;
            for i in 0..len {
                self.buf[i] = h.push(self.buf[2 * i], self.buf[2 * i + 1]);
            }
        }
        self.buf[0]
    }
}

fn check(c: &Controls) -> Result<(), String> {
    if [c.eg2_vcf, c.to_vcf, c.eg2_vca]
        .iter()
        .all(|v| v.is_finite())
    {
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
        let vc = point.v(a)? - point.v(k)?;
        b.rest_v[i] = vc;
        b.h[i] = r.gcap[i] * vc;
    }
    b.h_prev = b.h;
    let mut p = [0.0; P];
    for (i, (a, k)) in l.port_nodes.iter().enumerate() {
        p[i] = point.v(a)? - point.v(k)?;
    }
    b.rest_p = p;
    b.p1 = p;
    b.p2 = p;
    d.rest(&p);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The calibration the unit tests below were accepted on (D109 to D117), whatever the default.
    const OLD: Calibration = Calibration::REFERENCE_2026_11_06;

    /// The calibration with the KLM-307's VCA, on which its joined block was accepted.
    const NEW: Calibration = Calibration::REFERENCE_2026_11_23;

    #[test]
    fn peak_scan_matches_float_max() {
        let mut peak = 0.0;
        let mut reference = 0.0_f64;
        for x in [
            -0.0_f64,
            f64::NAN,
            -1e-9,
            1.0,
            -1.0,
            -2.0,
            f64::NAN,
            f64::NEG_INFINITY,
        ] {
            peak = max_abs(peak, x);
            reference = reference.max(x.abs());
            assert_eq!(peak.to_bits(), reference.to_bits());
        }
    }

    #[test]
    fn paired_junctions_match_independent_anchors() {
        let mut paired = FastBjt::new(&md::Q2SC945);
        let mut scalar = paired;
        let edge = paired.neg3_vt;
        let delta = SHIFT_LIMIT / paired.inv_vt;
        for (vbe, vbc) in [
            (0.0, -0.0), // cold
            (delta.next_down(), -delta.next_down()),
            (delta.next_up(), 0.0), // one refill
            (delta, 0.56),
            (0.62, 0.54),
            (0.621, 0.539), // two hits
            (edge, edge),
            (edge.next_down(), edge.next_up()),
            (0.64, -0.5),
            (-0.5, 0.64),
            (0.64, 0.64),
        ] {
            let ((ie, ge), (ic, gc)) = paired.junctions(vbe, vbc);
            let (ie_ref, ge_ref) = scalar.junction_be_anchored(vbe);
            let (ic_ref, gc_ref) = scalar.junction_bc_anchored(vbc);
            let bits = |d: &FastBjt, values: [f64; 4]| {
                [values, [d.be_v_ref, d.bc_v_ref, d.be_iev_ref, d.bc_iev_ref]]
                    .map(|row| row.map(f64::to_bits))
            };
            assert_eq!(
                bits(&paired, [ie, ge, ic, gc]),
                bits(&scalar, [ie_ref, ge_ref, ic_ref, gc_ref]),
                "at {vbe}, {vbc}"
            );
        }
    }

    /// Both calibrations render to SIGNAL OUT: the 2026-11-06 build through its early VCA's block,
    /// the 2026-11-23 build through the low-pass joined to the KLM-307's VCA; FILTER TYPE REV 2 is
    /// refused; the constructors without a calibration build the default.
    #[test]
    fn both_calibrations_render() {
        let p = Panel::default();
        for cal in [OLD, NEW] {
            let mut m = Rev1::on(
                cal,
                96_000.0,
                None,
                &p,
                Controls::default(),
                true,
                0.0,
                Options::DEFAULT,
            )
            .expect("model");
            assert!(models_vca(&cal));
            assert_eq!(m.vca.is_some(), cal.build.vca == Vca::Early);
            assert_eq!(m.klm307.is_some(), cal.build.vca == Vca::Klm307);
            let mut peak = [0.0f64; 3];
            for n in 0..4800 {
                let y = m.step(0.1 * (std::f64::consts::TAU * 500.0 * n as f64 / 96_000.0).sin());
                assert!(y.iter().all(|v| v.is_finite()), "{y:?}");
                for k in 0..3 {
                    peak[k] = peak[k].max(y[k].abs());
                }
            }
            assert!(peak.iter().all(|&v| v > 1e-3), "{peak:?}");
            assert_eq!(m.total().capped, 0);
            assert!(m.nodes(1).is_ok() && m.nodes(2).is_ok());
            assert!(m.nodes(3).is_err());
        }
        let rev2 = NEW.with_filters(Filters::Klm307);
        let e = Rev1::on(
            rev2,
            96_000.0,
            None,
            &p,
            Controls::default(),
            true,
            0.0,
            Options::DEFAULT,
        )
        .expect_err("REV 2");
        assert!(e.contains("REV 2 has no HI model"), "{e}");
        let d = Rev1::new(96_000.0, &p, Controls::default()).expect("default");
        assert_eq!(d.calibration(), calibration::DEFAULT);
    }

    /// The default is the 2026-11-23 calibration, and every constructor without a calibration
    /// renders SIGNAL OUT on it, through the low-pass joined to the KLM-307's VCA: each default
    /// `Path` bit for bit as the same path built on `REFERENCE_2026_11_23` by name.
    #[test]
    fn the_default_renders_signal_out_on_2026_11_23() {
        assert_eq!(calibration::DEFAULT, NEW);
        let (p, c, o) = (Panel::default(), Controls::default(), Options::DEFAULT);
        let host = 48_000.0;
        let paths = [
            (Path::new(host, 2, &p, c), Rate::Fixed(2)),
            (Path::with_options(host, 4, &p, c, o), Rate::Fixed(4)),
            (Path::with_quality(host, Quality::Hi, &p, c), Rate::Hi),
            (
                Path::with_quality(host, Quality::Higher, &p, c),
                Rate::Fixed(4),
            ),
            (Path::switching(host, &p, c, o), Rate::Hi),
        ];
        for (made, rate) in paths {
            let mut d = made.expect("default path");
            let mut n = Path::on(NEW, Read::SignalOut, host, rate, &p, c, o).expect("named path");
            assert_eq!(d.read(), Read::SignalOut);
            assert_eq!(d.model.calibration(), NEW);
            assert!(d.model.klm307.is_some() && d.model.vca.is_none());
            let mut peak = 0.0f64;
            for i in 0..2400 {
                let x = 0.3 * (std::f64::consts::TAU * 500.0 * i as f64 / host).sin();
                let (a, b) = (d.process(x), n.process(x));
                assert!(a.is_finite());
                assert_eq!(a.to_bits(), b.to_bits(), "sample {i}");
                peak = peak.max(a.abs());
            }
            assert!(peak > 1e-3, "{peak}");
            assert_eq!(d.model.total().capped, 0);
        }
        for m in [
            Rev1::new(96_000.0, &p, c),
            Rev1::with(96_000.0, &p, c, true, 0.0),
            Rev1::with_options(96_000.0, &p, c, 0.0, o),
        ] {
            let mut m = m.expect("default model");
            assert_eq!(m.calibration(), NEW);
            assert!(m.klm307.is_some());
            let y = m.step(0.1);
            assert!(y.iter().all(|v| v.is_finite()), "{y:?}");
        }
    }

    /// Fast inline KLM-307 device evaluation matches `plugin_kit_circuit::dev::BjtP` across
    /// forward, reverse (< -3 vt), below-fcp and above-fcp bias regions.
    #[test]
    fn fast_klm307_devices_match_kit_bjt() {
        let p = Panel::default();
        let mut m = Rev1::on(
            NEW,
            96_000.0,
            None,
            &p,
            Controls::default(),
            true,
            0.0,
            Options::DEFAULT,
        )
        .expect("model");
        let k = m.klm307.as_mut().expect("klm307");
        for bias in [
            k.block.p1,
            [0.62, -0.5, 0.55, 0.2, 0.58, 0.45, 0.53, 0.53, 0.53, 0.53],
            [-0.2, -0.2, 0.1, -0.5, 0.3, -0.45, -0.2, -0.1, 0.2, -0.3],
        ] {
            let (mut yd, mut fd) = ([0.0; 10], [[0.0; 10]; 10]);
            k.d.eval(&bias, &mut yd, &mut fd);
            let mut yc = [0.0; 10];
            let jac = k.d.eval_compact(&bias, &mut yc);
            for i in 0..10 {
                let rel = (yd[i] - yc[i]).abs() / yd[i].abs().max(1e-20);
                assert!(rel < 1e-13, "y[{i}] at {bias:?}: {} vs {}", yd[i], yc[i]);
            }
            let pairs = [
                (fd[0][0], jac.q2[0][0]),
                (fd[0][1], jac.q2[0][1]),
                (fd[1][0], jac.q2[1][0]),
                (fd[1][1], jac.q2[1][1]),
                (fd[2][2], jac.q3[0][0]),
                (fd[2][3], jac.q3[0][1]),
                (fd[3][2], jac.q3[1][0]),
                (fd[3][3], jac.q3[1][1]),
                (fd[4][4], jac.q1),
                (fd[5][5], jac.d),
                (fd[6][6], jac.v3[0][0]),
                (fd[6][7], jac.v3[0][1]),
                (fd[7][6], jac.v3[1][0]),
                (fd[7][7], jac.v3[1][1]),
                (fd[8][8], jac.v4[0][0]),
                (fd[8][9], jac.v4[0][1]),
                (fd[9][8], jac.v4[1][0]),
                (fd[9][9], jac.v4[1][1]),
            ];
            for (idx, (a, b)) in pairs.into_iter().enumerate() {
                let rel = (a - b).abs() / a.abs().max(1e-20);
                assert!(
                    rel < 1e-13,
                    "jac[{idx}] at {bias:?}: {a:e} vs {b:e} ({rel:e})"
                );
            }
        }
    }

    /// The exact rank-1 Schur complement solve (`schur_solve_klm307`) matches dense 10x10 LU on
    /// `I - K F` to machine precision across panels and operating points.
    #[test]
    fn schur_solve_matches_dense_10x10() {
        for (hp, lp, eg2) in [
            ((0.5, 0.0), (0.5, 0.0), 5.0),
            ((0.0, 0.0), (0.7, 0.7), 5.0),
            ((1.0, 1.0), (1.0, 1.0), 1.0),
            ((0.0, 0.0), (0.2, 1.0), 0.0),
        ] {
            let mut p = Panel::default();
            (p.high_pass.cutoff, p.high_pass.peak) = hp;
            (p.low_pass.cutoff, p.low_pass.peak) = lp;
            p.volume = 1.0;
            let ctrl = Controls {
                eg2_vca: eg2,
                ..Controls::default()
            };
            let mut m = Rev1::on(NEW, 96_000.0, None, &p, ctrl, true, 0.0, Options::DEFAULT)
                .expect("model");
            let k = m.klm307.as_mut().expect("klm307");
            let mut v = k.block.p1;
            for (i, x) in v.iter_mut().enumerate() {
                *x += 0.015 * if i % 2 == 0 { 1.0 } else { -1.0 };
            }
            let (mut yd, mut fd) = ([0.0; 10], [[0.0; 10]; 10]);
            k.d.eval(&v, &mut yd, &mut fd);
            let mut yc = [0.0; 10];
            let jac = k.d.eval_compact(&v, &mut yc);
            for i in 0..10 {
                let rel = (yd[i] - yc[i]).abs() / yd[i].abs().max(1e-20);
                assert!(
                    rel < 1e-13,
                    "y[{i}] mismatch: {} vs {} ({rel:e})",
                    yd[i],
                    yc[i]
                );
            }
            let mut jm = [[0.0; 10]; 10];
            for i in 0..10 {
                for &(at, nb) in Klm307Devices::BLOCKS {
                    for j in at..at + nb {
                        let mut s = if i == j { 1.0 } else { 0.0 };
                        for l in at..at + nb {
                            s -= k.block.k[i][l] * fd[l][j];
                        }
                        jm[i][j] = s;
                    }
                }
            }
            let rhs: [f64; 10] = std::array::from_fn(|i| 0.01 * (i as f64 - 4.5));
            let mut x_dense = rhs;
            solve_dense(&mut jm, &mut x_dense);
            let mut x_schur = rhs;
            let mut lu = Klm307SchurLu::zeroed();
            lu.factor_and_solve_into(&k.block.k, &jac, &mut x_schur);
            let mut x_reused = rhs;
            lu.solve_with_d(&k.block.k, jac.d, 0.0, 1.0, &mut x_reused);
            // Also verify rank-1 diode-column Woodbury update matches dense 10x10 for a shifted jac.d.
            let d_shifted = jac.d * 10.0 + 5e-4;
            let mut jm_shift = [[0.0; 10]; 10];
            let mut fd_shift = fd;
            fd_shift[5][5] = d_shifted;
            for i in 0..10 {
                for &(at, nb) in Klm307Devices::BLOCKS {
                    for j in at..at + nb {
                        let mut s = if i == j { 1.0 } else { 0.0 };
                        for l in at..at + nb {
                            s -= k.block.k[i][l] * fd_shift[l][j];
                        }
                        jm_shift[i][j] = s;
                    }
                }
            }
            let mut x_dense_shift = rhs;
            solve_dense(&mut jm_shift, &mut x_dense_shift);
            let delta = d_shifted - lu.d_l;
            let den = 1.0 - delta * lu.w_l[5];
            let mut x_woodbury = rhs;
            lu.solve_with_d(&k.block.k, d_shifted, delta, den, &mut x_woodbury);
            let err_woodbury = x_dense_shift
                .iter()
                .zip(x_woodbury)
                .map(|(a, b)| (a - b).abs())
                .fold(0.0f64, f64::max);
            let scale_shift = x_dense_shift
                .iter()
                .fold(0.0f64, |m, x| m.max(x.abs()))
                .max(1e-12);
            assert!(
                err_woodbury < 1e-11 * scale_shift,
                "Schur Woodbury vs dense mismatch: {err_woodbury:e} (scale {scale_shift:e})"
            );
            let scale = x_dense
                .iter()
                .fold(0.0f64, |m, x| m.max(x.abs()))
                .max(1e-12);
            let err = x_dense
                .iter()
                .zip(x_schur)
                .map(|(a, b)| (a - b).abs())
                .fold(0.0f64, f64::max);
            assert!(
                err < 1e-12 * scale,
                "Schur vs dense mismatch: {err:e} (scale {scale:e})"
            );
            let err_reuse = x_dense
                .iter()
                .zip(x_reused)
                .map(|(a, b)| (a - b).abs())
                .fold(0.0f64, f64::max);
            assert!(
                err_reuse < 1e-12 * scale,
                "Schur reuse vs dense mismatch: {err_reuse:e} (scale {scale:e})"
            );
        }
    }

    /// Every part of the KLM-307's VCA section is in the joined block exactly once, as the input
    /// divider (in the low-pass's network), a linear part, a device, or left out (D15, whose
    /// anode no other part of the build touches).
    #[test]
    fn the_klm307_vcas_parts_are_each_modelled_once() {
        let p = Panel::default();
        let typed = NEW.parts(&[Section::VcaOutput], &p).expect("parts");
        let listed: Vec<&str> = vca_input(Vca::Klm307)
            .into_iter()
            .chain(KLM307_LINEAR)
            .chain(KLM307_DEVICES)
            .chain(KLM307_OPEN)
            .collect();
        let names: Vec<String> = typed
            .iter()
            .map(|q| {
                if q.instance.is_empty() {
                    q.refdes.clone()
                } else {
                    format!("{}.{}", q.instance, q.refdes)
                }
            })
            .collect();
        for n in &names {
            assert_eq!(
                listed.iter().filter(|l| l.eq_ignore_ascii_case(n)).count(),
                1,
                "{n} not listed once"
            );
        }
        assert_eq!(listed.len(), names.len(), "{names:?}");
        let all = NEW
            .parts(
                &[Section::HighPass, Section::LowPass, Section::VcaOutput],
                &p,
            )
            .expect("parts");
        let d15 = all.iter().find(|q| q.refdes == "D15").expect("D15");
        let anode = &d15.nodes[0];
        assert_eq!(
            all.iter().filter(|q| q.nodes.contains(anode)).count(),
            1,
            "D15's anode {anode} is driven"
        );
    }

    /// On the KLM-307 VCA, `pairs_on` and `Rev1::predicted_pairs` include Q3's load on LP OUT:
    /// conducting Q3 (EG2 at 5 V) shifts the low-pass's pole pair from cut-off Q3 (EG2 at 0 V)
    /// and matches the joined block's linearisation, while a non-resonant low-pass (PEAK 0) still
    /// reports `None` rather than the VCA op-amp's MHz pole.
    #[test]
    fn pairs_on_and_predicted_pairs_include_q3_load() {
        let mut p = Panel::default();
        (p.low_pass.cutoff, p.low_pass.peak) = (0.2, 1.0);
        let on = Controls {
            eg2_vca: 5.0,
            ..Controls::default()
        };
        let off = Controls {
            eg2_vca: 0.0,
            ..Controls::default()
        };
        let f_on = pairs_on(NEW, &p, on).expect("Q3 on")[1].expect("pair on");
        let f_off = pairs_on(NEW, &p, off).expect("Q3 off")[1].expect("pair off");
        let shift_cents = 1200.0 * (f_on / f_off).log2();
        eprintln!(
            "LP pair shift with Q3 conducting (mark 2, PEAK 10): {f_on:.4} vs {f_off:.4} Hz ({shift_cents:+.3} cents)"
        );
        assert!(
            shift_cents > 0.4,
            "expected Q3 load to shift LP pair, got {shift_cents:+.4} cents"
        );
        // Predicted pair from the rate-switch table agrees with pairs_on at the operating point.
        let m = Rev1::on(
            NEW,
            96_000.0,
            Some(192_000.0),
            &p,
            on,
            true,
            0.0,
            Options::DEFAULT,
        )
        .expect("model");
        let pred = m.predicted_pairs()[1].expect("predicted pair");
        let err_cents = 1200.0 * (pred / f_on).log2().abs();
        assert!(err_cents < 1e-4, "predicted {pred} vs pairs_on {f_on}");
        // Non-resonant low-pass (PEAK 0) still has no low-pass complex pair even when Q3 is off.
        let mut flat = Panel::default();
        (flat.low_pass.cutoff, flat.low_pass.peak) = (0.5, 0.0);
        assert_eq!(pairs_on(NEW, &flat, off).expect("flat off")[1], None);
        assert_eq!(pairs_on(NEW, &flat, on).expect("flat on")[1], None);
    }

    /// HI's rate decision reads only the high-pass's predicted pair, so changing the low-pass's
    /// predicted pair renders bit-identically through rate switches.
    #[test]
    fn hi_rate_decision_renders_bit_identically_with_only_hp_pair() {
        let mut p = Panel::default();
        (p.high_pass.cutoff, p.high_pass.peak, p.high_pass.eg_depth) = (0.95, 0.7, 0.3);
        (p.low_pass.cutoff, p.low_pass.peak) = (0.5, 0.7);
        p.volume = 1.0;
        let base = Path::on(
            NEW,
            Read::SignalOut,
            48_000.0,
            Rate::Hi,
            &p,
            Controls::default(),
            Options::DEFAULT,
        )
        .expect("path");
        let mut a = base.clone();
        let mut b = base.clone();
        let mut c = base;
        // Perturb the low-pass pair table to None everywhere in b, and above SWITCH_UP everywhere in c.
        for row in &mut b.model.table.as_mut().expect("table").rows[1] {
            row.1 = f64::NAN;
        }
        for row in &mut c.model.table.as_mut().expect("table").rows[1] {
            row.1 = 100_000.0_f64.ln();
        }
        let n = 4800; // 100 ms sweep crossing SWITCH_UP and SWITCH_DOWN
        for i in 0..n {
            let t = i as f64 / 48_000.0;
            if i % 16 == 0 {
                let eg2 = 4.0 * (1.0 - (2.0 * t / 0.1 - 1.0).abs()).max(0.0);
                let ctrl = Controls {
                    eg2_vcf: eg2,
                    ..Controls::default()
                };
                a.set_controls(ctrl).expect("a");
                b.set_controls(ctrl).expect("b");
                c.set_controls(ctrl).expect("c");
            }
            let x = 0.5 * (2.0 * (t * 259.8415).fract() - 1.0);
            let (ya, yb, yc) = (a.process(x), b.process(x), c.process(x));
            assert_eq!(ya.to_bits(), yb.to_bits(), "sample {i} (LP=None)");
            assert_eq!(ya.to_bits(), yc.to_bits(), "sample {i} (LP=100kHz)");
        }
        assert!(
            a.switches() >= 2,
            "expected HI to switch up and down, got {}",
            a.switches()
        );
        assert_eq!(a.switches(), b.switches());
        assert_eq!(a.switches(), c.switches());
    }

    /// LP OUT carries the build's own VCA input: the KLM-307's 3.52 kΩ raises the low-pass's
    /// PEAK 10 pair at a low CUTOFF above the early VCA's 6.42 kΩ (the build report: +56 against
    /// +31 cents over the unloaded filter at mark 2).
    #[test]
    fn the_low_pass_is_loaded_by_the_builds_vca() {
        let mut p = Panel::default();
        (p.low_pass.cutoff, p.low_pass.peak) = (0.2, 1.0);
        let klm = Calibration::REFERENCE_2026_11_23;
        let early = Calibration {
            build: circuit::Build {
                vca: Vca::Early,
                ..klm.build
            },
            ..klm
        };
        let a = pairs_on(klm, &p, Controls::default()).expect("KLM-307")[1].expect("pair");
        let b = pairs_on(early, &p, Controls::default()).expect("early")[1].expect("pair");
        let cents = 1200.0 * (a / b).log2();
        eprintln!(
            "low-pass pair at fraction 0.2, PEAK 10: {a:.3} Hz against {b:.3} Hz, {cents:+.2} cents"
        );
        assert!(cents > 10.0, "{cents}");
        for (vca, parts) in [
            (Vca::Early, ["R123", "R121"]),
            (Vca::Klm307, ["R38", "R39"]),
        ] {
            assert_eq!(vca_input(vca), parts);
            let cal = Calibration {
                build: circuit::Build { vca, ..klm.build },
                ..klm
            };
            let typed = cal.parts(&[Section::VcaOutput], &p).expect("parts");
            for name in parts {
                let part = typed.iter().find(|q| q.refdes == name).expect("part");
                assert_eq!(
                    part.nodes[0],
                    if name == parts[0] {
                        "lp_out"
                    } else {
                        "vca_collector"
                    }
                );
            }
        }
    }

    /// HI is the default quality and runs the model at twice the host's rate; the higher
    /// quality at four times.
    #[test]
    fn the_quality_sets_the_rate() {
        assert_eq!(Quality::default(), Quality::Hi);
        let p = Panel::default();
        for (q, rate) in [(Quality::Hi, 96_000.0), (Quality::Higher, 192_000.0)] {
            let mut path = Path::on(
                OLD,
                Read::SignalOut,
                48_000.0,
                if q == Quality::Hi {
                    Rate::Hi
                } else {
                    Rate::Fixed(q.factor())
                },
                &p,
                Controls::default(),
                Options::DEFAULT,
            )
            .unwrap();
            assert_eq!(path.model.rate(), rate);
            for _ in 0..64 {
                assert!(path.process(0.1).is_finite());
            }
            assert_eq!(path.model.total().capped, 0);
        }
    }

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
            assert!(
                relq < 1e-5,
                "charge at {v}: {q:e} against {qf:e} ({relq:e})"
            );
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

    /// Each block's analytic `dy/dp` (the devices' currents with their charges' companions)
    /// against central differences, at the operating point and with every control moved by
    /// +-20 mV, at a high CUTOFF with PEAK 10.
    #[test]
    fn analytic_jacobians_match_central_differences() {
        let mut panel = Panel::default();
        (panel.high_pass.cutoff, panel.high_pass.peak) = (0.8, 1.0);
        (panel.low_pass.cutoff, panel.low_pass.peak) = (0.3, 0.7);
        let o = Options::from_env().expect("options");
        let mut f = Rev1::on(
            OLD,
            192_000.0,
            None,
            &panel,
            Controls::default(),
            true,
            0.0,
            o,
        )
        .expect("model");
        let mut worst = 0.0f64;
        fn check<const P: usize, D: Devices<P>>(d: &mut D, p0: [f64; P], worst: &mut f64) {
            for delta in [-0.02, 0.0, 0.02] {
                let p: [f64; P] = std::array::from_fn(|i| p0[i] + delta);
                let (mut y, mut f) = ([0.0; P], [[0.0; P]; P]);
                d.eval(&p, &mut y, &mut f);
                let scale = f.iter().flatten().fold(0.0f64, |m, v| m.max(v.abs()));
                for j in 0..P {
                    let eps = 1e-6;
                    let (mut hi, mut lo) = (p, p);
                    hi[j] += eps;
                    lo[j] -= eps;
                    let (mut yh, mut yl, mut s) = ([0.0; P], [0.0; P], [[0.0; P]; P]);
                    d.eval(&hi, &mut yh, &mut s);
                    d.eval(&lo, &mut yl, &mut s);
                    for i in 0..P {
                        let numeric = (yh[i] - yl[i]) / (2.0 * eps);
                        assert!(numeric.is_finite() && f[i][j].is_finite());
                        // Each entry against its row's largest, and its own size.
                        let row = f[i]
                            .iter()
                            .fold(0.0f64, |m, v| m.max(v.abs()))
                            .max(1e-12 * scale);
                        let e = (numeric - f[i][j]).abs() / row;
                        *worst = worst.max(e);
                        assert!(
                            e < 2e-5,
                            "[{i},{j}] at {delta}: {:e} against {numeric:e}",
                            f[i][j]
                        );
                    }
                }
            }
        }
        check(&mut f.hpd, f.hp.p1, &mut worst);
        check(&mut f.lpd, f.lp.p1, &mut worst);
        let v = f.vca.as_mut().expect("the early VCA");
        check(&mut v.d, v.block.p1, &mut worst);
        // The low-pass joined to the KLM-307's VCA, at its operating point and with EG2's VCA
        // control low, where Q3 and Q4 leave saturation.
        for eg2_vca in [5.0, 1.0] {
            let c = Controls {
                eg2_vca,
                ..Controls::default()
            };
            let mut g =
                Rev1::on(NEW, 192_000.0, None, &panel, c, true, 0.0, o).expect("KLM-307 model");
            let k = g.klm307.as_mut().expect("the joined block");
            check(&mut k.d, k.block.p1, &mut worst);
        }
        eprintln!("largest Jacobian error, scaled by its row: {worst:e}");
    }

    /// Newton's tolerance [`TOL`] against a solve converged to 1e-12 V, on a saw at the takes'
    /// pitch at LP 7 PEAK 7 and at both PEAKs 10: the outputs agree within 3e-7 of their range
    /// (-130 dB; found 2.1e-7).
    #[test]
    fn newton_tolerance_changes_nothing_measurable() {
        for (cal, hp, lp, scale) in [OLD, NEW].into_iter().flat_map(|cal| {
            [((0.0, 0.0), (0.7, 0.7), 1.0), ((0.5, 1.0), (0.5, 1.0), 2.0)]
                .map(|(hp, lp, scale)| (cal, hp, lp, scale))
        }) {
            let mut panel = Panel::default();
            (panel.high_pass.cutoff, panel.high_pass.peak) = hp;
            (panel.low_pass.cutoff, panel.low_pass.peak) = lp;
            panel.volume = 1.0;
            let o = Options::from_env().expect("options");
            let mut a = Rev1::on(
                cal,
                192_000.0,
                None,
                &panel,
                Controls::default(),
                true,
                0.0,
                o,
            )
            .expect("model");
            let mut b = a.clone();
            b.set_tolerance(1e-12);
            let (mut worst, mut range) = (0.0f64, 0.0f64);
            for n in 0..19_200 {
                let t = n as f64 / 192_000.0;
                // A saw at the takes' pitch and level, close enough to their drive here.
                let x = scale * 0.5 * (2.0 * (t * 259.8415).fract() - 1.0);
                let (ya, yb) = (a.step(x), b.step(x));
                for k in 0..3 {
                    worst = worst.max((ya[k] - yb[k]).abs());
                    range = range.max(yb[k].abs());
                }
            }
            assert_eq!(a.total().capped + b.total().capped, 0);
            eprintln!(
                "tolerance {TOL:e} against 1e-12: {worst:e} of {range:e} ({:e})",
                worst / range
            );
            assert!(worst < 3e-7 * range, "{worst:e} of {range:e}");
        }
    }

    /// The op-amps' input stages taken as their slope: each one's `gm vd / imax` stays small
    /// (the `tanh`'s relative error is about its square over 3) at both PEAKs 10 and high CUTOFF
    /// under twice the takes' level, and its internal node far inside the clamps.
    #[test]
    fn op_amp_inputs_stay_within_their_linear_range() {
        op_amps_on(OLD, "x_vca_ic11_b#x");
        op_amps_on(NEW, "x_vca_ic5_b#x");
    }

    fn op_amps_on(cal: Calibration, vca_amp: &str) {
        let mut panel = Panel::default();
        (panel.high_pass.cutoff, panel.high_pass.peak) = (0.6, 1.0);
        (panel.low_pass.cutoff, panel.low_pass.peak) = (0.8, 1.0);
        panel.volume = 1.0;
        let o = Options::from_env().expect("options");
        let mut f = Rev1::on(
            cal,
            192_000.0,
            None,
            &panel,
            Controls::default(),
            true,
            0.0,
            o,
        )
        .expect("model");
        let card = &md::OA4558;
        let input = OpIn::new(&adapt::opamp(card));
        let amps = [
            (0, "hp_buffer", "hp_negative", "x_hp_ic8_b#x"),
            (1, "lp_buffer", "lp_negative", "x_lp_ic11_a#x"),
            (2, "0", "vca_sum", vca_amp),
        ];
        let (mut worst, mut xmax) = (0.0f64, 0.0f64);
        for n in 0..19_200 {
            let t = n as f64 / 192_000.0;
            f.step(2.0 * 0.5 * (2.0 * (t * 259.8415).fract() - 1.0));
            if n % 16 == 0 {
                let nodes: Vec<_> = (0..3).map(|b| f.nodes(b).expect("nodes")).collect();
                let v = |b: usize, name: &str| {
                    if name == "0" {
                        0.0
                    } else {
                        nodes[b].iter().find(|x| x.0 == name).expect("node").1
                    }
                };
                for &(b, plus, minus, x) in &amps {
                    worst = worst.max((input.gm * (v(b, plus) - v(b, minus)) / input.imax).abs());
                    xmax = xmax.max(v(b, x).abs());
                }
            }
        }
        assert_eq!(f.total().capped, 0);
        eprintln!(
            "largest gm vd / imax {worst:.4} (tanh error {:.1e}); internal node {xmax:.3} V",
            worst * worst / 3.0
        );
        // Found 0.032 and 1.67 V; the clamps start 1 V inside the 15 V rails.
        assert!(worst < 0.05 && xmax < 10.0, "{worst} {xmax}");
    }

    #[test]
    fn rt_fc_stage_matches_lin_reduce() {
        for cal in [OLD, NEW] {
            let mut p0 = Panel::default();
            p0.high_pass.cutoff = 0.4;
            p0.low_pass.cutoff = 0.6;
            let typed0 = cal.parts(&SECTIONS, &p0).expect("parts");
            let parts0 = Parts {
                all: &typed0,
                vca: cal.build.vca,
            };
            let stage_hp = rt::FcStage::from_parts(&parts0, Section::HighPass).expect("fc hp");
            let stage_lp = rt::FcStage::from_parts(&parts0, Section::LowPass).expect("fc lp");

            for &cut in &[0.0, 0.25, 0.5, 0.75, 1.0] {
                for &eg in &[0.0, 0.4, 1.0] {
                    for &mg in &[0.0, 0.6, 1.0] {
                        let mut p = Panel::default();
                        p.high_pass.cutoff = cut;
                        p.high_pass.eg_depth = eg;
                        p.high_pass.modulation_depth = mg;
                        p.low_pass.cutoff = 1.0 - cut;
                        p.low_pass.eg_depth = mg;
                        p.low_pass.modulation_depth = eg;
                        let typed = cal.parts(&SECTIONS, &p).expect("parts");
                        let parts = Parts {
                            all: &typed,
                            vca: cal.build.vca,
                        };
                        let ref_hp = fc(&parts, Section::HighPass, &HP_CONTROL).expect("ref hp");
                        let ref_lp = fc(&parts, Section::LowPass, &LP_CONTROL).expect("ref lp");
                        let got_hp = stage_hp.eval(cut, eg, mg).expect("got hp");
                        let got_lp = stage_lp.eval(1.0 - cut, mg, eg).expect("got lp");
                        for i in 0..3 {
                            assert!(
                                (ref_hp[i] - got_hp[i]).abs() < 1e-11,
                                "HP[{i}] mismatch: ref={} got={}",
                                ref_hp[i],
                                got_hp[i]
                            );
                            assert!(
                                (ref_lp[i] - got_lp[i]).abs() < 1e-11,
                                "LP[{i}] mismatch: ref={} got={}",
                                ref_lp[i],
                                got_lp[i]
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn rt_pot_basis_matches_lin_reduce() {
        for cal in [OLD, NEW] {
            let mut p0 = Panel::default();
            p0.high_pass.cutoff = 0.3;
            p0.high_pass.peak = 0.5;
            p0.low_pass.cutoff = 0.7;
            p0.low_pass.peak = 0.5;
            p0.volume = 0.5;
            let ctrl = Controls::default();
            let mut m = Rev1::on(cal, 96_000.0, None, &p0, ctrl, false, 0.0, Options::DEFAULT)
                .expect("rev1");
            m.enable_realtime_pots(&p0).expect("rt");

            for &hp_pk in &[0.0, 0.25, 0.5, 0.85, 1.0] {
                for &(lp_pk, vol) in &[(0.0, 0.0), (0.5, 0.3), (0.85, 0.75), (1.0, 1.0)] {
                    let mut p = p0;
                    p.high_pass.peak = hp_pk;
                    p.low_pass.peak = lp_pk;
                    p.volume = vol;
                    m.set_panel_realtime(&p).expect("rt set");

                    let r = Rev1::on(cal, 96_000.0, None, &p, ctrl, false, 0.0, Options::DEFAULT)
                        .expect("ref rev1");

                    // Compare HP matrices
                    let mut worst = 0.0_f64;
                    for i in 0..6 {
                        for j in 0..8 {
                            worst = worst.max(
                                (m.hp.ap[i][j] - r.hp.ap[i][j]).abs()
                                    / r.hp.ap[i][j].abs().max(1.0),
                            );
                        }
                        for j in 0..4 {
                            worst = worst.max(
                                (m.hp.bp[i][j] - r.hp.bp[i][j]).abs()
                                    / r.hp.bp[i][j].abs().max(1.0),
                            );
                        }
                        for j in 0..6 {
                            worst = worst.max(
                                (m.hp.k[i][j] - r.hp.k[i][j]).abs() / r.hp.k[i][j].abs().max(1.0),
                            );
                        }
                    }
                    for i in 0..2 {
                        for j in 0..8 {
                            worst = worst.max(
                                (m.hp.ao[i][j] - r.hp.ao[i][j]).abs()
                                    / r.hp.ao[i][j].abs().max(1.0),
                            );
                        }
                        for j in 0..4 {
                            worst = worst.max(
                                (m.hp.bo[i][j] - r.hp.bo[i][j]).abs()
                                    / r.hp.bo[i][j].abs().max(1.0),
                            );
                        }
                        for j in 0..6 {
                            worst = worst.max(
                                (m.hp.ko[i][j] - r.hp.ko[i][j]).abs()
                                    / r.hp.ko[i][j].abs().max(1.0),
                            );
                        }
                    }
                    assert!(
                        worst < 1e-6,
                        "HP PotBasis mismatch at hp_pk={hp_pk}: {worst:e}"
                    );

                    // Compare KLM-307 or Early LP+VCA matrices
                    if let (Some(mk), Some(rk)) = (&m.klm307, &r.klm307) {
                        Klm307Stage::check_sparsity(&mk.block);
                        let mut kworst = 0.0_f64;
                        for i in 0..10 {
                            for j in 0..12 {
                                kworst = kworst.max(
                                    (mk.block.ap[i][j] - rk.block.ap[i][j]).abs()
                                        / rk.block.ap[i][j].abs().max(1.0),
                                );
                            }
                            for j in 0..5 {
                                kworst = kworst.max(
                                    (mk.block.bp[i][j] - rk.block.bp[i][j]).abs()
                                        / rk.block.bp[i][j].abs().max(1.0),
                                );
                            }
                            for j in 0..10 {
                                kworst = kworst.max(
                                    (mk.block.k[i][j] - rk.block.k[i][j]).abs()
                                        / rk.block.k[i][j].abs().max(1.0),
                                );
                            }
                        }
                        for i in 0..3 {
                            for j in 0..12 {
                                kworst = kworst.max(
                                    (mk.block.ao[i][j] - rk.block.ao[i][j]).abs()
                                        / rk.block.ao[i][j].abs().max(1.0),
                                );
                            }
                            for j in 0..5 {
                                kworst = kworst.max(
                                    (mk.block.bo[i][j] - rk.block.bo[i][j]).abs()
                                        / rk.block.bo[i][j].abs().max(1.0),
                                );
                            }
                            for j in 0..10 {
                                kworst = kworst.max(
                                    (mk.block.ko[i][j] - rk.block.ko[i][j]).abs()
                                        / rk.block.ko[i][j].abs().max(1.0),
                                );
                            }
                        }
                        assert!(
                            kworst < 1e-6,
                            "KLM-307 PotBasis mismatch at lp_pk={lp_pk} vol={vol}: {kworst:e}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn rt_continuous_sweep_and_rate_switch_zero_caps() {
        let mut p = Panel::default();
        p.high_pass.cutoff = 0.0;
        p.high_pass.peak = 0.2;
        p.low_pass.cutoff = 0.7;
        p.low_pass.peak = 0.6;
        p.volume = 0.7;
        let mut path = Path::on(
            NEW,
            Read::SignalOut,
            48_000.0,
            Rate::Hi,
            &p,
            Controls {
                eg2_vca: 5.0,
                ..Controls::default()
            },
            Options::DEFAULT,
        )
        .expect("path");
        path.enable_realtime_pots(&p).expect("rt");

        // Sweep HP cutoff up to 1.0 with high peak (triggering 2x->4x switch) and LP cutoff/peak/volume.
        for n in 0..9600 {
            let t = n as f64 / 48_000.0;
            if n % 16 == 0 {
                let f = n as f64 / 9600.0;
                p.high_pass.cutoff = (f * 1.1).min(1.0);
                p.high_pass.peak = 0.2 + 0.7 * f;
                p.low_pass.cutoff = 1.0 - 0.8 * f;
                p.low_pass.peak = 0.1 + 0.85 * (1.0 - (2.0 * f - 1.0).abs());
                p.volume = 0.2 + 0.8 * f;
                path.set_panel_realtime(&p).expect("rt set");
            }
            let x = 0.4 * (2.0 * (t * 220.0).fract() - 1.0);
            let y = path.process(x);
            assert!(y.is_finite(), "non-finite sample at {n}: {y}");
        }
        assert_eq!(path.total().capped, 0, "capped solves: {:?}", path.total());
    }
}
