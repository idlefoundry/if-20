//! EG2's switching events as logic, coupled to the accepted contour (`eg2::RateTiming`).
//!
//! Q22 and IC23's gates switch when their inputs cross thresholds taken from the device
//! cards; the hold latch regenerates instantaneously at its folds. C43's pulse memory and
//! C42's hold charge are one-dimensional autonomous flows between events, so each has a
//! prepared time coordinate: an event's time is a difference of two table values, and a
//! node's voltage at a time is one bracketed root (counted, capped, fatal at its cap).
//! C41 and Q21 have closed forms while Q21 is off or saturated. Around the attack's start
//! and end Q21's junction charge (its Miller feedback) and IC23.e's input lag move the
//! attack gate by more than 1 mV of contour at the fastest ATTACK, so there a bounded
//! window integrates C41, Q21's base and collector and IC23.e's input together with the
//! contour (variable-step BDF2, a counted Newton per step, a cap per window). The
//! derivation and the measured effect of each simplification are in
//! `docs/realtime/eg2-hi.md`, "Events as logic".

use super::eg2::{Gates, Output, RateTiming};
use crate::adapt;
use ms20_circuit::{
    Panel, Trims,
    circuit::{self, Build},
    devices,
    part::{Kind, POT_MIN, Section},
};
use plugin_kit_circuit::dev::{BjtP, MosP};
use std::{collections::HashMap, sync::Arc};

const ROOT_CAP: usize = 100;
const NEWTON_CAP: usize = 40;
/// Window steps allowed for one window; more is an error, never a silent result.
pub const WINDOW_CAP: u32 = 5000;
/// Collector current at which Q21 starts to matter to C41 (1 mV across R184).
const I_ENTER: f64 = 10e-9;
/// A pulse's set needs it this far above its threshold (V).
const PULSE_MARGIN: f64 = 1e-3;
/// IC23.e's input clamp (its protection diode at about 100 uA through R183).
const CLAMP: f64 = -0.6;

/// One of the six edges the reference's gates make, named as the hybrid's were.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    TriggerOn,
    TriggerOff,
    HoldOn,
    HoldOff,
    AttackOn,
    AttackOff,
}

/// Work counters. `capped` must stay zero; any cap also returns an error.
#[derive(Debug, Clone, Copy, Default)]
pub struct Counters {
    pub events: u64,
    pub roots: u64,
    pub root_iterations: u64,
    pub newton_iterations: u64,
    pub windows: u64,
    pub window_steps: u64,
    pub max_window_steps: u32,
    pub contour_restarts: u64,
    pub capped: u64,
}

/// Which simplifications are taken; the default is the model. The others exist to measure
/// each simplification's effect against ngspice (docs/realtime/eg2-hi.md).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Detail {
    /// Integrate Q21, C41 and IC23.e's input around attack edges; otherwise the attack
    /// gate is a switch at Q21's DC threshold and C41's closed form.
    pub comparator_window: bool,
    /// Q21's junction and diffusion charge in the window (its Miller feedback).
    pub q21_charge: bool,
    /// IC23.e's input RC (R183, its protection resistor and input capacitance).
    pub input_lag: bool,
    /// The latch's slow passage through its folds added to an H-governed flip.
    pub latch_lag: bool,
    /// Window step control: BDF2 local-error tolerances for C41, Q21's base and collector
    /// and IC23.e's input (V).
    pub tolerance: [f64; 4],
    /// The largest attack-gate change in one window step (V).
    pub gate_step: f64,
    /// The contour is restarted when the attack gate has moved by this fraction of the
    /// attack p-channel's remaining gate drive (its current then within twice that).
    pub restart: f64,
    /// Or, over a short step, when the stale gate would move C40 by more than this (V).
    pub restart_error: f64,
    /// Q22's edge: prepared (the default), integrated at run time, or a switch at its DC
    /// threshold on the trigger.
    pub q22: Q22Edge,
    /// Q22's edge: BDF2 local-error tolerance (V).
    pub edge_tolerance: f64,
    /// Print every window step (development only).
    pub trace: bool,
}

impl Default for Detail {
    fn default() -> Self {
        Self {
            comparator_window: true,
            q21_charge: true,
            input_lag: true,
            latch_lag: true,
            tolerance: [2e-3, 2e-3, 0.2, 2e-3],
            gate_step: 1.0,
            restart: 1e-3,
            restart_error: 5e-6,
            q22: Q22Edge::Prepared,
            edge_tolerance: 3e-2,
            trace: false,
        }
    }
}

/// How Q22's switching is modelled (see `Detail::q22`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Q22Edge {
    /// At its DC threshold on the trigger: C43 and C42 switch maps there.
    Static,
    /// From prepared edges: the collector's course against the trigger's slope, integrated
    /// once per slope at preparation with Q22's and the trigger network's junction charge.
    Prepared,
    /// Integrated at run time (the prepared edges' reference).
    Integrated,
}

/// Illinois regula falsi on a bracket, counted and capped.
fn root(
    c: &mut Counters,
    lo: f64,
    hi: f64,
    mut f: impl FnMut(f64) -> f64,
    tol: f64,
) -> Result<f64, String> {
    c.roots += 1;
    let (mut a, mut b) = (lo, hi);
    let (mut fa, mut fb) = (f(a), f(b));
    if !fa.is_finite() || !fb.is_finite() || fa * fb > 0.0 {
        return Err(format!("unbracketed EG2 root on [{a}, {b}]: {fa}, {fb}"));
    }
    if fa == 0.0 {
        return Ok(a);
    }
    if fb == 0.0 {
        return Ok(b);
    }
    let mut side = 0;
    for _ in 0..ROOT_CAP {
        c.root_iterations += 1;
        let mut m = (a * fb - b * fa) / (fb - fa);
        if !m.is_finite() || m <= a.min(b) || m >= a.max(b) {
            m = 0.5 * (a + b);
        }
        let fm = f(m);
        if !fm.is_finite() {
            return Err("non-finite EG2 root".into());
        }
        if fm == 0.0 {
            return Ok(m);
        }
        if fm * fb > 0.0 {
            b = m;
            fb = fm;
            if side == -1 {
                fa *= 0.5;
            }
            side = -1;
        } else {
            a = m;
            fa = fm;
            if side == 1 {
                fb *= 0.5;
            }
            side = 1;
        }
        if (b - a).abs() <= tol {
            return Ok(if fa.abs() < fb.abs() { a } else { b });
        }
    }
    c.capped += 1;
    Err("EG2 event root stopped at its cap".into())
}

/// A junction's law, `is (e^(v/nvt) - 1)` with a series resistance.
#[derive(Debug, Clone, Copy)]
struct Junction {
    is: f64,
    nvt: f64,
    rs: f64,
}

impl Junction {
    /// Ideal law (no series resistance) and its slope.
    fn ideal(&self, v: f64) -> (f64, f64) {
        let e = libm::exp((v / self.nvt).min(700.0));
        (self.is * (e - 1.0), self.is * e / self.nvt)
    }
    /// Terminal voltage at a current above -is.
    fn drop(&self, i: f64) -> f64 {
        self.nvt * libm::log1p((i / self.is).max(-1.0 + 1e-15)) + self.rs * i
    }
    /// Current at a terminal voltage with an extra series resistance `r`, and its slope:
    /// bracketed Newton on the junction voltage, counted and capped.
    fn with_series(&self, v: f64, r: f64, c: &mut Counters) -> Result<(f64, f64), String> {
        let rt = r + self.rs;
        let (mut lo, mut hi) = if v >= 0.0 { (0.0, v) } else { (v, 0.0) };
        // Start where the resistance alone would carry the current.
        let mut vd = if v > 0.0 {
            v.min(self.nvt * libm::log1p(v / (rt * self.is)))
        } else {
            v.max(-self.nvt * 40.0)
        };
        for _ in 0..NEWTON_CAP {
            c.newton_iterations += 1;
            let (i, g) = self.ideal(vd);
            let f = vd + rt * i - v;
            if f > 0.0 {
                hi = vd;
            } else {
                lo = vd;
            }
            let step = f / (1.0 + rt * g);
            if step.abs() <= 1e-13 * (1.0 + vd.abs()) {
                let (i, g) = self.ideal(vd - step);
                return Ok((i, g / (1.0 + rt * g)));
            }
            let mut next = vd - step;
            if !next.is_finite() || next < lo || next > hi {
                next = 0.5 * (lo + hi);
            }
            if hi - lo <= 1e-15 * (1.0 + vd.abs()) {
                let (i, g) = self.ideal(next);
                return Ok((i, g / (1.0 + rt * g)));
            }
            vd = next;
        }
        c.capped += 1;
        Err("EG2 diode solve stopped at its cap".into())
    }
}

/// The part values the running model reads (plain fields: no lookups on the audio thread).
#[derive(Debug, Clone, Copy)]
struct Values {
    r176: f64,
    r181: f64,
    r182: f64,
    r183: f64,
    r184: f64,
    r200: f64,
    r191: f64,
    r192: f64,
    c41: f64,
    c43: f64,
}

#[derive(Debug, Clone)]
struct Parts {
    k: Values,
    vp: f64,
    vn: f64,
    r: HashMap<String, f64>,
    n: MosP,
    p: MosP,
    q: BjtP,
    diode: Junction,
    /// The EG2 diodes' card: zero-bias junction capacitance and transit time.
    diode_cjo: f64,
    diode_tt: f64,
    protect: Junction,
    cin: f64,
    rprot: f64,
}

impl Parts {
    fn new(panel: &Panel, trims: &Trims, build: Build) -> Result<Self, String> {
        let eg = panel.eg2;
        if [eg.hold, eg.attack, eg.decay, eg.sustain, eg.release]
            .iter()
            .any(|v| !v.is_finite() || !(0.0..=1.0).contains(v))
        {
            return Err("invalid EG2 controls".into());
        }
        let typed = circuit::parts_with(&[Section::Eg2], panel, trims, build)?;
        let mut r = HashMap::new();
        for part in &typed {
            let value = match part.kind {
                Kind::R(v) | Kind::C(v) | Kind::Ce(v) => Some(v),
                Kind::Rheostat { r, pos, .. } => Some((r * pos).max(POT_MIN)),
                _ => None,
            };
            if let Some(v) = value {
                r.insert(part.refdes.clone(), v);
            }
        }
        let model = |name: &str| -> Result<&str, String> {
            match &typed
                .iter()
                .find(|p| p.refdes == name)
                .ok_or_else(|| format!("EG2 has no {name}"))?
                .kind
            {
                Kind::Subcircuit { model, .. } | Kind::Q(model) | Kind::D(model) => Ok(model),
                _ => Err(format!("EG2 {name} is not a device")),
            }
        };
        let gate = **devices::CMOS
            .iter()
            .find(|m| m.name == model("IC23.a").unwrap_or(""))
            .ok_or("missing IC23 card")?;
        for name in ["IC23.b", "IC23.c", "IC23.d", "IC23.e", "IC23.f"] {
            if model(name)? != gate.name {
                return Err("IC23's six gates must share one card".into());
            }
        }
        let lib = adapt::circuit().library;
        let mos = |suffix: &str| -> Result<MosP, String> {
            Ok(MosP::new(
                lib.mos
                    .iter()
                    .find(|m| m.name == format!("{}_{suffix}", gate.name))
                    .ok_or("missing IC23 MOS card")?,
            ))
        };
        let bjt = model("Q21")?;
        if model("Q22")? != bjt {
            return Err("Q21 and Q22 must share one card".into());
        }
        let q = BjtP::new(
            lib.bjts
                .iter()
                .find(|m| m.name == bjt)
                .ok_or("missing Q21 card")?,
        );
        let d = **devices::DIODES
            .iter()
            .find(|d| d.name == model("D28").unwrap_or(""))
            .ok_or("missing D28 card")?;
        for name in ["D26", "D27", "D29", "D30", "D31"] {
            if model(name)? != d.name {
                return Err("EG2's diodes must share one card".into());
            }
        }
        let vt = plugin_kit_circuit::dev::vt();
        let rail = |n: &str| {
            circuit::RAILS
                .iter()
                .find(|(name, _)| *name == n)
                .map(|(_, v)| *v)
                .ok_or("missing rail")
        };
        let get = |n: &str| r.get(n).copied().ok_or_else(|| format!("EG2 has no {n}"));
        let k = Values {
            r176: get("R176")?,
            r181: get("R181")?,
            r182: get("R182")?,
            r183: get("R183")?,
            r184: get("R184")?,
            r200: get("R200")?,
            r191: get("R191")?,
            r192: get("R192")?,
            c41: get("C41")?,
            c43: get("C43")?,
        };
        Ok(Self {
            k,
            vp: rail("vp")?,
            vn: rail("vn")?,
            r,
            n: mos("N")?,
            p: mos("P")?,
            q,
            diode: Junction {
                is: d.is,
                nvt: d.n * vt,
                rs: d.rs,
            },
            diode_cjo: d.cjo,
            diode_tt: d.tt,
            // The lab's CMOS input protection card: IS 1e-14, N 1, RS 10 (models::cmos).
            protect: Junction {
                is: 1e-14,
                nvt: vt,
                rs: 10.0,
            },
            cin: gate.cin,
            rprot: gate.protection_r,
        })
    }

    fn v(&self, name: &str) -> f64 {
        self.r[name]
    }

    /// An n-channel's drain current and its slopes in vgs and vds (body junctions omitted:
    /// reverse biased in every use here).
    fn nch(&self, vgs: f64, vds: f64) -> (f64, f64, f64) {
        let mut o = [0.0; 3];
        let mut j = [0.0; 12];
        self.n.eval(&[vgs, vds, 0.0, -vds], &mut o, &mut j);
        (o[0], j[0], j[1])
    }

    fn pch(&self, vsg: f64, vsd: f64) -> (f64, f64, f64) {
        let mut o = [0.0; 3];
        let mut j = [0.0; 12];
        self.p.eval(&[vsg, vsd, 0.0, -vsd], &mut o, &mut j);
        (o[0], j[0], j[1])
    }

    /// An IC23 inverter's output `y` with gate `g` and a load `(y - vl)/rl + sink` leaving
    /// the output; also dy/dg and dy/dvl. Safeguarded Newton from `guess`.
    fn inverter(
        &self,
        g: f64,
        vl: f64,
        rl: f64,
        sink: f64,
        guess: f64,
        c: &mut Counters,
    ) -> Result<(f64, f64, f64), String> {
        let f = |y: f64| {
            let (n, gmn, gdn) = self.nch(g, y);
            let (p, gmp, gdp) = self.pch(self.vp - g, self.vp - y);
            (
                n - p + (y - vl) / rl + sink,
                gdn + gdp + 1.0 / rl,
                gmn + gmp,
            )
        };
        let (mut lo, mut hi) = (vl.min(0.0) - 1.0, vl.max(self.vp) + 1.0);
        let mut y = guess.clamp(lo, hi);
        for _ in 0..NEWTON_CAP {
            c.newton_iterations += 1;
            let (fy, dy, _) = f(y);
            let step = fy / dy;
            if step.abs() < 1e-12 {
                let next = y - step;
                let (_, dy, dg) = f(next);
                return Ok((next, -dg / dy, (1.0 / rl) / dy));
            }
            if fy > 0.0 {
                hi = y;
            } else {
                lo = y;
            }
            let mut next = y - step;
            if !next.is_finite() || next <= lo || next >= hi {
                next = 0.5 * (lo + hi);
            }
            if hi - lo < 1e-12 {
                let (_, dy, dg) = f(next);
                return Ok((next, -dg / dy, (1.0 / rl) / dy));
            }
            y = next;
        }
        c.capped += 1;
        Err("IC23 output solve stopped at its cap".into())
    }

    /// The unloaded transfer.
    fn transfer(&self, g: f64, c: &mut Counters) -> Result<f64, String> {
        Ok(self.inverter(g, 0.0, 1e15, 0.0, self.vp - g, c)?.0)
    }
}

/// Time coordinate of an autonomous flow `v' = f(v)` toward its equilibrium `eq`, on both
/// sides: `Phi(v) = -tau ln|v - eq| + psi(ln|v - eq|)`, with psi tabulated (cubic Hermite,
/// uniform in s = ln|v - eq|). The time from a to b is Phi(b) - Phi(a).
#[derive(Debug, Clone)]
struct TimeMap {
    eq: f64,
    tau: f64,
    s0: f64,
    ds: f64,
    side: [Vec<(f64, f64)>; 2],
}

impl TimeMap {
    const KNOTS: usize = 700;

    fn new(
        span: f64,
        mut rate: impl FnMut(f64, &mut Counters) -> Result<f64, String>,
        lo: f64,
        hi: f64,
        c: &mut Counters,
    ) -> Result<Self, String> {
        // The equilibrium: rate changes sign once on [lo, hi].
        let eq = {
            let mut err = None;
            let x = root(
                c,
                lo,
                hi,
                |v| {
                    rate(v, &mut Counters::default()).unwrap_or_else(|e| {
                        err = Some(e);
                        f64::NAN
                    })
                },
                1e-13,
            )?;
            if let Some(e) = err {
                return Err(e);
            }
            x
        };
        let d = 1e-6;
        let slope = (rate(eq + d, c)? - rate(eq - d, c)?) / (2.0 * d);
        if slope.is_nan() || slope >= 0.0 {
            return Err("EG2 flow is not stable at its equilibrium".into());
        }
        let tau = -1.0 / slope;
        let s0 = libm::log(1e-7);
        let s1 = libm::log(span);
        let ds = (s1 - s0) / (Self::KNOTS - 1) as f64;
        let mut side: [Vec<(f64, f64)>; 2] = [Vec::new(), Vec::new()];
        for (k, sign) in [-1.0, 1.0].iter().enumerate() {
            let mut dpsi = |s: f64, c: &mut Counters| -> Result<f64, String> {
                let u = sign * libm::exp(s);
                let f = rate(eq + u, c)?;
                if (u / f).is_nan() || u / f >= 0.0 {
                    return Err("EG2 flow reverses before its equilibrium".into());
                }
                Ok(u / f + tau)
            };
            // Three-point Gauss-Legendre per cell.
            let gl = [
                (-(0.6f64).sqrt(), 5.0 / 9.0),
                (0.0, 8.0 / 9.0),
                ((0.6f64).sqrt(), 5.0 / 9.0),
            ];
            let mut psi = 0.0;
            let mut table = Vec::with_capacity(Self::KNOTS);
            table.push((psi, dpsi(s0, c)?));
            for i in 1..Self::KNOTS {
                let a = s0 + (i - 1) as f64 * ds;
                for (x, w) in gl {
                    psi += 0.5 * ds * w * dpsi(a + 0.5 * ds * (1.0 + x), c)?;
                }
                table.push((psi, dpsi(a + ds, c)?));
            }
            side[k] = table;
        }
        Ok(Self {
            eq,
            tau,
            s0,
            ds,
            side,
        })
    }

