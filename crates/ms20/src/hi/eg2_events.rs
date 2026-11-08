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
use std::collections::HashMap;

const ROOT_CAP: usize = 100;
const NEWTON_CAP: usize = 40;
/// Window steps allowed for one window; more is an error, never a silent result.
pub const WINDOW_CAP: u32 = 5000;
/// Collector current at which Q21 starts to matter to C41 (1 mV across R184).
const I_ENTER: f64 = 10e-9;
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
            trace: false,
        }
    }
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
    c41: f64,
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
            c41: get("C41")?,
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
        if !(slope < 0.0) {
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
                if !(u / f < 0.0) {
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
            let mut err = None;
            let s = root(
                c,
                self.s0,
                sa,
                |s| match self.psi(side, s) {
                    Ok(p) => -self.tau * s + p - target,
                    Err(e) => {
                        err = Some(e);
                        f64::NAN
                    }
                },
                1e-12,
            )?;
            if let Some(e) = err {
                return Err(e);
            }
            s
        };
        Ok(self.eq + sign * libm::exp(s))
    }
}

/// Prepared circuit data (built off the audio thread).
#[derive(Debug, Clone)]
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
    pulse_lag: f64,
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
        let ac_map = |state: usize, c: &mut Counters| {
            let rt = collector[state].1;
            TimeMap::new(
                17.0,
                |ac, c| {
                    let (i, gi) = g(ac, c)?;
                    Ok(-i / (c43 * (1.0 + rt * gi)))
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
        // --- C42: discharged by IC23.a's channels through VR34 and D30, loaded by R190 and
        // R188 to the latch output.
        let (vr34, c42) = (p.v("VR34"), p.v("C42"));
        let hold_rate = |h: f64, gate: f64, hl: f64, c: &mut Counters| -> Result<f64, String> {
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
        let hold_map = |gate: f64, hl: f64, c: &mut Counters| {
            TimeMap::new(17.0, |h, c| hold_rate(h, gate, hl, c), -1.0, vp + 1.0, c)
        };
        let latch_hl = [0.0, vp];
        let mut down = Vec::new();
        for gate in KEY_DOWN_GATE {
            down.push([
                hold_map(gate, latch_hl[0], &mut c)?,
                hold_map(gate, latch_hl[1], &mut c)?,
            ]);
        }
        let hold_down: [[TimeMap; 2]; 3] = down.try_into().map_err(|_| "hold maps")?;
        let gate_up = collector[1].0;
        let hold_up = [
            hold_map(gate_up, latch_hl[0], &mut c)?,
            hold_map(gate_up, latch_hl[1], &mut c)?,
        ];
        let latch_lag = (r190 * r188 / (r190 + r188) + p.rprot) * p.cin;
        let fold_delay = Self::fold_delays(
            &p,
            (fg_rise, hold_rise),
            (fg_fall, hold_fall),
            sg_mid,
            &mut c,
        )?;
        let pulse_lag = (p.v("R189") + p.rprot) * p.cin;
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
        Ok(Self {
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
            pulse_lag,
            attack_high,
            attack_low,
            attack_off,
            attack_off_gate,
            vca_enter,
            vca_switch,
            detail,
        })
    }

    /// log10 rates (V/s) of the fold-delay tables.
    const FOLD_RATES: (f64, f64, usize) = (-2.0, 4.0, 25);

    /// The hold latch's passage through its folds with C42 ramping at a given rate. Its
    /// two inputs lag through their RC (first gate: R190, R188 and the protection resistor
    /// into Cin; second gate: R189 and the protection resistor into Cin); both inverters
    /// are their static transfer. Integrated once at preparation (RK4).
    fn fold_delays(
        p: &Parts,
        rise: (f64, f64),
        fall: (f64, f64),
        sg_mid: f64,
        c: &mut Counters,
    ) -> Result<[Vec<f64>; 2], String> {
        let vp = p.vp;
        let (r190, r188) = (p.v("R190"), p.v("R188"));
        let tau1 = (r190 * r188 / (r190 + r188) + p.rprot) * p.cin;
        let tau2 = (p.v("R189") + p.rprot) * p.cin;
        let (k1, k2) = (r188 / (r190 + r188), r190 / (r190 + r188));
        // The transfer, tabulated at 1 mV with linear interpolation.
        let n = 15_000usize;
        let table: Vec<f64> = (0..=n)
            .map(|k| p.transfer(vp * k as f64 / n as f64, c))
            .collect::<Result<_, _>>()?;
        let t = |x: f64| {
            let u = (x / vp * n as f64).clamp(0.0, n as f64 - 1e-9);
            let k = u as usize;
            table[k] + (table[k + 1] - table[k]) * (u - k as f64)
        };
        let r = r190 / r188;
        let branch = |fg: f64| (1.0 + r) * fg - r * t(t(fg));
        let (lo, hi, steps) = Self::FOLD_RATES;
        let mut out = [Vec::new(), Vec::new()];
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
                let (mut fg, mut sg, mut time) = (fg0, t(fg0), t0);
                let f = |time: f64, fg: f64, sg: f64| {
                    let h = fold + sign * rate * time;
                    ((k1 * h + k2 * t(sg) - fg) / tau1, (t(fg) - sg) / tau2)
                };
                let mut found = None;
                for _ in 0..2_000_000 {
                    let h = (0.02 * time.abs()).clamp(0.05e-6, 1.5e-6);
                    let (a1, b1) = f(time, fg, sg);
                    let (a2, b2) = f(time + 0.5 * h, fg + 0.5 * h * a1, sg + 0.5 * h * b1);
                    let (a3, b3) = f(time + 0.5 * h, fg + 0.5 * h * a2, sg + 0.5 * h * b2);
                    let (a4, b4) = f(time + h, fg + h * a3, sg + h * b3);
                    let sg1 = sg + h / 6.0 * (b1 + 2.0 * b2 + 2.0 * b3 + b4);
                    fg += h / 6.0 * (a1 + 2.0 * a2 + 2.0 * a3 + a4);
                    if (sg - sg_mid) * (sg1 - sg_mid) <= 0.0 && sg1 != sg {
                        found = Some(time + h * (sg_mid - sg) / (sg1 - sg));
                        break;
                    }
                    sg = sg1;
                    time += h;
                }
                c.root_iterations += 1;
                out[kind].push(found.ok_or("EG2 latch never passes its fold")?);
            }
        }
        Ok(out)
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

    fn collector_level(&self, q22_on: bool, ac: f64, c: &mut Counters) -> Result<f64, String> {
        let (vt, rt) = self.collector[usize::from(q22_on)];
        let (i, _) = self.p.diode.with_series(ac, self.p.v("R192"), c)?;
        Ok(vt - rt * (ac / self.p.v("R191") + i))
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

/// The complete EG2 at HI: the accepted contour and the events.
#[derive(Debug, Clone)]
pub struct Envelope {
    d: Data,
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
    comp: Comparator,
    dg: f64,
    pub counters: Counters,
    pub gate_events: Option<Vec<(f64, Event)>>,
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
            d,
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
            comp,
            dg: 0.0,
            counters: Counters::default(),
            gate_events: None,
        };
        m.settle_comparator()?;
        m.plan_latch()?;
        Ok(m)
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
        self.pending = if self.latch {
            // Reset needs the pulse released and C42 below the falling fold.
            let pulse = if self.ac > self.d.ac_threshold {
                let map = &self.d.ac[usize::from(self.q22_on)];
                map.time(self.ac, self.d.ac_threshold)?
                    .map(|dt| self.ac_t + dt + self.d.pulse_lag)
            } else {
                Some(self.ac_t)
            };
            let hold = if self.hold > self.d.hold_fall {
                match self.hold_time_to(self.d.hold_fall)? {
                    Some(dt) => {
                        let at = self.hold_t + dt;
                        Some(at + self.fold_lag(self.d.hold_fall, at)?)
                    }
                    None => None,
                }
            } else {
                Some(self.hold_t)
            };
            match (pulse, hold) {
                (Some(a), Some(b)) => Some(a.max(b)),
                _ => None,
            }
        } else if self.ac > self.d.ac_threshold {
            Some(self.ac_t + self.d.pulse_lag)
        } else if self.hold < self.d.hold_rise {
            match self.hold_time_to(self.d.hold_rise)? {
                Some(dt) => {
                    let at = self.hold_t + dt;
                    Some(at + self.fold_lag(self.d.hold_rise, at)?)
                }
                None => None,
            }
        } else {
            Some(self.hold_t)
        };
        Ok(())
    }

    fn flip_latch(&mut self, at: f64) -> Result<(), String> {
        self.reanchor(at)?;
        self.latch = !self.latch;
        let vp = self.d.p.vp;
        let (hl, dg) = if self.latch { (vp, 0.0) } else { (0.0, vp) };
        self.gates.hold = hl;
        self.gates.decay = dg;
        self.gates_dirty = true;
        self.record(
            at,
            if self.latch {
                Event::HoldOn
            } else {
                Event::HoldOff
            },
        );
        // The decay gate kicks C41 (C41 and D26 sit between x and the decay gate).
        let kick = dg - self.dg;
        self.dg = dg;
        self.comparator_to(at)?;
        self.comp.s[0] += kick;
        self.comp.q_prev = None;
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
        // C43's voltage u = collector - ac is continuous.
        let old = self
            .d
            .collector_level(self.q22_on, self.ac, &mut self.counters)?;
        let u = old - self.ac;
        self.q22_on = on;
        let (vt, rt) = self.d.collector[usize::from(on)];
        let (r191, r192) = (self.d.p.v("R191"), self.d.p.v("R192"));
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

    /// Settle the comparator at rest (a long implicit step, then close the window).
    fn settle_comparator(&mut self) -> Result<(), String> {
        let vca = self.contour.present().vca;
        for _ in 0..40 {
            let (s, ag, pin) =
                window_step(&self.d, &self.comp, self.dg, &mut self.counters, 1e-3, vca)?;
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

    /// Run the window from comp.t up to `end`, stepping the contour with it. Steps are
    /// chosen by BDF2's local error (predictor against corrector, per-node tolerances) and,
    /// for the contour, by the attack gate: its middle value predicted within half the
    /// restart criterion and at most `gate_step` volts per step.
    fn run_window(&mut self, end: f64) -> Result<(), String> {
        let tol = self.d.detail.tolerance;
        let gate_step = self.d.detail.gate_step;
        // The attack gate drives IC22's attack p-channel (source near R180/R179's Thevenin)
        // and its n-channel from C40 to the shared node (source at most the lower of C40 and
        // the sustain wiper). A conducting channel's current moves by about twice the
        // gate's change over its overdrive; the tolerance follows the smallest overdrive.
        let present = self.contour.present();
        let source_n = present.vca.min(present.vca + present.reverse);
        let drive_off = self.d.attack_off_gate;
        let vto = devices::CD4007.vto;
        let rel = self.d.detail.restart;
        let delta = move |ag: f64| {
            let ov = [drive_off - ag, ag - source_n - vto]
                .into_iter()
                .filter(|v| *v > 0.0)
                .fold(f64::INFINITY, f64::min);
            if ov.is_finite() {
                rel * ov.max(0.05)
            } else {
                gate_step
            }
        };
        const H_MIN: f64 = 0.02e-6;
        const H_MAX: f64 = 200e-6;
        while self.comp.mode == Mode::Window && self.comp.t < end - 1e-15 {
            let t0 = self.comp.t;
            let left = end - t0;
            let mut h = if self.comp.h == 0.0 {
                0.05e-6
            } else {
                self.comp.h
            };
            h = h.min(left);
            let saved = self.contour.clone();
            let mut tries = 0;
            let (s, ag, pin, out, err) = loop {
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
                        > delta(g.attack.min(self.gates.attack));
                let out = self.contour.step(g, h, restart)?;
                if restart {
                    self.counters.contour_restarts += 1;
                }
                let (s, ag, pin) =
                    window_step(&self.d, &self.comp, self.dg, &mut self.counters, h, out.vca)?;
                let err = match self.comp.q_prev {
                    Some((_, h_old)) => {
                        let w = h / h_old;
                        (0..4)
                            .map(|k| {
                                let pred =
                                    self.comp.s[k] + (self.comp.s[k] - self.comp.s_prev[k]) * w;
                                (s[k] - pred).abs() / 3.0 / tol[k]
                            })
                            .fold(0.0f64, f64::max)
                    }
                    // Backward Euler after a discontinuity: accept its first small step.
                    None => 0.0,
                };
                let mid = 0.5 * (self.comp.ag + ag);
                let coupled = (mid - ag_pred).abs() < 0.5 * delta(mid)
                    && (ag - self.comp.ag).abs() < gate_step;
                if (err <= 1.0 && coupled) || h <= H_MIN {
                    if restart {
                        self.gates = g;
                        self.gates_dirty = false;
                    }
                    break (s, ag, pin, out, err);
                }
                self.contour = saved.clone();
                h *= if err > 1.0 {
                    (0.9 * libm::cbrt(1.0 / err)).clamp(0.2, 0.7)
                } else {
                    0.5
                };
                h = h.max(H_MIN);
            };
            let q_now = charges(&self.d, &self.comp.s, self.dg).0;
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
            let mut next = h * (0.9 * libm::cbrt(1.0 / err.max(1e-6))).clamp(0.3, 3.0);
            if self.comp.ag_rate.abs() > 0.0 {
                next = next.min(gate_step / self.comp.ag_rate.abs() * 1.5);
            }
            self.comp.h = next.clamp(H_MIN, H_MAX);
            self.close_window_if_quiet(out.vca);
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
                    out.vca,
                    self.comp.mode,
                    self.counters.contour_restarts
                );
            }
            if self.comp.mode != Mode::Window {
                self.gates.attack = self.comp.ag;
                self.gates_dirty = true;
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
            self.comparator_to(end)?;
            // Q21 enters its active region: open the window here.
            if self.comp.mode == Mode::Off && out.vca >= self.d.vca_enter {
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
        while self.time < end {
            let next = self.pending.unwrap_or(f64::INFINITY);
            let to = end.min(next.max(self.time));
            if self.comp.mode == Mode::Window {
                if self.comp.t < self.time {
                    self.comp.t = self.time;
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
            if self.pending.is_some_and(|p| p <= self.time) {
                self.flip_latch(self.time)?;
            }
        }
        Ok(())
    }

    /// Advance by `seconds` with the S-trigger moving linearly from `from` to `to` volts.
    pub fn advance(&mut self, from: f64, to: f64, seconds: f64) -> Result<Output, String> {
        if !from.is_finite()
            || !to.is_finite()
            || !(-1.0..=16.0).contains(&from)
            || !(-1.0..=16.0).contains(&to)
            || !seconds.is_finite()
            || seconds <= 0.0
            || seconds > 1e-3
        {
            return Err("invalid EG2 trigger or time".into());
        }
        let end = self.time + seconds;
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

/// One implicit (variable-step BDF2, backward Euler after a discontinuity) step of C41,
/// Q21's base and collector and IC23.e's input over `h`, with the VCA output `vca` at its
/// end. Returns the new state, attack gate and pin; commits nothing.
fn window_step(
    d: &Data,
    comp: &Comparator,
    dg: f64,
    c: &mut Counters,
    h: f64,
    vca: f64,
) -> Result<([f64; 4], f64, f64), String> {
    let p = &d.p;
    let k = p.k;
    let lag = d.detail.input_lag;
    let q_now = charges(d, &comp.s, dg).0;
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
        for i in 0..4 {
            s[i] += (comp.s[i] - comp.s_prev[i]) * w;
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
        let mut m = [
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
        let mut rhs = r.map(|v| -v);
        // Gaussian elimination with partial pivoting.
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
                return Err("singular EG2 comparator Jacobian".into());
            }
            for row in col + 1..4 {
                let f = m[row][col] / m[col][col];
                for i in col..4 {
                    m[row][i] -= f * m[col][i];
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
            return Err("non-finite EG2 comparator step".into());
        }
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
    Err(format!(
        "EG2 comparator Newton stopped at its cap: h {h:e}, vca {vca}, from {:?} to {s:?}",
        comp.s
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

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