    fn psi(&self, side: usize, s: f64) -> Result<f64, String> {
        let t = &self.side[side];
        if s <= self.s0 {
            return Ok(t[0].0 + t[0].1 * (s - self.s0));
        }
        let x = (s - self.s0) / self.ds;
        let k = x.floor() as usize;
        if k + 1 >= t.len() {
            if k + 1 == t.len() && x - k as f64 == 0.0 {
                return Ok(t[k].0);
            }
            return Err("EG2 node outside its time map".into());
        }
        let u = x - k as f64;
        let (p0, m0) = t[k];
        let (p1, m1) = t[k + 1];
        let (u2, u3) = (u * u, u * u * u);
        Ok((2.0 * u3 - 3.0 * u2 + 1.0) * p0
            + (u3 - 2.0 * u2 + u) * self.ds * m0
            + (-2.0 * u3 + 3.0 * u2) * p1
            + (u3 - u2) * self.ds * m1)
    }

    /// psi and its slope in s.
    fn psi_d(&self, side: usize, s: f64) -> Result<(f64, f64), String> {
        let t = &self.side[side];
        if s <= self.s0 {
            return Ok((t[0].0 + t[0].1 * (s - self.s0), t[0].1));
        }
        let x = (s - self.s0) / self.ds;
        let k = (x.floor() as usize).min(t.len().saturating_sub(2));
        if x > (t.len() - 1) as f64 + 1e-9 {
            return Err("EG2 node outside its time map".into());
        }
        let u = x - k as f64;
        let (p0, m0) = t[k];
        let (p1, m1) = t[k + 1];
        let (u2, u3) = (u * u, u * u * u);
        let value = (2.0 * u3 - 3.0 * u2 + 1.0) * p0
            + (u3 - 2.0 * u2 + u) * self.ds * m0
            + (-2.0 * u3 + 3.0 * u2) * p1
            + (u3 - u2) * self.ds * m1;
        let slope = ((6.0 * u2 - 6.0 * u) * p0
            + (3.0 * u2 - 4.0 * u + 1.0) * self.ds * m0
            + (-6.0 * u2 + 6.0 * u) * p1
            + (3.0 * u2 - 2.0 * u) * self.ds * m1)
            / self.ds;
        Ok((value, slope))
    }

    fn coordinate(&self, v: f64) -> (usize, f64) {
        let u = v - self.eq;
        (usize::from(u > 0.0), libm::log(u.abs().max(1e-300)))
    }

    fn phi(&self, v: f64) -> Result<f64, String> {
        let (side, s) = self.coordinate(v);
        Ok(-self.tau * s + self.psi(side, s)?)
    }

    /// The flow's rate at `v`, from the table (dPhi/dv = 1/f).
    fn rate(&self, v: f64) -> Result<f64, String> {
        let (side, s) = self.coordinate(v);
        let d = 1e-6;
        let dpsi = (self.psi(side, s + d)? - self.psi(side, s - d)?) / (2.0 * d);
        Ok((v - self.eq) / (dpsi - self.tau))
    }

    /// Time to go from `a` to `b`; `None` if the flow never reaches `b` from `a`.
    fn time(&self, a: f64, b: f64) -> Result<Option<f64>, String> {
        let (sa, _) = self.coordinate(a);
        let (sb, _) = self.coordinate(b);
        if sa != sb || (b - self.eq).abs() > (a - self.eq).abs() {
            return Ok(None);
        }
        Ok(Some((self.phi(b)? - self.phi(a)?).max(0.0)))
    }

    /// The node's value `t` after it was `a`.
    fn at(&self, a: f64, t: f64, c: &mut Counters) -> Result<f64, String> {
        if t <= 0.0 || a == self.eq {
            return Ok(a);
        }
        let (side, sa) = self.coordinate(a);
        let sign = if side == 1 { 1.0 } else { -1.0 };
        let target = -self.tau * sa + self.psi(side, sa)? + t;
        let at_floor = -self.tau * self.s0 + self.psi(side, self.s0)?;
        let s = if target >= at_floor {
            // Inside the floor, the flow is its linearisation: psi is affine there.
            let slope = self.side[side][0].1;
            (target - self.side[side][0].0 + slope * self.s0) / (slope - self.tau)
        } else {
            // Bracketed Newton on Phi(s) = target (Phi falls strictly in s).
            c.roots += 1;
            let (mut lo, mut hi) = (self.s0, sa);
            let mut s = sa;
            let mut found = None;
            for _ in 0..ROOT_CAP {
                c.root_iterations += 1;
                let (p, dp) = self.psi_d(side, s)?;
                let f = -self.tau * s + p - target;
                if f > 0.0 {
                    lo = s;
                } else {
                    hi = s;
                }
                let mut next = s - f / (dp - self.tau);
                if !next.is_finite() || next <= lo || next >= hi {
                    next = 0.5 * (lo + hi);
                }
                if (next - s).abs() < 1e-13 * (1.0 + s.abs()) || hi - lo < 1e-14 {
                    found = Some(next);
                    break;
                }
                s = next;
            }
            match found {
                Some(s) => s,
                None => {
                    c.capped += 1;
                    return Err("EG2 time map inversion stopped at its cap".into());
                }
            }
        };
        Ok(self.eq + sign * libm::exp(s))
    }
}

/// Prepared off the audio thread. Voices share these immutable tables. All live
/// capacitor, latch and contour state belongs to each envelope.
#[derive(Debug)]
struct Data {
    p: Parts,
    /// Q22 switches when the trigger crosses this voltage (collector at IC23.a's midpoint).
    trigger: f64,
    /// Q22's collector as a Thevenin source per state: off (key down), on (key up).
    collector: [(f64, f64); 2],
    /// C43's 'ac' node, per Q22 state.
    ac: [TimeMap; 2],
    /// The 'ac' voltage at which the pulse holds the latch through D29.
    ac_threshold: f64,
    /// C42's flow per (Q22 off key-down gate drive, or Q22 on) and latch state. Key-down
    /// maps at IC23.a gate voltages `KEY_DOWN_GATE`.
    hold_down: [[TimeMap; 2]; 3],
    hold_up: [TimeMap; 2],
    /// The latch's folds in C42's voltage: rising (set) and falling (reset).
    hold_rise: f64,
    hold_fall: f64,
    latch_lag: f64,
    /// The latch's slow passage through each fold: delay after the static fold crossing,
    /// against log10 of C42's rate there (V/s), for setting [0] and resetting [1].
    fold_delay: [Vec<f64>; 2],
    /// The hold and decay gates after such a flip, at the middles of `TAIL` intervals.
    tail: [Vec<[[f64; TAIL_N]; 2]>; 2],
    /// Q22's collector against its trigger voltage and base (DC, collector ascending).
    q22_transfer: Vec<(f64, f64, f64)>,
    /// The trigger network's values for Q22's edge.
    net: Net,
    /// D28's junction depletion charge (the pulse node's coupling to 'ac').
    depletion28: plugin_kit_circuit::dev::Depletion,
    /// Prepared Q22 edges per direction (0: the trigger falls, Q22 turns off; 1: it rises)
    /// at `EDGE_SLOPES`.
    edges: [Vec<EdgeTable>; 2],
    /// IC23.a's output current from C42 against C42's voltage and IC23.a's gate, at
    /// `HOLD_GRID` (bilinear).
    hold_current: Vec<f64>,
    /// The current from C43's 'ac' node into R191 and D28 with R192, and its slope,
    /// tabulated every `AC_STEP` volts from -`AC_SPAN` (cubic Hermite in the current).
    ac_current: Vec<(f64, f64)>,
    /// A reset the pulse decides: the latch and decay gates against C43's 'ac' voltage as
    /// the pulse decays through IC23.f, D29 and IC23.c (quasi-static), at points where
    /// either gate moves by at most `CHAIN_STEP`; in time order (ac falling).
    pulse_chain: Vec<(f64, f64, f64)>,
    pulse_lag: f64,
    /// VR34, C42 and R190 + R188, for C42's flow through Q22's edge.
    hold_parts: (f64, f64, f64),
    /// Gate rails fed to the contour.
    attack_high: f64,
    attack_low: f64,
    /// With Q21 off, the attack gate follows Q21's base through R182: A + B vca.
    attack_off: (f64, f64),
    /// The attack p-channel is off above this gate voltage (R180/R179's Thevenin less VTO).
    attack_off_gate: f64,
    /// Q21 enters its active region when the VCA output crosses this with the gate low.
    vca_enter: f64,
    /// DC threshold of the comparator for the switch-only simplification.
    vca_switch: f64,
    detail: Detail,
}

const KEY_DOWN_GATE: [f64; 3] = [14.5, 14.75, 15.0];
const AC_SPAN: f64 = 17.0;
/// Prepared Q22 edges: log10 of the trigger's slope (V/s), from, to, count.
const EDGE_SLOPES: (f64, f64, usize) = (3.5, 7.5, 9);
const EDGE_N: usize = 384;
/// C42's current table: H from -1 V in 0.25 V steps, IC23.a's gate from 0 V in 0.1 V steps.
const HOLD_GRID: (f64, f64, usize, f64, f64, usize) = (-1.0, 0.25, 69, 0.0, 0.1, 151);

/// Q22's collector against time from the trigger's crossing of Q22's DC threshold, for one
/// trigger slope and direction (uniform in time).
#[derive(Debug, Clone)]
struct EdgeTable {
    t0: f64,
    dt: f64,
    col: Vec<f64>,
}

impl EdgeTable {
    fn at(&self, t: f64) -> f64 {
        let x = ((t - self.t0) / self.dt).clamp(0.0, (self.col.len() - 1) as f64 - 1e-9);
        let k = x as usize;
        self.col[k] + (self.col[k + 1] - self.col[k]) * (x - k as f64)
    }
    fn end(&self) -> f64 {
        self.t0 + self.dt * (self.col.len() - 1) as f64
    }
}

/// A prepared Q22 edge laid out in time: its events and C43's and C42's values after it.
#[derive(Debug, Clone, Copy)]
struct EdgePlan {
    switch: Option<(f64, bool)>,
    pulse: Option<(f64, u8, f64)>,
    end: f64,
    ac: f64,
    hold: f64,
}
const AC_STEP: f64 = 2e-3;
/// Around a fold-governed flip the latch output snaps (from 3 us before its half-rail
/// crossing) and then relaxes toward its rail through its inputs' RC; the contour takes it
/// piecewise constant over these intervals (s, from the crossing).
const TAIL: [f64; 16] = [
    -3e-6, -2e-6, -1e-6, -0.5e-6, 0.0, 0.5e-6, 1e-6, 2e-6, 4e-6, 7e-6, 10e-6, 15e-6, 20e-6, 30e-6,
    45e-6, 70e-6,
];
const TAIL_N: usize = 15;
/// The pulse-governed reset's schedule: at most this many points, gates at most this far
/// apart (V).
const CHAIN_N: usize = 96;
const CHAIN_STEP: f64 = 0.5;

/// A fold-governed flip's gates in time: crossing time, next interval, gates, whether it
/// has started and whether C41 follows its decay gate continuously (in the window).
#[derive(Debug, Clone, Copy)]
struct Tail {
    t0: f64,
    next: usize,
    g: [[f64; TAIL_N]; 2],
    started: bool,
    continuous: bool,
}

/// A pulse-governed reset in time: its points and the next one due.
#[derive(Debug, Clone, Copy)]
struct Transition {
    n: usize,
    next: usize,
    t: [f64; CHAIN_N],
    hl: [f64; CHAIN_N],
    dg: [f64; CHAIN_N],
}

/// The trigger network around Q22 (R193 pull-up, D31 to the trigger, D27 and R187 to the
/// base, R186, R185) with the diodes' junction charge.
#[derive(Debug, Clone)]
struct Net {
    r193: f64,
    r187: f64,
    r186: f64,
    r185: f64,
    depletion: plugin_kit_circuit::dev::Depletion,
    tt: f64,
}

/// Q22's edge: [pull-up, diode node, base, collector], C43's voltage held through it.
#[derive(Debug, Clone, Copy)]
struct Edge {
    s: [f64; 4],
    s_prev: [f64; 4],
    q_prev: Option<([f64; 4], f64)>,
    h: f64,
    /// C43's voltage (collector less 'ac') and C42's, carried through the edge.
    u: f64,
    hold: f64,
    steps: u32,
    /// The pulse node held through a falling edge (D28 reverse biased), or None.
    frozen: Option<f64>,
}

/// Solve a 4 by 4 system by Gaussian elimination with partial pivoting.
fn solve4(mut m: [[f64; 4]; 4], mut rhs: [f64; 4]) -> Result<[f64; 4], String> {
    for col in 0..4 {
        let mut piv = col;
        for row in col + 1..4 {
            if m[row][col].abs() > m[piv][col].abs() {
                piv = row;
            }
        }
        m.swap(col, piv);
        rhs.swap(col, piv);
        if m[col][col] == 0.0 || !m[col][col].is_finite() {
            return Err("singular EG2 Jacobian".into());
        }
        for row in col + 1..4 {
            let f = m[row][col] / m[col][col];
            let pivot = m[col];
            for (x, p) in m[row].iter_mut().zip(pivot).skip(col) {
                *x -= f * p;
            }
            rhs[row] -= f * rhs[col];
        }
    }
    let mut dx = [0.0; 4];
    for row in (0..4).rev() {
        let mut v = rhs[row];
        for i in row + 1..4 {
            v -= m[row][i] * dx[i];
        }
        dx[row] = v / m[row][row];
    }
    if !dx.iter().all(|v| v.is_finite()) {
        return Err("non-finite EG2 Newton step".into());
    }
    Ok(dx)
}

/// A signal diode's charge, capacitance, current and conductance at `v`.
fn diode_q(d: &Data, v: f64) -> (f64, f64, f64, f64) {
    let (q, cj) = d.net.depletion.qc(v);
    let (i, g) = d.p.diode.ideal(v);
    (q + d.net.tt * i, cj + d.net.tt * g, i, g)
}

/// Q22's edge charges at a state and trigger voltage, with Q22's outputs and Jacobian.
fn edge_charges(d: &Data, e: &Edge, s: &[f64; 4], trig: f64) -> ([f64; 4], [f64; 4], [f64; 8]) {
    let (q31, ..) = diode_q(d, s[0] - trig);
    let (q27, ..) = diode_q(d, s[0] - s[1]);
    let mut o = [0.0; 4];
    let mut j = [0.0; 8];
    d.p.q.eval(&[s[2], s[2] - s[3]], &mut o, &mut j);
    let qp = d.pulse_charge(s[3] - e.u, e.frozen).0;
    (
        [q31 + q27, -q27, o[2] + o[3], -o[3] + d.p.cin * s[3] + qp],
        o,
        j,
    )
}

/// One implicit step of Q22's edge over `h` to a trigger of `trig`; `prev` is the trigger
/// at the step's start. `dc` drops the charges (an operating point).
#[allow(clippy::too_many_arguments)]
fn edge_step(
    d: &Data,
    e: &Edge,
    h: f64,
    prev: f64,
    trig: f64,
    dc: bool,
    c: &mut Counters,
) -> Result<[f64; 4], String> {
    let n = &d.net;
    let vp = d.p.vp;
    let q_now = edge_charges(d, e, &e.s, prev).0;
    let (a0, a1, a2, q_old) = match e.q_prev {
        Some((q_old, h_old)) if h_old > 0.0 && !dc => {
            let w = h / h_old;
            (
                (1.0 + 2.0 * w) / (1.0 + w),
                -(1.0 + w),
                w * w / (1.0 + w),
                q_old,
            )
        }
        _ => (1.0, -1.0, 0.0, [0.0; 4]),
    };
    let dt = if dc { 0.0 } else { a0 / h };
    let mut s = e.s;
    if let (Some((_, h_old)), false) = (e.q_prev, dc) {
        let w = h / h_old;
        for ((x, now), prev) in s.iter_mut().zip(e.s).zip(e.s_prev) {
            *x += (now - prev) * w;
        }
    }
    let vt = plugin_kit_circuit::dev::vt();
    let crit_q = vt * libm::log(vt / (std::f64::consts::SQRT_2 * 1e-14));
    let nvt = d.p.diode.nvt;
    let crit_d = nvt * libm::log(nvt / (std::f64::consts::SQRT_2 * d.p.diode.is));
    for it in 0..NEWTON_CAP {
        c.newton_iterations += 1;
        // One evaluation of each device per iteration: charges, currents and slopes.
        let (q31, c31, i31, g31) = diode_q(d, s[0] - trig);
        let (q27, c27, i27, g27) = diode_q(d, s[0] - s[1]);
        let mut o = [0.0; 4];
        let mut j = [0.0; 8];
        d.p.q.eval(&[s[2], s[2] - s[3]], &mut o, &mut j);
        let (qp, cp) = d.pulse_charge(s[3] - e.u, e.frozen);
        let q = [q31 + q27, -q27, o[2] + o[3], -o[3] + d.p.cin * s[3] + qp];
        let (ac_i, ac_g) = d.g43(s[3] - e.u);
        let rate = |i: usize| {
            if dc {
                0.0
            } else {
                (q[i] * a0 + q_now[i] * a1 + q_old[i] * a2) / h
            }
        };
        let r = [
            rate(0) + (s[0] - vp) / n.r193 + i31 + i27,
            rate(1) - i27 + (s[1] - s[2]) / n.r187,
            rate(2) + (s[2] - s[1]) / n.r187 + s[2] / n.r186 + o[1],
            rate(3) + (s[3] - vp) / n.r185 + o[0] + ac_i,
        ];
        let m = [
            [
                dt * (c31 + c27) + 1.0 / n.r193 + g31 + g27,
                -dt * c27 - g27,
                0.0,
                0.0,
            ],
            [
                -dt * c27 - g27,
                dt * c27 + g27 + 1.0 / n.r187,
                -1.0 / n.r187,
                0.0,
            ],
            [
                0.0,
                -1.0 / n.r187,
                dt * (j[4] + j[5] + j[7]) + 1.0 / n.r187 + 1.0 / n.r186 + j[2] + j[3],
                -dt * (j[5] + j[7]) - j[3],
            ],
            [
                0.0,
                0.0,
                -dt * j[7] + j[0] + j[1],
                dt * (j[7] + d.p.cin + cp) + 1.0 / n.r185 - j[1] + ac_g,
            ],
        ];
        let dx = solve4(m, r.map(|v| -v))?;
        let old = s;
        for i in 0..4 {
            s[i] += dx[i].clamp(-2.0, 2.0);
        }
        // Junction limiting as SPICE's on D31, D27 and Q22's two junctions.
        let v31 = plugin_kit_circuit::run::pnjlim(s[0] - trig, old[0] - trig, nvt, crit_d).0;
        s[0] = trig + v31;
        let v27 = plugin_kit_circuit::run::pnjlim(s[0] - s[1], old[0] - old[1], nvt, crit_d).0;
        s[1] = s[0] - v27;
        let vbe = plugin_kit_circuit::run::pnjlim(s[2], old[2], vt, crit_q).0;
        let vbc = plugin_kit_circuit::run::pnjlim(s[2] - s[3], old[2] - old[3], vt, crit_q).0;
        s[2] = vbe;
        s[3] = vbe - vbc;
        if it > 0 && dx.iter().all(|v| v.abs() < 1e-6) {
            return Ok(s);
        }
    }
    c.capped += 1;
    Err("EG2 Q22 edge Newton stopped at its cap".into())
}

/// An IC23 gate's unloaded transfer, tabulated at 1 mV (linear interpolation).
#[derive(Debug, Clone)]
struct Transfer {
    vp: f64,
    y: Vec<f64>,
}

impl Transfer {
    const N: usize = 15_000;
    fn new(p: &Parts, c: &mut Counters) -> Result<Self, String> {
        Ok(Self {
            vp: p.vp,
            y: (0..=Self::N)
                .map(|k| p.transfer(p.vp * k as f64 / Self::N as f64, c))
                .collect::<Result<_, _>>()?,
        })
    }
    fn at(&self, x: f64) -> f64 {
        let n = Self::N as f64;
        let u = (x / self.vp * n).clamp(0.0, n - 1e-9);
        let k = u as usize;
        self.y[k] + (self.y[k + 1] - self.y[k]) * (u - k as f64)
    }
}

impl Data {
    fn new(p: Parts, detail: Detail) -> Result<Self, String> {
        let mut c = Counters::default();
        let vp = p.vp;
        // --- Q22 and its trigger network, parameterised by Q22's base voltage B.
        let q22 = |b: f64, ext: f64, c: &mut Counters| -> Result<(f64, f64), String> {
            // Collector KCL: (vp - C)/R185 + ext = Ic(B, B - C).
            let f = |col: f64| {
                let mut o = [0.0; 4];
                let mut j = [0.0; 8];
                p.q.eval(&[b, b - col], &mut o, &mut j);
                (vp - col) / p.v("R185") + ext - o[0]
            };
            let col = root(c, -1.0, vp + 1.0, f, 1e-12)?;
            let mut o = [0.0; 4];
            let mut j = [0.0; 8];
            p.q.eval(&[b, b - col], &mut o, &mut j);
            Ok((col, o[1]))
        };
        let trigger_of = |b: f64, c: &mut Counters| -> Result<f64, String> {
            let (_, ib) = q22(b, 0.0, c)?;
            let i187 = b / p.v("R186") + ib;
            let dn = b + p.v("R187") * i187;
            let pull = dn + p.diode.drop(i187);
            let i31 = (vp - pull) / p.v("R193") - i187;
            Ok(pull - p.diode.drop(i31))
        };
        let b_mid = root(
            &mut c,
            0.3,
            0.9,
            |b| q22(b, 0.0, &mut Counters::default()).map_or(f64::NAN, |x| x.0 - 0.5 * vp),
            1e-12,
        )?;
        let trigger = trigger_of(b_mid, &mut c)?;
        // Key up: the idle S-trigger is 5 V (the bench and the keyboard's level).
        let b_on = root(
            &mut c,
            0.3,
            1.0,
            |b| trigger_of(b, &mut Counters::default()).map_or(f64::NAN, |t| t - 5.0),
            1e-13,
        )?;
        let (c0, _) = q22(b_on, 0.0, &mut c)?;
        let (c1, _) = q22(b_on, 20e-6, &mut c)?;
        let collector = [(vp, p.v("R185")), (c0, (c1 - c0) / 20e-6)];
        // --- C43 and the pulse: g(ac) is the current from 'ac' to ground.
        let g = |ac: f64, c: &mut Counters| -> Result<(f64, f64), String> {
            let (i, gi) = p.diode.with_series(ac, p.v("R192"), c)?;
            Ok((ac / p.v("R191") + i, 1.0 / p.v("R191") + gi))
        };
        let c43 = p.v("C43");
        // The pulse node (IC23.f's input capacitance behind D28, and D28's junction) moves
        // with 'ac' and draws its charge through C43 too.
        // ngspice's defaults for the card's unset grading: VJ 1 V, M 0.5.
        let depletion28 = plugin_kit_circuit::dev::Depletion::new(p.diode_cjo, 1.0, 0.5);
        let ac_map = |state: usize, c: &mut Counters| {
            let rt = collector[state].1;
            TimeMap::new(
                17.0,
                |ac, c| {
                    let (i, gi) = g(ac, c)?;
                    let (r191, r192) = (p.v("R191"), p.v("R192"));
                    let dp = r192 * (gi - 1.0 / r191);
                    let pulse = r192 * (i - ac / r191);
                    let cf = p.cin * dp + depletion28.qc(ac - pulse).1 * (1.0 - dp);
                    Ok(-i / (c43 * (1.0 + rt * gi) + cf))
                },
                -17.0,
                17.0,
                c,
            )
        };
        let ac = [ac_map(0, &mut c)?, ac_map(1, &mut c)?];
        // --- The latch. T is the unloaded IC23 transfer.
        let sg_mid = root(
            &mut c,
            0.0,
            vp,
            |x| {
                p.transfer(x, &mut Counters::default())
                    .map_or(f64::NAN, |y| y - 0.5 * vp)
            },
            1e-12,
        )?;
        let (r190, r188) = (p.v("R190"), p.v("R188"));
        let fd = p.transfer(0.5 * vp * r190 / (r190 + r188), &mut c)?;
        let i29 = (fd - sg_mid) / p.v("R189");
        let pinv = sg_mid - p.diode.drop(i29);
        let pulse = root(
            &mut c,
            0.0,
            vp,
            |x| {
                p.inverter(x, 0.0, 1e15, -i29, 0.5 * vp, &mut Counters::default())
                    .map_or(f64::NAN, |y| y.0 - pinv)
            },
            1e-12,
        )?;
        let ac_threshold = pulse + p.diode.drop(pulse / p.v("R192"));
        let r = r190 / r188;
        let branch = |fg: f64, c: &mut Counters| -> Result<f64, String> {
            let hl = p.transfer(p.transfer(fg, c)?, c)?;
            Ok((1.0 + r) * fg - r * hl)
        };
        // Scan for the two folds, then refine each by golden section.
        let (mut kmax, mut kmin) = (0usize, 0usize);
        let n = 3000;
        let hs: Vec<f64> = (0..=n)
            .map(|k| branch(vp * k as f64 / n as f64, &mut c))
            .collect::<Result<_, _>>()?;
        for k in 1..n {
            if hs[k] > hs[k - 1] && hs[k] >= hs[k + 1] && kmax == 0 {
                kmax = k;
            }
            if hs[k] < hs[k - 1] && hs[k] <= hs[k + 1] && kmax != 0 && kmin == 0 {
                kmin = k;
            }
        }
        if kmax == 0 || kmin == 0 {
            return Err("EG2 hold latch has no hysteresis folds".into());
        }
        let golden = |k: usize, sign: f64, c: &mut Counters| -> Result<(f64, f64), String> {
            let (mut a, mut b) = (
                vp * (k - 1) as f64 / n as f64,
                vp * (k + 1) as f64 / n as f64,
            );
            let gr = 0.5 * (5f64.sqrt() - 1.0);
            for _ in 0..80 {
                c.root_iterations += 1;
                let x1 = b - gr * (b - a);
                let x2 = a + gr * (b - a);
                if sign * branch(x1, c)? > sign * branch(x2, c)? {
                    b = x2;
                } else {
                    a = x1;
                }
            }
            Ok((0.5 * (a + b), branch(0.5 * (a + b), c)?))
        };
        let (fg_rise, hold_rise) = golden(kmax, 1.0, &mut c)?;
        let (fg_fall, hold_fall) = golden(kmin, -1.0, &mut c)?;
        // --- The transfer tabulated at 1 mV (linear interpolation) for the latch's dynamics.
        let transfer = Transfer::new(&p, &mut c)?;
        let tt = |x: f64| transfer.at(transfer.at(x));
        // The latch output on its static branch at a given C42 voltage: the unbuffered
        // inverters let it creep toward the other rail before the fold.
        let k1 = r188 / (r190 + r188);
        let hl_of = |h: f64, high: bool, c: &mut Counters| -> Result<f64, String> {
            let (lo, hi) = if high { (fg_fall, vp) } else { (0.0, fg_rise) };
            let f = |fg: f64| (1.0 + r) * fg - r * tt(fg) - h;
            if f(lo) * f(hi) > 0.0 {
                return Ok(tt(if f(lo).abs() < f(hi).abs() { lo } else { hi }));
            }
            Ok(tt(root(c, lo, hi, f, 1e-12)?))
        };
        let _ = k1;
        // --- C42: discharged by IC23.a's channels through VR34 and D30, loaded by R190 and
        // R188 to the latch output.
        let (vr34, c42) = (p.v("VR34"), p.v("C42"));
        let hold_rate = |h: f64, gate: f64, high: bool, c: &mut Counters| -> Result<f64, String> {
            let hl = hl_of(h, high, c)?;
            let channel = |hc: f64| {
                let (n, _, _) = p.nch(gate, hc);
                let (pp, _, _) = p.pch(vp - gate, vp - hc);
                n - pp
            };
            // VR34 in parallel with D30 (its series resistance kept: D30 carries milliamperes).
            let mut inner = Counters::default();
            let hc = root(
                c,
                h.min(0.0) - 1.0,
                h.max(vp) + 1.0,
                |hc| {
                    let v = h - hc;
                    match p.diode.with_series(v, 0.0, &mut inner) {
                        Ok((i, _)) => v / vr34 + i - channel(hc),
                        Err(_) => f64::NAN,
                    }
                },
                1e-13,
            )?;
            c.capped += inner.capped;
            Ok(-(channel(hc) + (h - hl) / (r190 + r188)) / c42)
        };
        let hold_map = |gate: f64, high: bool, c: &mut Counters| {
            TimeMap::new(17.0, |h, c| hold_rate(h, gate, high, c), -1.0, vp + 1.0, c)
        };
        let mut down = Vec::new();
        for gate in KEY_DOWN_GATE {
            down.push([
                hold_map(gate, false, &mut c)?,
                hold_map(gate, true, &mut c)?,
            ]);
        }
        let hold_down: [[TimeMap; 2]; 3] = down.try_into().map_err(|_| "hold maps")?;
        let gate_up = collector[1].0;
        let hold_up = [
            hold_map(gate_up, false, &mut c)?,
            hold_map(gate_up, true, &mut c)?,
        ];
        let latch_lag = (r190 * r188 / (r190 + r188) + p.rprot) * p.cin;
        let (fold_delay, tail) = Self::fold_delays(
            &p,
            &transfer,
            (fg_rise, hold_rise),
            (fg_fall, hold_fall),
            sg_mid,
            &mut c,
        )?;
        // Q22's DC transfer, collector against trigger, for edges located on the ramp.
        let mut q22_transfer = Vec::new();
        for k in 0..=800 {
            let b = 0.9 * k as f64 / 800.0;
            q22_transfer.push((q22(b, 0.0, &mut c)?.0, trigger_of(b, &mut c)?, b));
        }
        q22_transfer.sort_by(|a, b| a.0.total_cmp(&b.0));
        let ac_current = (0..=(2.0 * AC_SPAN / AC_STEP).round() as usize)
            .map(|k| g(-AC_SPAN + k as f64 * AC_STEP, &mut c))
            .collect::<Result<Vec<_>, _>>()?;
        let net = Net {
            r193: p.v("R193"),
            r187: p.v("R187"),
            r186: p.v("R186"),
            r185: p.v("R185"),
            depletion: plugin_kit_circuit::dev::Depletion::new(p.diode_cjo, 1.0, 0.5),
            tt: p.diode_tt,
        };
        // While D29 conducts, IC23.c's input follows its clamp (the diode's low impedance),
        // so the pulse-governed reset has no input-RC lag.
        let pulse_lag = 0.0;
        let hold_parts = (vr34, c42, r190 + r188);
        // --- The pulse-governed reset as a chain of quasi-static gates. C42 is taken as
        // discharged (IC23.b's output at its rail through the R190/R188 divider).
        let pulse_chain = {
            let r189 = p.v("R189");
            let fd_of = |hl: f64| transfer.at(hl * r190 / (r190 + r188));
            let mut dense = Vec::new();
            let n = 4000;
            for k in 0..=n {
                let pulse = 10.0 - 4.0 * k as f64 / n as f64;
                let mut inner = Counters::default();
                let f = |sg: f64, c: &mut Counters| -> Result<f64, String> {
                    let i29 = (fd_of(transfer.at(sg)) - sg) / r189;
                    let y = p.inverter(pulse, 0.0, 1e15, -i29, 0.5 * vp, c)?.0;
                    Ok(sg - p.diode.drop(i29) - y)
                };
                let (lo, hi) = (0.0, vp);
                let sg = if f(lo, &mut inner)? * f(hi, &mut inner)? > 0.0 {
                    hi
                } else {
                    let mut err = None;
                    let x = root(
                        &mut c,
                        lo,
                        hi,
                        |sg| {
                            f(sg, &mut inner).unwrap_or_else(|e| {
                                err = Some(e);
                                f64::NAN
                            })
                        },
                        1e-10,
                    )?;
                    if let Some(e) = err {
                        return Err(e);
                    }
                    x
                };
                c.capped += inner.capped;
                let hl = transfer.at(sg);
                let ac = pulse + p.diode.drop(pulse / p.v("R192"));
                dense.push((ac, hl, transfer.at(hl)));
            }
            // From the hold gate's first move to the decay gate's arrival at its rail.
            let first = dense
                .iter()
                .position(|x| x.1 < vp - 0.02)
                .ok_or("pulse chain never moves")?;
            let last = dense
                .iter()
                .rposition(|x| x.2 < vp - 0.02 || x.1 > 0.02)
                .ok_or("pulse chain never settles")?
                + 1;
            let mut chain = vec![dense[first.saturating_sub(1)]];
            for x in &dense[first..=last.min(dense.len() - 1)] {
                let l = chain[chain.len() - 1];
                if (x.1 - l.1).abs() >= CHAIN_STEP || (x.2 - l.2).abs() >= CHAIN_STEP {
                    chain.push(*x);
                }
            }
            chain.push(dense[last.min(dense.len() - 1)]);
            if chain.len() > CHAIN_N {
                return Err("pulse chain longer than its schedule".into());
            }
            chain
        };
        // --- The attack gate's rails with Q21's base as its R182 load.
        let attack_high = p.inverter(0.0, 0.7, p.v("R182"), 0.0, vp, &mut c)?.0;
        let attack_low = p.inverter(vp, -0.6, p.v("R182"), 0.0, 0.0, &mut c)?.0;
        // Q21 off: IC23.e's n-channel (gate at the rail) and R182 to Q21's base divider.
        let attack_off = {
            let (y0, _, slope) = p.inverter(vp, 0.0, p.v("R182"), 0.0, 0.0, &mut c)?;
            let (r181, r176, r182) = (p.v("R181"), p.v("R176"), p.v("R182"));
            let rb = 1.0 / (1.0 / r181 + 1.0 / r176 + 1.0 / r182);
            let k = 1.0 - slope * rb / r182;
            ((y0 + slope * rb * p.vn / r176) / k, slope * rb / r181 / k)
        };
        let attack_off_gate = vp * p.v("R179") / (p.v("R180") + p.v("R179")) - devices::CD4007.vto;
        // --- Q21's entry into its active region and its DC switching threshold.
        let (r181, r176, r182) = (p.v("R181"), p.v("R176"), p.v("R182"));
        let rb = 1.0 / (1.0 / r181 + 1.0 / r176 + 1.0 / r182);
        let q21 = |vb: f64, vc: f64| {
            let mut o = [0.0; 4];
            let mut j = [0.0; 8];
            p.q.eval(&[vb, vb - vc], &mut o, &mut j);
            (o[0], o[1])
        };
        let vca_for =
            |vb: f64, ib: f64, ag: f64| r181 * ((vb + rb * ib) / rb - p.vn / r176 - ag / r182);
        let vb_enter = root(&mut c, 0.0, 0.8, |vb| q21(vb, vp).0 - I_ENTER, 1e-13)?;
        let vca_enter = vca_for(vb_enter, q21(vb_enter, vp).1, attack_low);
        // The switch: C41 at DC follows the collector (no DC path through C41), so IC23.e's
        // midpoint is reached when the collector, loaded by R184 only, falls to sg_mid.
        let vb_switch = root(
            &mut c,
            0.3,
            0.9,
            |vb| {
                let ic = q21(vb, sg_mid).0;
                (vp - sg_mid) / p.v("R184") - ic
            },
            1e-13,
        )?;
        let vca_switch = vca_for(vb_switch, q21(vb_switch, sg_mid).1, attack_low);
        if c.capped != 0 {
            return Err("EG2 preparation stopped at a cap".into());
        }
        let mut d = Self {
            p,
            trigger,
            collector,
            ac,
            ac_threshold,
            hold_down,
            hold_up,
            hold_rise,
            hold_fall,
            latch_lag,
            fold_delay,
            tail,
            q22_transfer,
            net,
            depletion28,
            ac_current,
            pulse_chain,
            pulse_lag,
            hold_parts,
            edges: [Vec::new(), Vec::new()],
            hold_current: Vec::new(),
            attack_high,
            attack_low,
            attack_off,
            attack_off_gate,
            vca_enter,
            vca_switch,
            detail,
        };
        d.collector = [
            d.network_collector(0.0, &mut c)?,
            d.network_collector(5.0, &mut c)?,
        ];
        d.hold_current = d.prepare_hold_current(&mut c)?;
        d.edges = [
            d.prepare_edges(false, &mut c)?,
            d.prepare_edges(true, &mut c)?,
        ];
        if c.capped != 0 {
            return Err("EG2 preparation stopped at a cap".into());
        }
        Ok(d)
    }

    /// Q22's collector as a Thevenin source at a resting trigger level, from the trigger
    /// network's operating point (its base follows the load) at two C43 currents.
    fn network_collector(&self, trigger: f64, c: &mut Counters) -> Result<(f64, f64), String> {
        let row = self
            .q22_transfer
            .iter()
            .min_by(|a, b| (a.1 - trigger).abs().total_cmp(&(b.1 - trigger).abs()))
            .copied()
            .ok_or("empty Q22 transfer")?;
        let b = row.2;
        let col = row.0;
        let mut o = [0.0; 4];
        let mut j = [0.0; 8];
        self.p.q.eval(&[b, b - col], &mut o, &mut j);
        let i187 = b / self.net.r186 + o[1];
        let dn = b + self.net.r187 * i187;
        let solve = |ac: f64, c: &mut Counters| -> Result<(f64, f64), String> {
            // C43 held so that 'ac' stands at `ac` (u = collector - ac), iterated.
            let mut e = Edge {
                s: [dn + self.p.diode.drop(i187.max(0.0)), dn, b, col],
                s_prev: [0.0; 4],
                q_prev: None,
                h: 1.0,
                u: col - ac,
                hold: 0.0,
                steps: 0,
                frozen: None,
            };
            for _ in 0..12 {
                e.s = edge_step(self, &e, 1.0, trigger, trigger, true, c)?;
                e.u = e.s[3] - ac;
            }
            Ok((e.s[3], self.g43(ac).0))
        };
        let (c0, g0) = solve(0.0, c)?;
        let (c1, g1) = solve(if trigger > self.trigger { -14.0 } else { 14.0 }, c)?;
        let rt = -(c1 - c0) / (g1 - g0);
        Ok((c0 + rt * g0, rt))
    }

    fn prepare_hold_current(&self, c: &mut Counters) -> Result<Vec<f64>, String> {
        let (h0, dh, nh, g0, dg, ng) = HOLD_GRID;
        let mut out = Vec::with_capacity(nh * ng);
        for i in 0..nh {
            for k in 0..ng {
                out.push(self.hold_channel(h0 + i as f64 * dh, g0 + k as f64 * dg, c)?);
            }
        }
        Ok(out)
    }

    /// IC23.a's output current from C42 (bilinear in the prepared table).
    fn hold_current_at(&self, h: f64, gate: f64) -> f64 {
        let (h0, dh, nh, g0, dg, ng) = HOLD_GRID;
        let x = ((h - h0) / dh).clamp(0.0, (nh - 1) as f64 - 1e-9);
        let y = ((gate - g0) / dg).clamp(0.0, (ng - 1) as f64 - 1e-9);
        let (i, k) = (x as usize, y as usize);
        let (u, v) = (x - i as f64, y - k as f64);
        let t = &self.hold_current;
        let a = t[i * ng + k] + v * (t[i * ng + k + 1] - t[i * ng + k]);
        let b = t[(i + 1) * ng + k] + v * (t[(i + 1) * ng + k + 1] - t[(i + 1) * ng + k]);
        a + u * (b - a)
    }

    /// Integrate Q22's edge once per slope (the run-time integrator's equations, at a
    /// 1 mV local-error tolerance), C43 held at its rest value for that direction.
    fn prepare_edges(&self, rising: bool, c: &mut Counters) -> Result<Vec<EdgeTable>, String> {
        let th = self.trigger;
        let (lo, hi, n) = EDGE_SLOPES;
        let (rail_from, rail_to) = if rising { (0.0, 5.0) } else { (5.0, 0.0) };
        let sign = if rising { 1.0 } else { -1.0 };
        let mut out = Vec::new();
        for k in 0..n {
            let slope = libm::pow(10.0, lo + (hi - lo) * k as f64 / (n - 1) as f64);
            let trig = |t: f64| (th + sign * slope * t).clamp(0.0, 5.0);
            let start = -(th - rail_from).abs().min(1.6) / slope;
            // The collector before the edge and C43's voltage then (its rest: 'ac' at 0).
            let col0 = self.collector[usize::from(!rising)].0;
            let u = col0;
            let row = self
                .q22_transfer
                .iter()
                .min_by(|a, b| {
                    (a.1 - trig(start))
                        .abs()
                        .total_cmp(&(b.1 - trig(start)).abs())
                })
                .copied()
                .ok_or("empty Q22 transfer")?;
            let b = row.2;
            let mut o = [0.0; 4];
            let mut j = [0.0; 8];
            self.p.q.eval(&[b, b - col0], &mut o, &mut j);
            let i187 = b / self.net.r186 + o[1];
            let dn = b + self.net.r187 * i187;
            let mut e = Edge {
                s: [dn + self.p.diode.drop(i187), dn, b, col0],
                s_prev: [0.0; 4],
                q_prev: None,
                h: 0.01e-6,
                u,
                hold: 0.0,
                steps: 0,
                frozen: if rising { Some(0.0) } else { None },
            };
            for _ in 0..6 {
                e.s = edge_step(self, &e, 1.0, trig(start), trig(start), true, c)?;
            }
            // Integrate past the rail and the collector's settling; keep every point.
            let mut path = vec![(start, e.s[3])];
            let mut t = start;
            let (vt, rt) = self.collector[usize::from(rising)];
            let rail_at = (rail_to - th) / (sign * slope);
            loop {
                let mut h = e.h.min(0.25e-6);
                let (next, err) = loop {
                    let next = edge_step(self, &e, h, trig(t), trig(t + h), false, c)?;
                    let err = match e.q_prev {
                        Some((_, h_old)) => (0..4)
                            .map(|i| {
                                (next[i] - e.s[i] - (e.s[i] - e.s_prev[i]) * h / h_old).abs()
                                    / 3.0
                                    / 1e-3
                            })
                            .fold(0.0f64, f64::max),
                        None => 0.0,
                    };
                    if err <= 1.0 || h <= 1e-9 {
                        break (next, err);
                    }
                    h = (h * 0.5).max(1e-9);
                };
                e.q_prev = Some((edge_charges(self, &e, &e.s, trig(t)).0, h));
                e.s_prev = e.s;
                e.s = next;
                t += h;
                e.h = (h * (0.9 * libm::cbrt(1.0 / err.max(1e-6))).clamp(0.3, 3.0)).max(1e-9);
                path.push((t, e.s[3]));
                if t > rail_at + 2e-6 && (e.s[3] - e.s_prev[3]).abs() < 100.0 * h {
                    break;
                }
                if path.len() > 200_000 {
                    return Err(format!(
                        "EG2 prepared edge never settles: rising {rising}, slope {slope}, t {t}, \
                         rail at {rail_at}, state {:?}, static {}",
                        e.s,
                        vt - rt * self.g43(e.s[3] - u).0
                    ));
                }
            }
            let dt = (t - start) / (EDGE_N - 1) as f64;
            let col = (0..EDGE_N)
                .map(|i| {
                    let at = start + i as f64 * dt;
                    let k = path.partition_point(|p| p.0 < at).clamp(1, path.len() - 1);
                    let ((t0, c0), (t1, c1)) = (path[k - 1], path[k]);
                    c0 + (c1 - c0) * (at - t0) / (t1 - t0)
                })
                .collect();
            out.push(EdgeTable { t0: start, dt, col });
        }
        Ok(out)
    }

    /// log10 rates (V/s) of the fold-delay tables.
    const FOLD_RATES: (f64, f64, usize) = (-2.0, 4.0, 25);

    /// The hold latch's passage through its folds with C42 ramping at a given rate. Its
    /// two inputs lag through their RC (first gate: R190, R188 and the protection resistor
    /// into Cin; second gate: R189 and the protection resistor into Cin); both inverters
    /// are their static transfer. Integrated once at preparation (RK4).
    #[allow(clippy::type_complexity)]
    fn fold_delays(
        p: &Parts,
        transfer: &Transfer,
        rise: (f64, f64),
        fall: (f64, f64),
        sg_mid: f64,
        c: &mut Counters,
    ) -> Result<([Vec<f64>; 2], [Vec<[[f64; TAIL_N]; 2]>; 2]), String> {
        let vp = p.vp;
        let (r190, r188) = (p.v("R190"), p.v("R188"));
        let tau1 = (r190 * r188 / (r190 + r188) + p.rprot) * p.cin;
        let tau2 = (p.v("R189") + p.rprot) * p.cin;
        let (k1, k2) = (r188 / (r190 + r188), r190 / (r190 + r188));
        let t = |x: f64| transfer.at(x);
        let r = r190 / r188;
        let branch = |fg: f64| (1.0 + r) * fg - r * t(t(fg));
        let (lo, hi, steps) = Self::FOLD_RATES;
        let mut out = [Vec::new(), Vec::new()];
        let mut tails = [Vec::new(), Vec::new()];
        for (kind, ((fg_fold, fold), sign)) in [(rise, 1.0), (fall, -1.0)].into_iter().enumerate() {
            for i in 0..steps {
                let rate = libm::pow(10.0, lo + (hi - lo) * i as f64 / (steps - 1) as f64);
                // Start well before the fold, within 1 V of it.
                let t0 = -(60.0 * tau1 + 5.0 * libm::cbrt(tau1 * tau1 / rate)).min(1.0 / rate);
                let h0 = fold + sign * rate * t0;
                // Start on the static branch the latch is leaving.
                let fg0 = root(
                    c,
                    if sign > 0.0 { 0.0 } else { fg_fold },
                    if sign > 0.0 { fg_fold } else { vp },
                    |fg| branch(fg) - h0,
                    1e-12,
                )?;
                let f = |time: f64, fg: f64, sg: f64| {
                    let h = fold + sign * rate * time;
                    ((k1 * h + k2 * t(sg) - fg) / tau1, (t(fg) - sg) / tau2)
                };
                // Pass one finds the crossing; pass two records the gates around it.
                let run = |record: Option<f64>| {
                    let (mut fg, mut sg, mut time) = (fg0, t(fg0), t0);
                    let mut found: Option<f64> = None;
                    let mut tail = [[0.0; TAIL_N]; 2];
                    let mut next = 0;
                    for _ in 0..4_000_000 {
                        let near = record.is_some_and(|at| time > at + TAIL[0] - 2e-6);
                        let h = if near || found.is_some() {
                            0.02e-6
                        } else {
                            (0.02 * time.abs()).clamp(0.05e-6, 1.5e-6)
                        };
                        let (a1, b1) = f(time, fg, sg);
                        let (a2, b2) = f(time + 0.5 * h, fg + 0.5 * h * a1, sg + 0.5 * h * b1);
                        let (a3, b3) = f(time + 0.5 * h, fg + 0.5 * h * a2, sg + 0.5 * h * b2);
                        let (a4, b4) = f(time + h, fg + h * a3, sg + h * b3);
                        let sg1 = sg + h / 6.0 * (b1 + 2.0 * b2 + 2.0 * b3 + b4);
                        fg += h / 6.0 * (a1 + 2.0 * a2 + 2.0 * a3 + a4);
                        if found.is_none() && (sg - sg_mid) * (sg1 - sg_mid) <= 0.0 && sg1 != sg {
                            found = Some(time + h * (sg_mid - sg) / (sg1 - sg));
                            if record.is_none() {
                                break;
                            }
                        }
                        sg = sg1;
                        time += h;
                        if let Some(at) = record {
                            while next < TAIL_N && time - at >= 0.5 * (TAIL[next] + TAIL[next + 1])
                            {
                                tail[0][next] = t(sg);
                                tail[1][next] = t(t(sg));
                                next += 1;
                            }
                            if next == TAIL_N {
                                break;
                            }
                        }
                    }
                    (found, tail, next == TAIL_N)
                };
                let (found, ..) = run(None);
                let at = found.ok_or("EG2 latch never passes its fold")?;
                let (_, tail, complete) = run(Some(at));
                if !complete {
                    return Err("EG2 latch tail incomplete".into());
                }
                c.root_iterations += 1;
                out[kind].push(at);
                tails[kind].push(tail);
            }
        }
        Ok((out, tails))
    }

    /// The tail after a fold-governed flip at C42's rate (interpolated in log rate).
    fn tail(&self, kind: usize, rate: f64) -> [[f64; TAIL_N]; 2] {
        let (lo, hi, steps) = Self::FOLD_RATES;
        let u = ((libm::log10(rate.abs().max(1e-30)) - lo) / (hi - lo) * (steps - 1) as f64)
            .clamp(0.0, (steps - 1) as f64 - 1e-9);
        let k = u as usize;
        let w = u - k as f64;
        let (a, b) = (&self.tail[kind][k], &self.tail[kind][k + 1]);
        let mut out = [[0.0; TAIL_N]; 2];
        for g in 0..2 {
            for i in 0..TAIL_N {
                out[g][i] = a[g][i] + w * (b[g][i] - a[g][i]);
            }
        }
        out
    }

    /// The trigger voltage at which Q22's collector (DC) has the value `col`.
    fn trigger_at_collector(&self, col: f64) -> f64 {
        let t = &self.q22_transfer;
        let k = t.partition_point(|x| x.0 < col).clamp(1, t.len() - 1);
        let ((c0, v0, _), (c1, v1, _)) = (t[k - 1], t[k]);
        v0 + (v1 - v0) * (col - c0) / (c1 - c0)
    }

    /// The fold delay at C42's rate `rate` (V/s, magnitude).
    fn fold_delay(&self, kind: usize, rate: f64) -> f64 {
        let (lo, hi, steps) = Self::FOLD_RATES;
        let u = ((libm::log10(rate.abs().max(1e-30)) - lo) / (hi - lo) * (steps - 1) as f64)
            .clamp(0.0, (steps - 1) as f64 - 1e-9);
        let k = u as usize;
        let t = &self.fold_delay[kind];
        t[k] + (t[k + 1] - t[k]) * (u - k as f64)
    }

    /// The pulse node's charge drawn from 'ac' through D28 (and IC23.f's input capacitance)
    /// at `ac`: following it quasi-statically (`frozen` None), or with the pulse node held
    /// at `frozen` (D28 reverse biased on a fast fall); and its slope in `ac`.
    fn pulse_charge(&self, ac: f64, frozen: Option<f64>) -> (f64, f64) {
        let (i, gi) = self.g43(ac);
        let (r191, r192) = (self.p.k.r191, self.p.k.r192);
        match frozen {
            None => {
                let pulse = r192 * (i - ac / r191);
                let dp = r192 * (gi - 1.0 / r191);
                let (q, cj) = self.depletion28.qc(ac - pulse);
                (self.p.cin * pulse + q, self.p.cin * dp + cj * (1.0 - dp))
            }
            Some(pulse) => self.depletion28.qc(ac - pulse),
        }
    }

    /// The pulse node's voltage at `ac` (quasi-static).
    fn pulse_at(&self, ac: f64) -> f64 {
        self.p.k.r192 * (self.g43(ac).0 - ac / self.p.k.r191)
    }

    /// The 'ac' network's current and slope at `ac` (from the table).
    fn g43(&self, ac: f64) -> (f64, f64) {
        let x = ((ac + AC_SPAN) / AC_STEP).clamp(0.0, (self.ac_current.len() - 1) as f64 - 1e-9);
        let k = x as usize;
        let u = x - k as f64;
        let ((i0, g0), (i1, g1)) = (self.ac_current[k], self.ac_current[k + 1]);
        let (u2, u3) = (u * u, u * u * u);
        let i = (2.0 * u3 - 3.0 * u2 + 1.0) * i0
            + (u3 - 2.0 * u2 + u) * AC_STEP * g0
            + (-2.0 * u3 + 3.0 * u2) * i1
            + (u3 - u2) * AC_STEP * g1;
        (i, g0 + u * (g1 - g0))
    }

    /// C42's rate with IC23.a's gate at `gate` and the latch output at `hl` (Q22's edge):
    /// Newton on IC23.a's output through VR34 and D30, counted and capped.
    fn hold_flow(&self, h: f64, gate: f64, hl: f64, c: &mut Counters) -> Result<f64, String> {
        let (_, c42, load) = self.hold_parts;
        Ok(-(self.hold_channel(h, gate, c)? + (h - hl) / load) / c42)
    }

    /// IC23.a's output current from C42 through VR34 and D30 (Newton, counted, capped).
    fn hold_channel(&self, h: f64, gate: f64, c: &mut Counters) -> Result<f64, String> {
        let (vr34, _, _) = self.hold_parts;
        let p = &self.p;
        let mut hc = h;
        for _ in 0..NEWTON_CAP {
            c.newton_iterations += 1;
            let (n, _, gn) = p.nch(gate, hc);
            let (pp, _, gp) = p.pch(p.vp - gate, p.vp - hc);
            let (i30, g30) = p.diode.with_series(h - hc, 0.0, c)?;
            let f = (h - hc) / vr34 + i30 - (n - pp);
            let df = -1.0 / vr34 - g30 - (gn + gp);
            let step = f / df;
            hc -= step.clamp(-1.0, 1.0);
            if step.abs() < 1e-12 * (1.0 + hc.abs()) {
                let (n, _, _) = p.nch(gate, hc);
                let (pp, _, _) = p.pch(p.vp - gate, p.vp - hc);
                return Ok(n - pp);
            }
        }
        c.capped += 1;
        Err("EG2 hold flow solve stopped at its cap".into())
    }

    fn collector_level(&self, q22_on: bool, ac: f64, c: &mut Counters) -> Result<f64, String> {
        let (vt, rt) = self.collector[usize::from(q22_on)];
        let (i, _) = self.p.diode.with_series(ac, self.p.k.r192, c)?;
        Ok(vt - rt * (ac / self.p.k.r191 + i))
    }
}

/// C41, Q21 and IC23.e's input: x, base, collector, gate.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Mode {
    /// Q21 off: x relaxes toward the rail through R184 and R200.
    Off,
    /// Q21 saturated, the attack gate high: x decays toward the saturated collector.
    Saturated,
    /// Integrated: Q21's active region or an attack-gate transition.
    Window,
}

#[derive(Debug, Clone)]
struct Comparator {
    mode: Mode,
    /// [x, vb, vc, vg] at `t`.
    s: [f64; 4],
    t: f64,
    /// Closed-form relaxation of x: target and time constant.
    target: f64,
    tau: f64,
    ag: f64,
    pin: f64,
    /// BDF2 history: the previous charges and step.
    q_prev: Option<([f64; 4], f64)>,
    /// The previous accepted state, for the step's error estimate.
    s_prev: [f64; 4],
    h: f64,
    steps: u32,
    ag_rate: f64,
}

/// Why [`Envelope::swap_hold`] refused tables: a plain value, so that the caller (the audio
/// thread) is never handed a message to drop. (The model's own failure inside it, like any step
/// error, still formats its message where it fails.)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwapRefused {
    /// HOLD's present level could not be found.
    Hold,
    /// The latch's next flip could not be planned with the new tables.
    Latch,
}

/// Off-audio-thread prepared HOLD tables for [`Envelope::swap_hold`].
#[derive(Debug, Clone)]
pub struct PreparedHold {
    data: Arc<Data>,
    hold: f64,
}

/// The complete EG2 at HI: the accepted contour and the events.
#[derive(Debug, Clone)]
pub struct Envelope {
    d: Arc<Data>,
    contour: RateTiming,
    gates: Gates,
    gates_dirty: bool,
    pub time: f64,
    q22_on: bool,
    latch: bool,
    ac: f64,
    ac_t: f64,
    hold: f64,
    hold_t: f64,
    /// Next latch flip, its time and kind.
    pending: Option<f64>,
    /// The pending flip's C42 rate if a fold decides it (for its tail).
    pending_rate: Option<f64>,
    /// The latch output's tail after a fold-governed flip: start, next interval, gates.
    tail: Option<Tail>,
    /// Q22's edge while the trigger crosses its band (integrated at run time).
    edge: Option<Edge>,
    /// A prepared Q22 edge under way.
    edge_plan: Option<EdgePlan>,
    /// A pulse-governed reset under way, and when the next is to be laid out.
    transition: Option<Transition>,
    transition_from: Option<f64>,
    comp: Comparator,
    rest_comp: Comparator,
    dg: f64,
    pub counters: Counters,
    pub gate_events: Option<Vec<(f64, Event)>>,
    trims: Trims,
    build: Build,
    last_hold: f64,
}

impl Envelope {
    pub fn new(panel: &Panel, trims: &Trims, build: Build, rate: f64) -> Result<Self, String> {
        Self::with_detail(panel, trims, build, rate, Detail::default())
    }

    pub fn with_detail(
        panel: &Panel,
        trims: &Trims,
        build: Build,
        rate: f64,
        detail: Detail,
    ) -> Result<Self, String> {
        let d = Data::new(Parts::new(panel, trims, build)?, detail)?;
        let vp = d.p.vp;
        let contour = RateTiming::new(panel, trims, build, rate, 8)?;
        // At rest: key up, the latch set (released), C42 charged, Q21 saturated.
        let hold = d.hold_up[1].eq;
        let gates = Gates {
            attack: d.attack_high,
            decay: 0.0,
            hold: vp,
        };
        let comp = Comparator {
            mode: Mode::Window,
            s: [0.01, 0.7, 0.01, 0.01],
            t: 0.0,
            target: 0.0,
            tau: 1.0,
            ag: d.attack_high,
            pin: 0.01,
            q_prev: None,
            s_prev: [0.0; 4],
            h: 0.0,
            steps: 0,
            ag_rate: 0.0,
        };
        let mut m = Self {
            d: Arc::new(d),
            contour,
            gates,
            gates_dirty: true,
            time: 0.0,
            q22_on: true,
            latch: true,
            ac: 0.0,
            ac_t: 0.0,
            hold,
            hold_t: 0.0,
            pending: None,
            pending_rate: None,
            tail: None,
            edge: None,
            edge_plan: None,
            transition: None,
            transition_from: None,
            rest_comp: comp.clone(),
            comp,
            dg: 0.0,
            counters: Counters::default(),
            gate_events: None,
            trims: *trims,
            build,
            last_hold: panel.eg2.hold,
        };
        m.settle_comparator()?;
        m.rest_comp = m.comp.clone();
        m.plan_latch()?;
        Ok(m)
    }

    /// C42's and C43's 'ac' voltages now (development probes).
    pub fn memory_now(&mut self) -> Result<(f64, f64), String> {
        let t = self.time;
        Ok((self.hold_at(t)?, self.ac_at(t)?))
    }

    /// The gate voltages the contour last took (attack, decay, hold).
    pub fn gates(&self) -> Gates {
        self.gates
    }

    pub fn record_events(&mut self) {
        self.gate_events = Some(Vec::new());
    }

    pub fn contour_counters(&self) -> super::eg2::Counters {
        self.contour.counters()
    }

    /// Current buffered EG2 outputs (`vca`, `reverse`).
    pub fn present(&self) -> Output {
        self.contour.present()
    }

    /// Resets EG2 immediately to its settled no-key rest state (zero allocations).
    pub fn reset_to_rest(&mut self) {
        self.contour.reset_to_rest();
        self.gates = Gates {
            attack: self.rest_comp.ag,
            decay: 0.0,
            hold: self.d.p.vp,
        };
        self.gates_dirty = true;
        self.q22_on = true;
        self.latch = true;
        self.ac = 0.0;
        self.ac_t = self.time;
        self.hold = self.d.hold_up[1].eq;
        self.hold_t = self.time;
        self.pending = None;
        self.pending_rate = None;
        self.tail = None;
        self.edge = None;
        self.edge_plan = None;
        self.transition = None;
        self.transition_from = None;
        self.comp = self.rest_comp.clone();
        self.comp.t = self.time;
        self.dg = 0.0;
        let _ = self.plan_latch();
    }

    /// Applies EG2 ADSR controls without allocating (leaves HOLD untouched).
    pub fn set_adsr_panel(&mut self, panel: &Panel) -> Result<(), String> {
        self.contour.set_panel(panel, self.gates)
    }

    /// Prepares EG2 HOLD tables off the audio thread for later lock-free swap via [`Envelope::swap_hold`].
    pub fn prepare_hold(
        panel: &Panel,
        trims: &Trims,
        build: Build,
    ) -> Result<PreparedHold, String> {
        if !panel.eg2.hold.is_finite() || !(0.0..=1.0).contains(&panel.eg2.hold) {
            return Err("invalid EG2 hold control".into());
        }
        let data = Data::new(Parts::new(panel, trims, build)?, Detail::default())?;
        Ok(PreparedHold {
            data: Arc::new(data),
            hold: panel.eg2.hold,
        })
    }

    /// Swaps in HOLD tables prepared off the audio thread, returning the old tables so the caller
    /// can drop them off the audio thread. On an error the tables not in use come back too (the
    /// prepared ones if the swap never happened, the old ones if it did): nothing is dropped
    /// here, on the audio thread.
    pub fn swap_hold(
        &mut self,
        mut prepared: PreparedHold,
    ) -> Result<PreparedHold, (PreparedHold, SwapRefused)> {
        let Ok(h) = self.hold_at(self.time) else {
            return Err((prepared, SwapRefused::Hold));
        };
        self.hold = h;
        self.hold_t = self.time;
        std::mem::swap(&mut self.d, &mut prepared.data);
        std::mem::swap(&mut self.last_hold, &mut prepared.hold);
        match self.plan_latch() {
            Ok(()) => Ok(prepared),
            Err(_) => Err((prepared, SwapRefused::Latch)),
        }
    }

    /// The HOLD (0..1) the tables in use were prepared for.
    pub fn table_hold(&self) -> f64 {
        self.last_hold
    }

    /// Applies EG2 controls: ADSR updates allocate nothing; HOLD changes rebuild only `Data`.
    pub fn set_panel(&mut self, panel: &Panel) -> Result<(), String> {
        if !panel.eg2.hold.is_finite() || !(0.0..=1.0).contains(&panel.eg2.hold) {
            return Err("invalid EG2 hold control".into());
        }
        self.contour.set_panel(panel, self.gates)?;
        if (panel.eg2.hold - self.last_hold).abs() > 1e-12 {
            let h = self.hold_at(self.time)?;
            self.hold = h;
            self.hold_t = self.time;
            self.d = Arc::new(Data::new(
                Parts::new(panel, &self.trims, self.build)?,
                self.d.detail,
            )?);
            self.last_hold = panel.eg2.hold;
            self.plan_latch()?;
        }
        Ok(())
    }

    /// The prepared thresholds, for the derivation's record.
    pub fn description(&self) -> String {
        let d = &self.d;
        format!(
            "trigger {:.6} V; collector {:?}; ac threshold {:.6} V; hold rise {:.6} V, fall {:.6} V; \
             latch lag {:.3} us, pulse lag {:.3} us; attack rails {:.6}/{:.6} V; \
             Q21 active from VCA {:.6} V, DC switch at {:.6} V; fold delays {:?}",
            d.trigger,
            d.collector,
            d.ac_threshold,
            d.hold_rise,
            d.hold_fall,
            d.latch_lag * 1e6,
            d.pulse_lag * 1e6,
            d.attack_low,
            d.attack_high,
            d.vca_enter,
            d.vca_switch,
            d.fold_delay
        )
    }

    fn record(&mut self, at: f64, e: Event) {
        self.counters.events += 1;
        if let Some(log) = &mut self.gate_events {
            log.push((at, e));
        }
    }

    // ----- C43 and C42 -----

    fn ac_at(&mut self, t: f64) -> Result<f64, String> {
        let map = &self.d.ac[usize::from(self.q22_on)];
        map.at(self.ac, t - self.ac_t, &mut self.counters)
    }

    /// The key-down gate drive of IC23.a, interpolation weights over KEY_DOWN_GATE.
    fn down_weights(&mut self, t: f64) -> Result<(usize, f64), String> {
        let ac = self.ac_at(t)?;
        let gate = self.d.collector_level(false, ac, &mut self.counters)?;
        let g = gate.clamp(KEY_DOWN_GATE[0], KEY_DOWN_GATE[2]);
        let k = if g < KEY_DOWN_GATE[1] { 0 } else { 1 };
        Ok((
            k,
            (g - KEY_DOWN_GATE[k]) / (KEY_DOWN_GATE[k + 1] - KEY_DOWN_GATE[k]),
        ))
    }

    /// C42's time from its anchor to `target` (None if never), with IC23.a's gate drive
    /// taken at the predicted interval's middle when the key is down.
    fn hold_time_to(&mut self, target: f64) -> Result<Option<f64>, String> {
        let latch = usize::from(self.latch);
        if self.q22_on {
            return self.d.hold_up[latch].time(self.hold, target);
        }
        let mut mid = self.hold_t;
        let mut out = None;
        for _ in 0..2 {
            let (k, w) = self.down_weights(mid)?;
            let a = self.d.hold_down[k][latch].time(self.hold, target)?;
            let b = self.d.hold_down[k + 1][latch].time(self.hold, target)?;
            out = match (a, b) {
                (Some(a), Some(b)) => Some(a + w * (b - a)),
                _ => None,
            };
            match out {
                Some(dt) => mid = self.hold_t + 0.5 * dt,
                None => break,
            }
        }
        Ok(out)
    }

    fn hold_at(&mut self, t: f64) -> Result<f64, String> {
        let latch = usize::from(self.latch);
        let dt = t - self.hold_t;
        if self.q22_on {
            return self.d.hold_up[latch].at(self.hold, dt, &mut self.counters);
        }
        let (k, w) = self.down_weights(self.hold_t + 0.5 * dt)?;
        let a = self.d.hold_down[k][latch].at(self.hold, dt, &mut self.counters)?;
        let b = self.d.hold_down[k + 1][latch].at(self.hold, dt, &mut self.counters)?;
        Ok(a + w * (b - a))
    }

    fn reanchor(&mut self, t: f64) -> Result<(), String> {
        self.hold = self.hold_at(t)?;
        self.hold_t = t;
        self.ac = self.ac_at(t)?;
        self.ac_t = t;
        Ok(())
    }

    /// C42's rate at `h` in the present state (V/s).
    fn hold_rate(&mut self, h: f64, at: f64) -> Result<f64, String> {
        let latch = usize::from(self.latch);
        if self.q22_on {
            return self.d.hold_up[latch].rate(h);
        }
        let (k, w) = self.down_weights(at)?;
        let a = self.d.hold_down[k][latch].rate(h)?;
        let b = self.d.hold_down[k + 1][latch].rate(h)?;
        Ok(a + w * (b - a))
    }

    /// The flip's delay after C42 crosses a fold at `at`.
    fn fold_lag(&mut self, fold: f64, at: f64) -> Result<f64, String> {
        if !self.d.detail.latch_lag {
            return Ok(0.0);
        }
        let rate = self.hold_rate(fold, at)?;
        Ok(self.d.fold_delay(usize::from(self.latch), rate))
    }

    /// The next latch flip from the present anchors.
    fn plan_latch(&mut self) -> Result<(), String> {
        self.plan_flip()?;
        // A fold-governed flip's gates start 3 us before its crossing.
        if self.tail.is_none_or(|t| !t.started) {
            self.tail = match (self.pending, self.pending_rate) {
                (Some(t0), Some(rate)) if self.d.detail.latch_lag => Some(Tail {
                    t0,
                    next: 0,
                    g: self.d.tail(usize::from(self.latch), rate),
                    started: false,
                    continuous: false,
                }),
                _ => None,
            };
        }
        Ok(())
    }

    fn plan_flip(&mut self) -> Result<(), String> {
        self.pending_rate = None;
        self.transition_from = None;
        let edge = self.edge.is_some() || self.edge_plan.is_some();
        self.pending = if self.latch {
            // Reset needs the pulse released and C42 below the falling fold. While Q22's
            // edge runs, it decides the pulse's crossing.
            let pulse = if edge && self.ac > self.d.ac_threshold {
                None
            } else if self.ac > self.d.ac_threshold {
                let map = &self.d.ac[usize::from(self.q22_on)];
                map.time(self.ac, self.d.ac_threshold)?
                    .map(|dt| self.ac_t + dt + self.d.pulse_lag)
            } else {
                Some(self.ac_t)
            };
            let mut rate = None;
            let hold = if self.hold > self.d.hold_fall {
                match self.hold_time_to(self.d.hold_fall)? {
                    Some(dt) => {
                        let at = self.hold_t + dt;
                        rate = Some(self.hold_rate(self.d.hold_fall, at)?);
                        Some(at + self.fold_lag(self.d.hold_fall, at)?)
                    }
                    None => None,
                }
            } else {
                Some(self.hold_t)
            };
            match (pulse, hold) {
                (Some(a), Some(b)) => {
                    if b > a {
                        self.pending_rate = rate;
                    } else if !self.q22_on && !edge && self.ac > self.d.ac_threshold {
                        // Laid out when the gates are about to move (one table difference).
                        if let Some(&(ac, ..)) = self.d.pulse_chain.first() {
                            self.transition_from = self.d.ac[0]
                                .time(self.ac, ac)?
                                .map(|dt| self.ac_t + dt)
                                .or(Some(self.time));
                        }
                    }
                    Some(a.max(b))
                }
                _ => None,
            }
        } else if self.ac > self.d.ac_threshold + PULSE_MARGIN && !edge {
            // A pulse sets the latch only by rising through its threshold (a trigger-on
            // edge); a margin keeps a reset's own crossing from setting it again.
            Some(self.ac_t + self.d.pulse_lag)
        } else if self.ac > self.d.ac_threshold + PULSE_MARGIN {
            None
        } else if self.hold < self.d.hold_rise {
            match self.hold_time_to(self.d.hold_rise)? {
                Some(dt) => {
                    let at = self.hold_t + dt;
                    self.pending_rate = Some(self.hold_rate(self.d.hold_rise, at)?);
                    Some(at + self.fold_lag(self.d.hold_rise, at)?)
                }
                None => None,
            }
        } else {
            Some(self.hold_t)
        };
        Ok(())
    }

    /// Lay out a pulse-governed reset in time from C43's time map (no roots: each point's
    /// time is a difference of two table values).
    fn schedule_transition(&mut self) -> Result<(), String> {
        if self.transition.is_some() || !self.d.detail.latch_lag {
            return Ok(());
        }
        let map = &self.d.ac[0];
        let mut tr = Transition {
            n: 0,
            next: 0,
            t: [0.0; CHAIN_N],
            hl: [0.0; CHAIN_N],
            dg: [0.0; CHAIN_N],
        };
        for &(ac, hl, dg) in &self.d.pulse_chain {
            let at = match map.time(self.ac, ac)? {
                Some(dt) => self.ac_t + dt + self.d.pulse_lag,
                // Already passed: the gates start where they stand.
                None => self.ac_t,
            };
            tr.t[tr.n] = at.max(self.time);
            tr.hl[tr.n] = hl;
            tr.dg[tr.n] = dg;
            tr.n += 1;
        }
        self.transition = Some(tr);
        Ok(())
    }

    /// Hand the gates from the pulse schedule to a trigger edge.
    fn interrupt_transition(&mut self) {
        if self.transition.is_some_and(|tr| tr.next > 0) {
            // The window has followed the decay gate up to this time. Freeze it at
            // that voltage so ending the schedule preserves C41's charge, C41 * (x - dg).
            self.dg = self.dg_at(self.time);
            self.gates.decay = self.dg;
            self.gates_dirty = true;
            // The decay gate is now stationary, so restart the window's extrapolation.
            self.comp.q_prev = None;
            self.comp.h = 0.0;
            self.comp.ag_rate = 0.0;
        }
        self.transition = None;
    }

    /// A fold-governed flip's gates begin to move: C41 follows the decay gate in the
    /// window unless the flip is a release with the attack gate already high (no gate can
    /// move then; C41 takes the closed-form kick at the crossing).
    fn start_tail(&mut self) -> Result<(), String> {
        let continuous =
            self.d.detail.comparator_window && !(!self.latch && self.comp.mode == Mode::Saturated);
        if continuous {
            self.comparator_to(self.time)?;
            if self.comp.mode == Mode::Window && self.comp.t < self.time {
                self.catch_up()?;
            }
            self.comp.q_prev = None;
            self.comp.h = 0.0;
            self.open_window(self.time);
        }
        if let Some(t) = &mut self.tail {
            t.started = true;
            t.continuous = continuous;
        }
        Ok(())
    }

    /// The decay gate at `t`: a pulse-governed reset's schedule, or a fold-governed
    /// flip's (through its interval middles), linear in time; otherwise its held level.
    fn dg_at(&self, t: f64) -> f64 {
        if let Some(tail) = &self.tail
            && tail.continuous
            && t > tail.t0 + TAIL[0]
        {
            let mid = |i: usize| tail.t0 + 0.5 * (TAIL[i] + TAIL[i + 1]);
            if t <= mid(0) {
                let w = (t - tail.t0 - TAIL[0]) / (mid(0) - tail.t0 - TAIL[0]);
                return self.dg + w * (tail.g[1][0] - self.dg);
            }
            let k = (1..TAIL_N).find(|&i| t <= mid(i)).unwrap_or(TAIL_N);
            if k == TAIL_N {
                return tail.g[1][TAIL_N - 1];
            }
            let w = (t - mid(k - 1)) / (mid(k) - mid(k - 1));
            return tail.g[1][k - 1] + w * (tail.g[1][k] - tail.g[1][k - 1]);
        }
        if let Some(tr) = &self.transition {
            let n = tr.n;
            if t <= tr.t[0] {
                return self.dg;
            }
            if t >= tr.t[n - 1] {
                return tr.dg[n - 1];
            }
            let k = tr.t[..n].partition_point(|x| *x <= t).clamp(1, n - 1);
            let (t0, t1) = (tr.t[k - 1], tr.t[k]);
            let w = if t1 > t0 { (t - t0) / (t1 - t0) } else { 1.0 };
            return tr.dg[k - 1] + w * (tr.dg[k] - tr.dg[k - 1]);
        }
        self.dg
    }

    fn flip_latch(&mut self, at: f64) -> Result<(), String> {
        let fold_rate = self.pending_rate.take();
        self.reanchor(at)?;
        if self.latch && self.transition.is_some_and(|tr| tr.next > 0) {
            // The pulse-governed reset: its schedule carries the gates and C41's kick.
            self.latch = false;
            self.record(at, Event::HoldOff);
            return self.plan_latch();
        }
        let _ = fold_rate;
        // Is this the flip a scheduled tail is carrying?
        let ours = self.tail.is_some_and(|t| (t.t0 - at).abs() < 1e-9);
        if ours && self.tail.is_some_and(|t| !t.started) {
            self.start_tail()?;
            if let Some(t) = &mut self.tail {
                t.next = 4;
            }
        }
        let continuous = ours && self.tail.is_some_and(|t| t.continuous);
        let old_dg = self.dg_at(at);
        if !continuous {
            // Bring C41 to the flip with the old decay gate still in place. A lagging
            // window must never integrate the new gate back through the old interval.
            self.comparator_to(at)?;
            if self.comp.mode == Mode::Window && self.comp.t < at {
                self.catch_up()?;
            }
        }
        if !ours {
            self.tail = None;
        }
        self.latch = !self.latch;
        let vp = self.d.p.vp;
        let (hl, dg) = if self.latch { (vp, 0.0) } else { (0.0, vp) };
        if !ours {
            self.gates.hold = hl;
            self.gates.decay = dg;
            self.gates_dirty = true;
        }
        self.record(
            at,
            if self.latch {
                Event::HoldOn
            } else {
                Event::HoldOff
            },
        );
        if continuous {
            // C41 follows the decay gate's schedule in the window.
            return self.plan_latch();
        }
        // Move both C41 terminals together so the kick carries its stored charge.
        self.dg = dg;
        self.comp.s[0] += dg - old_dg;
        self.comp.q_prev = None;
        self.comp.h = 0.0;
        if self.d.detail.comparator_window {
            // The release kick with the attack gate already high moves no gate: C41's closed
            // form carries it (through IC23.e's input clamp, then to the collector).
            if !(self.latch && self.comp.mode == Mode::Saturated) {
                self.open_window(at);
            }
        } else {
            // Switch-only simplification: the attack gate follows the kick at once.
            let vca = self.contour.present().vca;
            if !self.latch && vca < self.d.vca_switch && self.comp.mode != Mode::Off {
                self.comp.mode = Mode::Off;
                self.comp.target = self.d.p.vp;
                self.comp.tau = (self.d.p.k.r184 + self.d.p.k.r200) * self.d.p.k.c41;
                self.gates.attack = self.d.attack_low;
                self.record(at, Event::AttackOn);
            } else if self.latch && self.comp.mode == Mode::Off {
                self.comp.mode = Mode::Saturated;
                self.comp.target = 0.0;
                self.comp.tau = self.d.p.k.r200 * self.d.p.k.c41;
                self.gates.attack = self.d.attack_high;
                self.record(at, Event::AttackOff);
            }
        }
        self.plan_latch()
    }

    fn switch_q22(&mut self, at: f64, on: bool) -> Result<(), String> {
        self.reanchor(at)?;
        self.interrupt_transition();
        if self.edge.is_some() || self.edge_plan.is_some() {
            // Q22's edge carries C43 and C42 through the switch; it hands them over when
            // it closes.
            self.q22_on = on;
            self.record(
                at,
                if on {
                    Event::TriggerOff
                } else {
                    Event::TriggerOn
                },
            );
            // A prepared edge plans the latch once, when it hands C43 and C42 back.
            return if self.edge_plan.is_some() {
                Ok(())
            } else {
                self.plan_latch()
            };
        }
        // C43's voltage u = collector - ac is continuous.
        let old = self
            .d
            .collector_level(self.q22_on, self.ac, &mut self.counters)?;
        let u = old - self.ac;
        self.q22_on = on;
        let (vt, rt) = self.d.collector[usize::from(on)];
        let (r191, r192) = (self.d.p.k.r191, self.d.p.k.r192);
        let diode = self.d.p.diode;
        let mut inner = Counters::default();
        self.ac = root(
            &mut self.counters,
            -vt.abs() - 20.0,
            vt.abs() + 20.0,
            |ac| match diode.with_series(ac, r192, &mut inner) {
                Ok((i, _)) => vt - rt * (ac / r191 + i) - ac - u,
                Err(_) => f64::NAN,
            },
            1e-13,
        )?;
        self.counters.root_iterations += inner.root_iterations;
        self.record(
            at,
            if on {
                Event::TriggerOff
            } else {
                Event::TriggerOn
            },
        );
        self.plan_latch()
    }

    // ----- The comparator -----

    fn open_window(&mut self, at: f64) {
        if self.comp.mode != Mode::Window {
            self.comp.mode = Mode::Window;
            self.comp.q_prev = None;
            self.comp.t = at;
            self.comp.h = 0.0;
            self.comp.steps = 0;
            self.counters.windows += 1;
        }
    }

    /// Advance a closed-form comparator to `t` (no-op in a window). With Q21 off, its base
    /// is its divider's Thevenin voltage (base current under 0.1 nA there) and its
    /// collector the R184/R200 divider.
    fn comparator_to(&mut self, t: f64) -> Result<(), String> {
        let vca = self.contour.present().vca;
        let p = &self.d.p;
        let c = &mut self.comp;
        if c.mode == Mode::Window || t < c.t {
            return Ok(());
        }
        let mut dt = t - c.t;
        if c.mode == Mode::Saturated && c.s[0] < CLAMP {
            // IC23.e's input diode holds its pin near -0.6 V; C41 sees R200 and R183.
            let (r200, r183) = (p.k.r200, p.k.r183);
            let target = (c.target / r200 + CLAMP / r183) / (1.0 / r200 + 1.0 / r183);
            let tau = p.k.c41 * r200 * r183 / (r200 + r183);
            let to_clamp = if target > CLAMP {
                tau * libm::log((c.s[0] - target) / (CLAMP - target))
            } else {
                f64::INFINITY
            };
            if dt < to_clamp {
                c.s[0] = target + (c.s[0] - target) * libm::exp(-dt / tau);
                dt = 0.0;
            } else {
                c.s[0] = CLAMP;
                dt -= to_clamp;
            }
        }
        let e = libm::exp(-dt / c.tau);
        c.s[0] = c.target + (c.s[0] - c.target) * e;
        c.s[3] = c.s[0];
        c.pin = c.s[0];
        c.t = t;
        if c.mode == Mode::Off {
            let (r181, r176, r182, r184, r200) = (p.k.r181, p.k.r176, p.k.r182, p.k.r184, p.k.r200);
            let rb = 1.0 / (1.0 / r181 + 1.0 / r176 + 1.0 / r182);
            c.s[1] = rb * (vca / r181 + p.vn / r176 + c.ag / r182);
            c.s[2] = (p.vp * r200 + c.s[0] * r184) / (r184 + r200);
        }
        Ok(())
    }

    /// Settle the comparator at rest (a long implicit step, then close the window). This runs
    /// only while a voice is built, off the audio thread, so a Newton cap is named here.
    fn settle_comparator(&mut self) -> Result<(), String> {
        let vca = self.contour.present().vca;
        for _ in 0..40 {
            let (s, ag, pin) = window_step(
                &self.d,
                &self.comp,
                self.dg,
                self.dg,
                &mut self.counters,
                1e-3,
                vca,
            )
            .map_err(|e| capped_message(e, 1e-3, vca, &self.comp))?;
            self.comp.s = s;
            self.comp.ag = ag;
            self.comp.pin = pin;
            self.comp.q_prev = None;
        }
        self.gates.attack = self.comp.ag;
        self.close_window_if_quiet(vca);
        if self.comp.mode == Mode::Window {
            return Err("EG2 comparator does not settle at rest".into());
        }
        Ok(())
    }

    /// Leave the window when the comparator is quiet in a closed-form regime.
    fn close_window_if_quiet(&mut self, vca: f64) {
        // C41 follows a moving decay gate only inside the window.
        if self.transition.is_some_and(|tr| tr.next > 0) || self.tail.is_some_and(|t| t.continuous)
        {
            return;
        }
        let d = &self.d;
        let c = &mut self.comp;
        let p = &d.p;
        let (r184, r200, c41) = (p.k.r184, p.k.r200, p.k.c41);
        let x = c.s[0];
        let settled_input = (c.s[3] - c.pin).abs() < 1e-3;
        // Each regime is closed only where IC23.e's output is exactly at a rail: its
        // n-channel off (gate below VTO) or its p-channel off (gate above vp - VTO).
        let vto = 1.5;
        if c.s[3] < vto - 0.1 && c.s[2] < 0.3 && x > -0.5 && settled_input {
            c.mode = Mode::Saturated;
            c.target = c.s[2];
            c.tau = r200 * c41;
        } else if c.s[3] > p.vp - vto + 0.1 && vca < d.vca_enter && x < p.vp + 0.5 && settled_input
        {
            c.mode = Mode::Off;
            c.target = p.vp;
            c.tau = (r184 + r200) * c41;
        }
    }

    /// How far the attack gate may move before the contour must take it. The gate drives
    /// IC22's attack p-channel (source near R180/R179's Thevenin) and its n-channel from
    /// C40 to the shared node (source at most the lower of C40 and the sustain wiper). A
    /// conducting channel's current moves by about twice the gate's change over its
    /// overdrive; the tolerance follows the smallest overdrive.
    fn gate_delta(&self, ag: f64) -> f64 {
        self.gate_delta_over(ag, f64::INFINITY)
    }

    /// As `gate_delta`, over a step of `h`: a stale gate moves a conducting channel's
    /// current by about 2 dag/ov of itself, and C40 by that times its rate times h.
    fn gate_delta_over(&self, ag: f64, h: f64) -> f64 {
        let present = self.contour.present();
        let source_n = present.vca.min(present.vca + present.reverse);
        let ov = [
            self.d.attack_off_gate - ag,
            ag - source_n - devices::CD4007.vto,
        ]
        .into_iter()
        .filter(|v| *v > 0.0)
        .fold(f64::INFINITY, f64::min);
        // The relaxation bounds C40's error only; where the n-channel (the decay path into
        // the sustain wiper) is the more sensitive conducting channel it does not apply.
        let (ov_p, ov_n) = (
            self.d.attack_off_gate - ag,
            ag - source_n - devices::CD4007.vto,
        );
        let p_most = ov_p > 0.0 && (ov_n <= 0.0 || ov_p <= ov_n);
        if ov.is_finite() {
            let slope = self.contour.slope().abs();
            let by_error = if slope * h > 0.0 && p_most {
                self.d.detail.restart_error * ov / (2.0 * slope * h)
            } else {
                0.0
            };
            (self.d.detail.restart * ov.max(0.05))
                .max(by_error)
                .min(self.d.detail.gate_step)
        } else {
            self.d.detail.gate_step
        }
    }

    fn step_error(&self, s: &[f64; 4], h: f64) -> f64 {
        let tol = self.d.detail.tolerance;
        match self.comp.q_prev {
            Some((_, h_old)) => {
                let w = h / h_old;
                (0..4)
                    .map(|k| {
                        let pred = self.comp.s[k] + (self.comp.s[k] - self.comp.s_prev[k]) * w;
                        (s[k] - pred).abs() / 3.0 / tol[k]
                    })
                    .fold(0.0f64, f64::max)
            }
            // Backward Euler after a discontinuity: its first small step is accepted.
            None => 0.0,
        }
    }

    /// Commit an accepted window step from comp.t over h; choose the next step.
    #[allow(clippy::too_many_arguments)]
    fn commit(
        &mut self,
        h: f64,
        s: [f64; 4],
        ag: f64,
        pin: f64,
        err: f64,
        vca: f64,
        tries: u32,
    ) -> Result<(), String> {
        const H_MIN: f64 = 0.02e-6;
        const H_MAX: f64 = 1e-3;
        let t0 = self.comp.t;
        let q_now = charges(&self.d, &self.comp.s, self.dg_at(t0)).0;
        let old_ag = self.comp.ag;
        // The attack gate's crossing of half rail is the logged event.
        let half = 0.5 * self.d.p.vp;
        if (old_ag - half) * (ag - half) < 0.0 {
            let at = t0 + h * (half - old_ag) / (ag - old_ag);
            self.record(
                at,
                if ag > half {
                    Event::AttackOff
                } else {
                    Event::AttackOn
                },
            );
        }
        self.comp.ag_rate = (ag - old_ag) / h;
        self.comp.q_prev = Some((q_now, h));
        self.comp.s_prev = self.comp.s;
        self.comp.s = s;
        self.comp.ag = ag;
        self.comp.pin = pin;
        self.comp.t = t0 + h;
        self.comp.steps += 1;
        self.counters.window_steps += 1;
        self.counters.max_window_steps = self.counters.max_window_steps.max(self.comp.steps);
        if self.comp.steps > WINDOW_CAP {
            self.counters.capped += 1;
            return Err("EG2 comparator window stopped at its cap".into());
        }
        let gate_step = self.d.detail.gate_step;
        let mut next = h * (0.9 * libm::cbrt(1.0 / err.max(1e-6))).clamp(0.3, 3.0);
        if self.comp.ag_rate.abs() > 0.0 {
            next = next.min(gate_step / self.comp.ag_rate.abs() * 1.5);
        }
        self.comp.h = next.clamp(H_MIN, H_MAX);
        self.close_window_if_quiet(vca);
        if self.d.detail.trace {
            eprintln!(
                "w t {:.7} h {:.3e} steps {} tries {} err {:.3} ag {:.5} s {:?} vca {:.5} mode {:?} restarts {}",
                self.comp.t,
                h,
                self.comp.steps,
                tries,
                err,
                ag,
                s,
                vca,
                self.comp.mode,
                self.counters.contour_restarts
            );
        }
        if self.comp.mode != Mode::Window {
            self.gates.attack = self.comp.ag;
            self.gates_dirty = true;
        }
        Ok(())
    }

    /// A quiet window may lag the contour: while its chosen step is long and the attack
    /// gate holds still, the contour runs alone and the comparator later takes one step
    /// to the present with the contour's present output.
    fn may_lag(&self) -> bool {
        const LAG_MIN: f64 = 50e-6;
        self.transition.is_none()
            && self.tail.is_none_or(|t| !t.continuous)
            && self.comp.h >= LAG_MIN
            && self.comp.ag_rate.abs() * self.comp.h < 0.25 * self.gate_delta(self.comp.ag)
    }

    fn catch_up(&mut self) -> Result<(), String> {
        let h = self.time - self.comp.t;
        if h <= 0.0 {
            return Ok(());
        }
        let vca = self.contour.present().vca;
        let (dg0, dg1) = (self.dg_at(self.comp.t), self.dg_at(self.time));
        let (s, ag, pin) = window_step(&self.d, &self.comp, dg0, dg1, &mut self.counters, h, vca)?;
        let err = self.step_error(&s, h);
        self.commit(h, s, ag, pin, err, vca, 1)?;
        if self.comp.mode == Mode::Window
            && (ag - self.gates.attack).abs() > self.gate_delta(ag.min(self.gates.attack))
        {
            self.gates.attack = ag;
            self.gates_dirty = true;
        }
        Ok(())
    }

    /// Run the window from comp.t up to `end`, stepping the contour with it. Steps are
    /// chosen by BDF2's local error (predictor against corrector, per-node tolerances) and,
    /// for the contour, by the attack gate: its middle value predicted within half the
    /// restart criterion and at most `gate_step` volts per step.
    fn run_window(&mut self, end: f64) -> Result<(), String> {
        const H_MIN: f64 = 0.02e-6;
        let gate_step = self.d.detail.gate_step;
        while self.comp.mode == Mode::Window && self.comp.t < end - 1e-15 {
            let left = end - self.comp.t;
            let mut h = if self.comp.h == 0.0 {
                0.05e-6
            } else {
                self.comp.h
            };
            h = h.min(left);
            let saved = self.contour.clone();
            let mut tries = 0;
            loop {
                tries += 1;
                if tries > 40 {
                    self.counters.capped += 1;
                    return Err("EG2 window step size search stopped at its cap".into());
                }
                // The contour over [t0, t0+h] with the attack gate's predicted middle.
                let ag_pred = (self.comp.ag + 0.5 * h * self.comp.ag_rate).clamp(-0.9, 15.9);
                let mut g = self.gates;
                g.attack = ag_pred;
                let restart = self.gates_dirty
                    || (g.attack - self.gates.attack).abs()
                        > self.gate_delta_over(g.attack.min(self.gates.attack), h);
                let out = self.contour.step(g, h, restart)?;
                if restart {
                    self.counters.contour_restarts += 1;
                }
                let (dg0, dg1) = (self.dg_at(self.comp.t), self.dg_at(self.comp.t + h));
                // Newton's cap is a rejected step, as a large error is: the step is cut until
                // H_MIN (a voice once stopped here for good when its released contour moved
                // too far for one step).
                let (s, ag, pin) = match window_try(
                    &self.d,
                    &self.comp,
                    dg0,
                    dg1,
                    &mut self.counters,
                    h,
                    out.vca,
                ) {
                    Ok(r) => r,
                    Err(e) if e.is_empty() && h > H_MIN => {
                        self.contour = saved.clone();
                        h = (h * 0.25).max(H_MIN);
                        continue;
                    }
                    Err(e) => return Err(e),
                };
                let err = self.step_error(&s, h);
                let mid = 0.5 * (self.comp.ag + ag);
                let coupled = (mid - ag_pred).abs() < 0.5 * self.gate_delta_over(mid, h)
                    && (ag - self.comp.ag).abs() < gate_step;
                if (err <= 1.0 && coupled) || h <= H_MIN {
                    if restart {
                        self.gates = g;
                        self.gates_dirty = false;
                    }
                    self.commit(h, s, ag, pin, err, out.vca, tries)?;
                    break;
                }
                self.contour = saved.clone();
                h *= if err > 1.0 {
                    (0.9 * libm::cbrt(1.0 / err)).clamp(0.2, 0.7)
                } else {
                    0.5
                };
                h = h.max(H_MIN);
            }
        }
        Ok(())
    }

    /// Advance the contour (and a closed-form comparator) over a constant-gate stretch.
    fn contour_to(&mut self, end: f64) -> Result<(), String> {
        let dt = end - self.time;
        if dt > 0.0 {
            if self.comp.mode == Mode::Off {
                // The attack gate's low level follows Q21's base; the contour takes it at
                // its next prediction (no restart).
                let (a, b) = self.d.attack_off;
                self.comp.ag = a + b * self.contour.present().vca;
                self.gates.attack = self.comp.ag;
            }
            let restart = self.gates_dirty;
            let out = self.contour.step(self.gates, dt, restart)?;
            if restart {
                self.counters.contour_restarts += 1;
                self.gates_dirty = false;
            }
            // C41's closed form is evaluated only where something reads it (a kick, a window,
            // a schedule's start): here when Q21 enters its active region.
            if self.comp.mode == Mode::Off && out.vca >= self.d.vca_enter {
                self.comparator_to(end)?;
                if self.d.detail.comparator_window {
                    self.open_window(end);
                    self.comp.ag_rate = 0.0;
                    self.comp.h = 1e-6;
                } else if out.vca >= self.d.vca_switch {
                    // Switch-only simplification: the gate flips at the DC threshold.
                    self.comp.mode = Mode::Saturated;
                    self.comp.s[0] = 0.0;
                    self.gates.attack = self.d.attack_high;
                    self.gates_dirty = true;
                    self.record(end, Event::AttackOff);
                }
            }
        }
        Ok(())
    }

    fn advance_to(&mut self, end: f64) -> Result<(), String> {
        // Every pass moves time, a window, a schedule or the latch on; a stall is an error.
        let mut passes = 0u32;
        while self.time < end {
            passes += 1;
            if passes > 100_000 {
                self.counters.capped += 1;
                return Err(format!(
                    "EG2 stalled at {}: pending {:?}, tail {:?}, transition {:?}, window {:?} at {}",
                    self.time,
                    self.pending,
                    self.tail.map(|t| (t.t0, t.next)),
                    self.transition.map(|t| (t.next, t.n)),
                    self.comp.mode,
                    self.comp.t
                ));
            }
            let next = self.pending.unwrap_or(f64::INFINITY);
            let tail_edge = self.tail.map_or(f64::INFINITY, |t| t.t0 + TAIL[t.next]);
            let chain_edge = self
                .transition
                .map_or(self.transition_from.unwrap_or(f64::INFINITY), |tr| {
                    tr.t[tr.next]
                });
            let plan_edge = self.edge_plan.map_or(f64::INFINITY, |p| {
                p.switch
                    .map_or(f64::INFINITY, |s| s.0)
                    .min(p.pulse.map_or(f64::INFINITY, |s| s.0))
                    .min(p.end)
            });
            let to = end
                .min(next.max(self.time))
                .min(tail_edge.max(self.time))
                .min(chain_edge.max(self.time))
                .min(plan_edge.max(self.time));
            if self.comp.mode == Mode::Window && self.may_lag() {
                self.contour_to(to)?;
                self.time = to;
                if self.time - self.comp.t >= self.comp.h {
                    self.catch_up()?;
                }
            } else if self.comp.mode == Mode::Window {
                if self.comp.t < self.time {
                    self.catch_up()?;
                }
                if self.comp.mode != Mode::Window {
                    continue;
                }
                self.run_window(to)?;
                self.time = self.comp.t.min(to).max(self.time);
                if self.comp.mode != Mode::Window && self.time < to {
                    continue;
                }
                self.time = to;
            } else {
                // Constant gates: one contour stretch per host sample at most.
                self.contour_to(to)?;
                self.time = to;
            }
            while let Some(tail) = self.tail
                && self.time >= tail.t0 + TAIL[tail.next]
            {
                let i = tail.next;
                if !tail.started {
                    self.start_tail()?;
                }
                if i < TAIL_N {
                    self.gates.hold = tail.g[0][i];
                    self.gates.decay = tail.g[1][i];
                    if let Some(t) = &mut self.tail {
                        t.next = i + 1;
                    }
                } else {
                    let vp = self.d.p.vp;
                    self.gates.hold = if self.latch { vp } else { 0.0 };
                    self.gates.decay = if self.latch { 0.0 } else { vp };
                    if tail.continuous {
                        self.dg = self.dg_at(self.time);
                    }
                    self.tail = None;
                }
                self.gates_dirty = true;
            }
            if self.transition.is_none() && self.transition_from.is_some_and(|t| t <= self.time) {
                self.transition_from = None;
                if self.latch && !self.q22_on && self.edge_plan.is_none() && self.edge.is_none() {
                    self.schedule_transition()?;
                }
            }
            while let Some(mut tr) = self.transition
                && self.time >= tr.t[tr.next]
            {
                let k = tr.next;
                if k == 0 {
                    // The decay gate starts to move: C41 follows it in the window.
                    self.comparator_to(self.time)?;
                    if self.comp.mode == Mode::Window && self.comp.t < self.time {
                        self.catch_up()?;
                    }
                    self.comp.q_prev = None;
                    self.comp.h = 0.0;
                    self.open_window(self.time);
                }
                if k + 1 < tr.n {
                    // The contour takes each interval's middle.
                    self.gates.hold = 0.5 * (tr.hl[k] + tr.hl[k + 1]);
                    self.gates.decay = 0.5 * (tr.dg[k] + tr.dg[k + 1]);
                    tr.next += 1;
                    self.transition = Some(tr);
                } else {
                    let vp = self.d.p.vp;
                    self.gates.hold = if self.latch { vp } else { 0.0 };
                    self.gates.decay = if self.latch { 0.0 } else { vp };
                    self.dg = tr.dg[k];
                    self.transition = None;
                }
                self.gates_dirty = true;
            }
            self.run_edge_plan()?;
            if self.pending.is_some_and(|p| p <= self.time) {
                self.flip_latch(self.time)?;
            }
        }
        Ok(())
    }

    /// The prepared edge's due events, in order, at the present time.
    fn run_edge_plan(&mut self) -> Result<(), String> {
        while let Some(mut plan) = self.edge_plan {
            let now = self.time;
            let due = |t: f64| t <= now + 1e-15;
            if let Some((at, on)) = plan.switch
                && due(at)
                && plan.pulse.is_none_or(|p| p.0 >= at)
            {
                plan.switch = None;
                self.edge_plan = Some(plan);
                self.switch_q22(now, on)?;
                continue;
            }
            if let Some((at, kind, hold)) = plan.pulse
                && due(at)
            {
                plan.pulse = None;
                self.edge_plan = Some(plan);
                if (kind == 2 && !self.latch)
                    || (kind == 3 && self.latch && hold <= self.d.hold_fall)
                {
                    self.pending_rate = None;
                    self.flip_latch(now)?;
                }
                continue;
            }
            if plan.switch.is_none() && plan.pulse.is_none() && due(plan.end) {
                // Hand C43 and C42 back to their maps.
                self.ac = plan.ac;
                self.ac_t = plan.end;
                self.hold = plan.hold;
                self.hold_t = plan.end;
                self.edge_plan = None;
                self.plan_latch()?;
                continue;
            }
            break;
        }
        Ok(())
    }

    /// Lay out a prepared Q22 edge: the trigger crosses Q22's threshold at `t_th` with
    /// slope `slope` (V/s, signed). The collector's course is the prepared tables'
    /// (interpolated in log slope); C43 and C42 are marched along it (64 points).
    fn plan_edge(&mut self, t_th: f64, slope: f64) -> Result<(), String> {
        if let Some(old) = self.edge_plan.take() {
            // A new edge before the last settled: the last hands over at once.
            if let Some((_, on)) = old.switch {
                self.switch_q22(self.time, on)?;
            }
            self.ac = old.ac;
            self.ac_t = self.time;
            self.hold = old.hold;
            self.hold_t = self.time;
        }
        let rising = slope > 0.0;
        let (lo, hi, n) = EDGE_SLOPES;
        let x = ((libm::log10(slope.abs()) - lo) / (hi - lo) * (n - 1) as f64)
            .clamp(0.0, (n - 1) as f64 - 1e-9);
        let (k, w) = (x as usize, x - (x as usize) as f64);
        let (t0, t1) = {
            let (a, b) = (
                &self.d.edges[usize::from(rising)][k],
                &self.d.edges[usize::from(rising)][k + 1],
            );
            (a.t0.min(b.t0), a.end().max(b.end()))
        };
        // C43 and C42 from where they stand when the edge begins (or now, if later).
        let begin = (t_th + t0).max(self.time);
        let mut ac = self.ac_at(begin)?;
        let mut hold = self.hold_at(begin)?;
        let d = &self.d;
        let (a, b) = (
            &d.edges[usize::from(rising)][k],
            &d.edges[usize::from(rising)][k + 1],
        );
        let col = |t: f64| a.at(t) + w * (b.at(t) - a.at(t));
        // C43's own voltage: the resting collector less 'ac' before the edge moves it.
        let mut cc = Counters::default();
        let mut u = d.collector_level(!rising, ac, &mut cc)? - ac;
        let frozen = if rising { Some(d.pulse_at(ac)) } else { None };
        let hl = if self.latch { d.p.vp } else { 0.0 };
        let (_, c42, load) = d.hold_parts;
        let c43 = d.p.k.c43;
        let half = 0.5 * d.p.vp;
        let thr = d.ac_threshold;
        let mut plan = EdgePlan {
            switch: None,
            pulse: None,
            end: t_th + t1,
            ac,
            hold,
        };
        const M: usize = 16;
        let first = begin - t_th;
        let dt = (t1 - first) / M as f64;
        let mut c_prev = col(first);
        for i in 0..M {
            let (ta, tb) = (first + i as f64 * dt, first + (i + 1) as f64 * dt);
            let (ca, cb) = (c_prev, col(tb));
            // Midpoint: C43 carries the 'ac' network's current, C42 IC23.a's output.
            let cm = 0.5 * (ca + cb);
            let u_mid = u + 0.5 * dt * d.g43(ca - u).0 / c43;
            let h_mid = hold - 0.5 * dt * (d.hold_current_at(hold, ca) + (hold - hl) / load) / c42;
            let mut du = dt * d.g43(cm - u_mid).0 / c43;
            du +=
                (d.pulse_charge(cb - (u + du), frozen).0 - d.pulse_charge(ca - u, frozen).0) / c43;
            u += du;
            hold -= dt * (d.hold_current_at(h_mid, cm) + (h_mid - hl) / load) / c42;
            if plan.switch.is_none() && (ca - half) * (cb - half) < 0.0 {
                let f = (half - ca) / (cb - ca);
                plan.switch = Some((t_th + ta + f * dt, cb < half));
            }
            let (aa, ab) = (ca - (u - du), cb - u);
            if plan.pulse.is_none() && (aa - thr) * (ab - thr) < 0.0 {
                let f = (thr - aa) / (ab - aa);
                plan.pulse = Some((
                    t_th + ta + f * dt + d.pulse_lag,
                    2 + u8::from(ab < thr),
                    hold,
                ));
            }
            c_prev = cb;
        }
        // The prepared course settles at the collector's level for C43's resting load; the
        // hand-over takes the static level for this 'ac' instead (C43's voltage carried).
        let new_on = c_prev < half;
        let (vt, rt) = d.collector[usize::from(new_on)];
        ac = root(
            &mut cc,
            -AC_SPAN,
            AC_SPAN,
            |ac| vt - rt * d.g43(ac).0 - ac - u,
            1e-12,
        )?;
        self.counters.roots += cc.roots;
        self.counters.root_iterations += cc.root_iterations;
        self.counters.newton_iterations += cc.newton_iterations;
        if cc.capped > 0 {
            self.counters.capped += cc.capped;
            return Err("EG2 edge hand-over stopped at a cap".into());
        }
        plan.ac = ac;
        plan.hold = hold;
        if self.d.detail.trace {
            eprintln!(
                "plan t_th {t_th:.9} begin {begin:.9} end {:.9} u0 {} u_end {u} col_end {c_prev} ac_end {ac} switch {:?} pulse {:?}",
                plan.end,
                col(begin - t_th) - self.ac_at(begin).unwrap_or(f64::NAN),
                plan.switch,
                plan.pulse
            );
        }
        if plan.switch.is_none() && (c_prev < half) != self.q22_on {
            plan.switch = Some((t_th, c_prev < half));
        }
        // The edge now decides the pulse: a reset scheduled from the slow decay is void.
        self.interrupt_transition();
        self.edge_plan = Some(plan);
        // The pulse is the edge's now: a reset waiting on it is void until it hands over.
        if self.latch && self.pending_rate.is_none() {
            self.pending = None;
        }
        Ok(())
    }

    /// Q22's edge over this interval: the trigger moves linearly from `from` to `to`. The
    /// collector's crossing of IC23.a's midpoint is the trigger event (and switches the
    /// collector's static model); C43 carries the collector's move to the pulse, whose
    /// threshold crossing sets or resets the latch. The contour is not touched here.
    fn trigger_edge(&mut self, from: f64, to: f64, seconds: f64) -> Result<(), String> {
        const BAND: f64 = 1.5;
        const H_MIN: f64 = 5e-9;
        const H_MAX: f64 = 2e-6;
        let tol = self.d.detail.edge_tolerance;
        let th = self.d.trigger;
        let inside = |v: f64| (v - th).abs() < BAND;
        let mut start = self.time;
        let (mut from, mut seconds) = (from, seconds);
        if self.edge.is_none() {
            if !(inside(from) || inside(to) || (from - th) * (to - th) < 0.0) {
                return Ok(());
            }
            // Open where the trigger enters the band, at its operating point there.
            if !inside(from) {
                let edge = if from < th { th - BAND } else { th + BAND };
                let f = (edge - from) / (to - from);
                start += f * seconds;
                seconds *= 1.0 - f;
                from = edge;
            }
            let t = &self.d.q22_transfer;
            let k = t
                .iter()
                .enumerate()
                .min_by(|a, b| (a.1.1 - from).abs().total_cmp(&(b.1.1 - from).abs()))
                .map(|(k, _)| k)
                .ok_or("empty Q22 transfer")?;
            let b = t[k].2;
            let ac = self.ac_at(start)?;
            let col = self
                .d
                .collector_level(self.q22_on, ac, &mut self.counters)?;
            let p = &self.d.p;
            let mut o = [0.0; 4];
            let mut j = [0.0; 8];
            p.q.eval(&[b, b - col], &mut o, &mut j);
            let i187 = b / self.d.net.r186 + o[1];
            let dn = b + self.d.net.r187 * i187;
            let mut e = Edge {
                s: [dn + p.diode.drop(i187), dn, b, col],
                s_prev: [0.0; 4],
                q_prev: None,
                h: 0.02e-6,
                u: col - ac,
                hold: self.hold_at(start)?,
                steps: 0,
                frozen: if from < th {
                    Some(self.d.pulse_at(ac))
                } else {
                    None
                },
            };
            for _ in 0..4 {
                e.s = edge_step(&self.d, &e, 1.0, from, from, true, &mut self.counters)?;
            }
            self.edge = Some(e);
            // The edge now decides the pulse: a reset scheduled from the slow decay is void.
            self.interrupt_transition();
            self.plan_latch()?;
        }
        let Some(mut e) = self.edge else {
            return Ok(());
        };
        let mut events: [(f64, u8); 8] = [(0.0, 0); 8];
        let mut count = 0;
        let mut t = 0.0;
        let half = 0.5 * self.d.p.vp;
        while t < seconds - 1e-15 {
            let mut h = e.h.min(seconds - t);
            let trig0 = from + (to - from) * t / seconds;
            let (next, err) = loop {
                let trig1 = from + (to - from) * (t + h) / seconds;
                let next = edge_step(&self.d, &e, h, trig0, trig1, false, &mut self.counters)?;
                let err = match e.q_prev {
                    Some((_, h_old)) => {
                        let w = h / h_old;
                        (0..4)
                            .map(|k| {
                                (next[k] - e.s[k] - (e.s[k] - e.s_prev[k]) * w).abs() / 3.0 / tol
                            })
                            .fold(0.0f64, f64::max)
                    }
                    None => 0.0,
                };
                if err <= 1.0 || h <= H_MIN {
                    break (next, err);
                }
                h = (h * (0.9 * libm::cbrt(1.0 / err)).clamp(0.2, 0.7)).max(H_MIN);
            };
            let at = start + t;
            // Collector across IC23.a's midpoint, and the pulse across its threshold.
            let (c0, c1) = (e.s[3], next[3]);
            if (c0 - half) * (c1 - half) < 0.0 && count < events.len() {
                events[count] = (at + h * (half - c0) / (c1 - c0), u8::from(c1 < half));
                count += 1;
            }
            let (a0, a1) = (c0 - e.u, c1 - e.u);
            let thr = self.d.ac_threshold;
            if (a0 - thr) * (a1 - thr) < 0.0 && count < events.len() {
                events[count] = (
                    at + h * (thr - a0) / (a1 - a0) + self.d.pulse_lag,
                    2 + u8::from(a1 < thr),
                );
                count += 1;
            }
            // C43 and C42 through the step (Heun): C43 carries the 'ac' network's current,
            // C42 IC23.a's output with the collector as its gate.
            let hl = if self.latch { self.d.p.vp } else { 0.0 };
            let ac_flow = |col: f64, u: f64| self.d.g43(col - u).0 / self.d.p.k.c43;
            let u1 = ac_flow(e.s[3], e.u);
            let u2 = ac_flow(next[3], e.u + h * u1);
            // C42's flow is solved only while IC23.a's gate is between its channels'
            // thresholds; at either rail it is its prepared map's.
            let mut inner = Counters::default();
            let latch = usize::from(self.latch);
            let d = &self.d;
            let mut flow = |hold: f64, gate: f64| -> Result<f64, String> {
                let vto = devices::CD4007.vto;
                if gate <= vto - 0.2 {
                    d.hold_up[latch].rate(hold)
                } else if gate >= KEY_DOWN_GATE[0] {
                    let g = gate.min(KEY_DOWN_GATE[2]);
                    let k = usize::from(g >= KEY_DOWN_GATE[1]);
                    let w = (g - KEY_DOWN_GATE[k]) / (KEY_DOWN_GATE[k + 1] - KEY_DOWN_GATE[k]);
                    let a = d.hold_down[k][latch].rate(hold)?;
                    let b = d.hold_down[k + 1][latch].rate(hold)?;
                    Ok(a + w * (b - a))
                } else {
                    d.hold_flow(hold, gate, hl, &mut inner)
                }
            };
            let h1 = flow(e.hold, e.s[3])?;
            let h2 = flow(e.hold + h * h1, next[3])?;
            self.counters.newton_iterations += inner.newton_iterations;
            self.counters.capped += inner.capped;
            // The pulse node's charge drawn through C43 over the step.
            let dq = self
                .d
                .pulse_charge(next[3] - (e.u + 0.5 * h * (u1 + u2)), e.frozen)
                .0
                - self.d.pulse_charge(e.s[3] - e.u, e.frozen).0;
            e.u += 0.5 * h * (u1 + u2) + dq / self.d.p.k.c43;
            e.hold += 0.5 * h * (h1 + h2);
            e.q_prev = Some((edge_charges(&self.d, &e, &e.s, trig0).0, h));
            e.s_prev = e.s;
            e.s = next;
            e.steps += 1;
            self.counters.window_steps += 1;
            if e.steps > WINDOW_CAP {
                self.counters.capped += 1;
                return Err("EG2 Q22 edge stopped at its cap".into());
            }
            e.h = (h * (0.9 * libm::cbrt(1.0 / err.max(1e-6))).clamp(0.3, 3.0)).clamp(H_MIN, H_MAX);
            t += h;
        }
        // Closed once the trigger has left the band and the collector stands within 5 mV
        // of its static level (its maps take over from there).
        let (vt, rt) = self.d.collector[usize::from(self.q22_on)];
        let settled = !inside(to)
            && (e.s[3] - (vt - rt * self.d.g43(e.s[3] - e.u).0)).abs() < 5e-3
            && (e.s[3] - e.s_prev[3]).abs() < 1e-3;
        if self.d.detail.trace {
            eprintln!(
                "edge t {:.7} steps {} h {:.3e} s {:?} settled {settled}",
                start + seconds,
                e.steps,
                e.h,
                e.s
            );
        }
        self.edge = if settled { None } else { Some(e) };
        if settled {
            // Hand C43 and C42 back to their maps at the interval's end.
            let end = start + seconds;
            if self.d.detail.trace {
                eprintln!(
                    "edge close {end:.9} u {} col {} ac {}",
                    e.u,
                    e.s[3],
                    e.s[3] - e.u
                );
            }
            self.ac = e.s[3] - e.u;
            self.ac_t = end;
            self.hold = e.hold;
            self.hold_t = end;
        }
        events[..count].sort_by(|a, b| a.0.total_cmp(&b.0));
        for &(at, kind) in &events[..count] {
            let at = at.max(self.time);
            self.advance_to(at)?;
            match kind {
                0 | 1 => {
                    let on = kind == 1;
                    if on != self.q22_on {
                        self.switch_q22(at, on)?;
                    }
                }
                2 if !self.latch => {
                    self.pending_rate = None;
                    self.flip_latch(at)?;
                }
                3 if self.latch && e.hold <= self.d.hold_fall => {
                    self.pending_rate = None;
                    self.flip_latch(at)?;
                }
                _ => {}
            }
        }
        if self.edge.is_none() {
            self.plan_latch()?;
        }
        Ok(())
    }

    /// While the key is released along the trigger ramp, Q22's collector falls before it
    /// reaches IC23.a's midpoint, and C43 carries the pulse down with it: a reset that waits
    /// only on the pulse falls on the ramp where the collector (DC) has fallen by the
    /// pulse's margin over its threshold.
    fn pulse_reset_on_ramp(&mut self, from: f64, to: f64, seconds: f64) -> Result<(), String> {
        let th = self.d.trigger;
        if self.q22_on || !self.latch || to <= from || from >= th {
            return Ok(());
        }
        let ac = self.ac_at(self.time)?;
        if ac <= self.d.ac_threshold || self.hold_at(self.time)? > self.d.hold_fall {
            return Ok(());
        }
        let col = self.d.collector_level(false, ac, &mut self.counters)?;
        let trig = self
            .d
            .trigger_at_collector(col - (ac - self.d.ac_threshold));
        if trig >= from && trig < to.min(th) {
            let at = self.time + seconds * (trig - from) / (to - from);
            self.advance_to(at)?;
            self.pending_rate = None;
            self.flip_latch(at)?;
        }
        Ok(())
    }

    #[cold]
    #[inline(never)]
    fn advance_slow(
        &mut self,
        from: f64,
        to: f64,
        seconds: f64,
        end: f64,
    ) -> Result<Output, String> {
        if self.d.detail.q22 == Q22Edge::Prepared {
            let th = self.d.trigger;
            let slope = (to - from) / seconds;
            if self.edge_plan.is_none() && slope != 0.0 && (slope > 0.0) != self.q22_on {
                let ahead = (th - to) * slope.signum();
                if ahead < 1.5 {
                    let at = self.time + (th - from) / slope;
                    self.plan_edge(at, slope)?;
                }
            }
            self.advance_to(end)?;
            let out = self.contour.present();
            if !out.vca.is_finite() || !out.reverse.is_finite() {
                return Err("non-finite EG2 output".into());
            }
            return Ok(out);
        }
        if self.d.detail.q22 == Q22Edge::Integrated {
            self.trigger_edge(from, to, seconds)?;
            self.advance_to(end)?;
            let out = self.contour.present();
            if !out.vca.is_finite() || !out.reverse.is_finite() {
                return Err("non-finite EG2 output".into());
            }
            return Ok(out);
        }
        let start = self.time;
        self.pulse_reset_on_ramp(from, to, seconds)?;
        // The rest of this interval, from wherever the reset left the model.
        let (from, seconds) = if self.time > start {
            let f = (self.time - start) / seconds;
            (from + (to - from) * f, end - self.time)
        } else {
            (from, seconds)
        };
        let th = self.d.trigger;
        if (from - th) * (to - th) < 0.0 || (from >= th) != self.q22_on {
            let at = if (from - th) * (to - th) < 0.0 {
                self.time + seconds * (th - from) / (to - from)
            } else {
                self.time
            };
            self.advance_to(at)?;
            self.switch_q22(at, to >= th)?;
            if self.pending.is_some_and(|p| p <= self.time) {
                self.flip_latch(self.time)?;
            }
        }
        self.advance_to(end)?;
        let out = self.contour.present();
        if !out.vca.is_finite() || !out.reverse.is_finite() {
            return Err("non-finite EG2 output".into());
        }
        Ok(out)
    }

    #[inline(never)]
    fn handle_vca_enter(&mut self, end: f64, vca: f64) -> Result<(), String> {
        self.comparator_to(end)?;
        if self.d.detail.comparator_window {
            self.open_window(end);
            self.comp.ag_rate = 0.0;
            self.comp.h = 1e-6;
        } else if vca >= self.d.vca_switch {
            // Switch-only simplification: the gate flips at the DC threshold.
            self.comp.mode = Mode::Saturated;
            self.comp.s[0] = 0.0;
            self.gates.attack = self.d.attack_high;
            self.gates_dirty = true;
            self.record(end, Event::AttackOff);
        }
        Ok(())
    }

    /// Advance by `seconds` with the S-trigger moving linearly from `from` to `to` volts.
    #[inline]
    pub fn advance(&mut self, from: f64, to: f64, seconds: f64) -> Result<Output, String> {
        if !(-1.0..=16.0).contains(&from)
            || !(-1.0..=16.0).contains(&to)
            || !seconds.is_finite()
            || seconds <= 0.0
            || seconds > 1e-3
        {
            return Err("invalid EG2 trigger or time".into());
        }
        let end = self.time + seconds;
        // Steady-state fast path (>99% of host samples): prepared Q22 edge, constant trigger,
        // no pending events/schedules, comparator outside its BDF2 window.
        if self.d.detail.q22 == Q22Edge::Prepared
            && from == to
            && self.pending.is_none()
            && self.tail.is_none()
            && self.transition.is_none()
            && self.transition_from.is_none()
            && self.edge_plan.is_none()
            && self.comp.mode != Mode::Window
        {
            let dt = end - self.time;
            let out = if dt > 0.0 {
                if self.comp.mode == Mode::Off {
                    let (a, b) = self.d.attack_off;
                    self.comp.ag = a + b * self.contour.present().vca;
                    self.gates.attack = self.comp.ag;
                }
                let restart = self.gates_dirty;
                let out = self.contour.step(self.gates, dt, restart)?;
                if restart {
                    self.counters.contour_restarts += 1;
                    self.gates_dirty = false;
                }
                if self.comp.mode == Mode::Off && out.vca >= self.d.vca_enter {
                    self.handle_vca_enter(end, out.vca)?;
                }
                self.time = end;
                out
            } else {
                self.time = end;
                self.contour.present()
            };
            if !out.vca.is_finite() || !out.reverse.is_finite() {
                return Err("non-finite EG2 output".into());
            }
            return Ok(out);
        }
        self.advance_slow(from, to, seconds, end)
    }
}

/// C41, Q21 and IC23.e's input charges at a state, Q21's outputs and Jacobian.
fn charges(d: &Data, s: &[f64; 4], dg: f64) -> ([f64; 4], [f64; 4], [f64; 8]) {
    let p = &d.p;
    let mut o = [0.0; 4];
    let mut j = [0.0; 8];
    p.q.eval(&[s[1], s[1] - s[2]], &mut o, &mut j);
    let (qb, qc) = if d.detail.q21_charge {
        (o[2] + o[3], -o[3])
    } else {
        (0.0, 0.0)
    };
    ([p.k.c41 * (s[0] - dg), qb, qc, p.cin * s[3]], o, j)
}

/// IC23.e's pin between R183 and its protection resistor, with its protection diodes;
/// and its slopes in x and in the internal gate. Linear where the diodes carry under a
/// nanoampere (the pin within 0.3 V of the rails).
fn input_pin(
    p: &Parts,
    lag: bool,
    x: f64,
    vg: f64,
    c: &mut Counters,
) -> Result<(f64, f64, f64), String> {
    let (r183, rp) = (p.k.r183, p.rprot);
    if !lag {
        return Ok((x, 1.0, 0.0));
    }
    let linear = (x * rp + vg * r183) / (r183 + rp);
    if (-0.3..=p.vp + 0.3).contains(&linear) {
        return Ok((linear, rp / (r183 + rp), r183 / (r183 + rp)));
    }
    // Start inside the protection diodes' reach; beyond it they hold the pin.
    let mut y = linear.clamp(-0.65, p.vp + 0.65);
    for _ in 0..NEWTON_CAP {
        c.newton_iterations += 1;
        let (ih, gh) = p.protect.ideal(y - p.vp);
        let (il, gl) = p.protect.ideal(-y);
        let f = (y - x) / r183 + (y - vg) / rp + ih - il;
        let df = 1.0 / r183 + 1.0 / rp + gh + gl;
        let dy = f / df;
        y -= dy.clamp(-0.05, 0.05);
        if dy.abs() < 1e-13 {
            return Ok((y, (1.0 / r183) / df, (1.0 / rp) / df));
        }
    }
    c.capped += 1;
    Err("IC23.e input solve stopped at its cap".into())
}

/// `window_try`. A Newton cap stays its empty error at every step size: the voice runs on
/// the audio thread, where naming the cap in a formatted message would allocate (a fast
/// arpeggio's short gates reach the cap at `H_MIN`).
#[allow(clippy::too_many_arguments)]
fn window_step(
    d: &Data,
    comp: &Comparator,
    dg0: f64,
    dg: f64,
    c: &mut Counters,
    h: f64,
    vca: f64,
) -> Result<([f64; 4], f64, f64), String> {
    window_try(d, comp, dg0, dg, c, h, vca)
}

/// A Newton cap's message (the empty error `window_step` gives for it), or `e` itself. It
/// formats, so it allocates: call it only off the audio thread, where a voice is built.
fn capped_message(e: String, h: f64, vca: f64, comp: &Comparator) -> String {
    if e.is_empty() {
        format!(
            "EG2 comparator Newton stopped at its cap while settling: h {h:e}, vca {vca}, from {:?}",
            comp.s
        )
    } else {
        e
    }
}

/// One implicit (variable-step BDF2, backward Euler after a discontinuity) step of C41,
/// Q21's base and collector and IC23.e's input over `h`, with the VCA output `vca` at its
/// end. Returns the new state, attack gate and pin; commits nothing. Newton's cap is an empty
/// error, which allocates nothing.
#[allow(clippy::too_many_arguments)]
fn window_try(
    d: &Data,
    comp: &Comparator,
    dg0: f64,
    dg: f64,
    c: &mut Counters,
    h: f64,
    vca: f64,
) -> Result<([f64; 4], f64, f64), String> {
    let p = &d.p;
    let k = p.k;
    let lag = d.detail.input_lag;
    let q_now = charges(d, &comp.s, dg0).0;
    let (a0, a1, a2, q_old) = match comp.q_prev {
        Some((q_old, h_old)) if h_old > 0.0 => {
            let w = h / h_old;
            (
                (1.0 + 2.0 * w) / (1.0 + w),
                -(1.0 + w),
                w * w / (1.0 + w),
                q_old,
            )
        }
        _ => (1.0, -1.0, 0.0, [0.0; 4]),
    };
    let dt = a0 / h;
    // Predictor: the last step's change, extrapolated.
    let mut s = comp.s;
    if let Some((_, h_old)) = comp.q_prev {
        let w = h / h_old;
        for ((x, now), prev) in s.iter_mut().zip(comp.s).zip(comp.s_prev) {
            *x += (now - prev) * w;
        }
    }
    let mut ag = comp.ag;
    let vt = plugin_kit_circuit::dev::vt();
    let vcrit = vt * libm::log(vt / (std::f64::consts::SQRT_2 * 1e-14));
    for it in 0..NEWTON_CAP {
        c.newton_iterations += 1;
        let (pin, dpx, dpg) = input_pin(p, lag, s[0], s[3], c)?;
        let (agv, dag_g, dag_b) =
            p.inverter(if lag { s[3] } else { s[0] }, s[1], k.r182, 0.0, ag, c)?;
        ag = agv;
        let (q, o, j) = charges(d, &s, dg);
        let (ic, ib) = (o[0], o[1]);
        let (i26, g26) = p.diode.ideal(s[0] - dg);
        let rate = |i: usize| (q[i] * a0 + q_now[i] * a1 + q_old[i] * a2) / h;
        let r = [
            rate(0) + (s[0] - s[2]) / k.r200 + (s[0] - pin) / k.r183 + i26,
            rate(1) - ((vca - s[1]) / k.r181 + (p.vn - s[1]) / k.r176 + (ag - s[1]) / k.r182) + ib,
            rate(2) - ((p.vp - s[2]) / k.r184 + (s[0] - s[2]) / k.r200) + ic,
            rate(3) - (pin - s[3]) / p.rprot,
        ];
        let cq = if d.detail.q21_charge { 1.0 } else { 0.0 };
        let (cbb, cbc) = (cq * (j[4] + j[5] + j[7]), cq * (j[5] + j[7]));
        let cc = cq * j[7];
        let (dgx, dgg) = if lag { (0.0, dag_g) } else { (dag_g, 0.0) };
        let m = [
            [
                dt * k.c41 + 1.0 / k.r200 + (1.0 - dpx) / k.r183 + g26,
                0.0,
                -1.0 / k.r200,
                -dpg / k.r183,
            ],
            [
                -dgx / k.r182,
                dt * cbb + 1.0 / k.r181 + 1.0 / k.r176 + (1.0 - dag_b) / k.r182 + j[2] + j[3],
                -dt * cbc - j[3],
                -dgg / k.r182,
            ],
            [
                -1.0 / k.r200,
                -dt * cc + j[0] + j[1],
                dt * cc + 1.0 / k.r184 + 1.0 / k.r200 - j[1],
                0.0,
            ],
            [-dpx / p.rprot, 0.0, 0.0, dt * p.cin + (1.0 - dpg) / p.rprot],
        ];
        let rhs = r.map(|v| -v);
        let dx = solve4(m, rhs)?;
        let old = s;
        for i in 0..4 {
            s[i] += dx[i].clamp(-2.0, 2.0);
        }
        // Junction limiting as SPICE's: base-emitter and base-collector.
        let vbe = plugin_kit_circuit::run::pnjlim(s[1], old[1], vt, vcrit).0;
        let vbc = plugin_kit_circuit::run::pnjlim(s[1] - s[2], old[1] - old[2], vt, vcrit).0;
        s[1] = vbe;
        s[2] = vbe - vbc;
        if it > 0 && dx.iter().all(|v| v.abs() < 1e-7) {
            let (pin, _, _) = input_pin(p, lag, s[0], s[3], c)?;
            let (agv, _, _) =
                p.inverter(if lag { s[3] } else { s[0] }, s[1], k.r182, 0.0, ag, c)?;
            return Ok((s, agv, pin));
        }
    }
    c.capped += 1;
    // (Empty: allocates nothing, so that a caller may take it as a rejected step; see
    // `window_step`.)
    Err(String::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 48_000.0;
    const DT: f64 = 1.0 / RATE;

    // Reach the rising decay gate before the pulse reset has finished.
    fn during_pulse_reset() -> Envelope {
        let cal = crate::calibration::Calibration::REFERENCE_2026_11_23;
        let mut marks = Panel::default();
        marks.eg2.attack = 0.2;
        marks.eg2.decay = 3.5;
        marks.eg2.sustain = 6.5;
        marks.eg2.release = 2.5;
        let mut panel = cal.panel(&marks).expect("panel");
        panel.eg2.hold = 0.1303;
        let mut env = Envelope::new(&panel, &cal.trims, cal.build, RATE).expect("envelope");

        env.advance(5.0, 0.0, DT).expect("press key");
        for _ in 0..4_800 {
            if !env.latch && env.transition.is_some() && env.comp.s[0] > 5.0 {
                break;
            }
            env.advance(0.0, 0.0, DT)
                .expect("hold key through pulse reset");
        }
        assert!(!env.latch && env.transition.is_some() && env.comp.s[0] > 5.0);
        assert_eq!(env.comp.mode, Mode::Window);
        env
    }

    // The audio thread's Newton cap stays an empty error; building a voice names it.
    #[test]
    fn a_capped_settle_is_named_where_a_voice_is_built() {
        let cal = crate::calibration::Calibration::REFERENCE_2026_11_23;
        let panel = cal.panel(&Panel::default()).expect("panel");
        let env = Envelope::new(&panel, &cal.trims, cal.build, RATE).expect("envelope");
        let named = capped_message(String::new(), 1e-3, 2.5, &env.comp);
        assert!(
            named.starts_with("EG2 comparator Newton stopped at its cap while settling")
                && named.contains("h 1e-3")
                && named.contains("vca 2.5"),
            "{named}"
        );
        let other = "IC23.e input solve stopped at its cap".to_string();
        assert_eq!(capped_message(other.clone(), 1e-3, 0.0, &env.comp), other);
    }

    #[test]
    fn release_during_a_pulse_reset_preserves_the_decay_gate() {
        let mut env = during_pulse_reset();
        let before = env.dg_at(env.time);
        let start = env.time;
        env.advance(0.0, 5.0, DT).expect("release during the reset");
        assert!(env.transition.is_none());
        assert_eq!(env.dg, before);
        assert_eq!(env.time, start + DT);
        for _ in 0..4_800 {
            env.advance(5.0, 5.0, DT).expect("continue the release");
        }
        assert_eq!(env.counters.capped, 0);
    }

    #[test]
    fn a_lagged_comparator_catches_up_before_the_latch_kicks_c41() {
        let mut env = during_pulse_reset();
        env.interrupt_transition();

        // Emulate the contour's advance while the comparator is lagging.
        let at = env.time + DT;
        env.contour_to(at).expect("advance contour");
        env.time = at;
        assert!(env.comp.t < at);
        env.flip_latch(at).expect("catch up and flip the latch");
        assert_eq!(env.comp.t, at);
        assert_eq!(env.dg, 0.0);
        env.advance_to(at + DT).expect("continue after the kick");
        assert_eq!(env.counters.capped, 0);
    }

    #[test]
    fn time_maps_match_their_flow() {
        // A linear flow v' = -(v - 1)/2 has Phi = -2 ln|v - 1| exactly (psi constant).
        let mut c = Counters::default();
        let m = TimeMap::new(20.0, |v, _| Ok(-(v - 1.0) / 2.0), -10.0, 10.0, &mut c).expect("map");
        let t = m.time(9.0, 2.0).expect("time").expect("reachable");
        assert!((t - 2.0 * libm::log(8.0)).abs() < 1e-9, "{t}");
        let v = m.at(-3.0, 1.5, &mut c).expect("at");
        assert!((v - (1.0 - 4.0 * libm::exp(-0.75))).abs() < 1e-9, "{v}");
        assert!(m.time(2.0, 9.0).expect("time").is_none());
        // A nonlinear flow against direct integration.
        let f = |v: f64| -(v.signum() * (libm::exp(v.abs()) - 1.0)) / 3.0;
        let m = TimeMap::new(8.0, |v, _| Ok(f(v)), -8.0, 8.0, &mut c).expect("map");
        let (mut v, mut t) = (5.0f64, 0.0);
        while v > 0.5 {
            let h = 1e-5;
            let k1 = f(v);
            let k2 = f(v + 0.5 * h * k1);
            let k3 = f(v + 0.5 * h * k2);
            let k4 = f(v + h * k3);
            v += h / 6.0 * (k1 + 2.0 * k2 + 2.0 * k3 + k4);
            t += h;
        }
        let mapped = m.time(5.0, v).expect("time").expect("reachable");
        assert!((mapped - t).abs() < 1e-8, "{mapped} vs {t}");
        assert_eq!(c.capped, 0);
    }

    #[test]
    fn prepared_thresholds_hold_their_derived_values() {
        let mut p = Panel::default();
        p.eg2.decay = 0.175;
        let d = Data::new(
            Parts::new(&p, &Trims::FACTORY, Build::DRAWING).expect("parts"),
            Detail::default(),
        )
        .expect("prepare");
        // The latch's folds and the pulse threshold from the CD4069 card (eg2-hi.md).
        assert!((d.hold_rise - 8.052404).abs() < 1e-5, "{}", d.hold_rise);
        assert!((d.hold_fall - 6.947596).abs() < 1e-5, "{}", d.hold_fall);
        assert!(
            (d.ac_threshold - 7.910535).abs() < 1e-5,
            "{}",
            d.ac_threshold
        );
        assert!((d.trigger - 2.774644).abs() < 1e-5, "{}", d.trigger);
        let (on, r_on) = d.collector[1];
        assert!(
            (on - 0.08072).abs() < 1e-4 && r_on > 10.0 && r_on < 40.0,
            "{on} {r_on}"
        );
        // Fold delays shrink with C42's rate; every tail ends near its rail.
        for k in 0..2 {
            assert!(d.fold_delay[k].windows(2).all(|w| w[1] < w[0]));
            for t in &d.tail[k] {
                let last = t[0][TAIL_N - 1];
                assert!(if k == 0 { last > 14.9 } else { last < 0.1 }, "{k}: {last}");
            }
        }
        assert!(!d.pulse_chain.is_empty() && d.pulse_chain.len() <= CHAIN_N);
        assert!(d.edges.iter().all(|e| e.len() == EDGE_SLOPES.2));
    }

    #[test]
    fn roots_fail_closed_at_their_cap_and_without_a_bracket() {
        let mut c = Counters::default();
        assert!(root(&mut c, 0.0, 1.0, |x| x + 1.0, 1e-12).is_err());
        // A step function never meets an absolute tolerance of zero: the cap must stop it.
        let r = root(
            &mut c,
            -1.0,
            1.0,
            |x| if x < 1e-300 { -1.0 } else { 1.0 },
            0.0,
        );
        assert!(r.is_err());
        assert_eq!(c.capped, 1);
    }
}
