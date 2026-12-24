//! EG1 (DELAY, ATTACK, RELEASE) in real time (`docs/realtime/eg1-mg-hi.md`).
//!
//! The circuit (`ms20_circuit::circuit::eg1`): the S-trigger turns Q20 on (no key) or off (key
//! held); Q20's collector charges C39 through VR27 (DELAY) and R194, D25 discharging it; the
//! terminal between VR27 and R194 reaches IC19's first inverter's gate through R167, the second
//! inverter's output (`control`) feeding back through R166, a Schmitt trigger of two unbuffered
//! CMOS inverters. `control` switches IC19's third pair: high, its N-channel pulls C38 (`env`)
//! to ground through VR28 (ATTACK); low, its P-channel charges C38 towards R159 and R160's
//! 10 V through VR29 (RELEASE). IC18.a buffers `env`, IC18.b inverts it, and the KLM-128
//! branches give `eg1_vco`, EG1 OUT (`eg1_j12`) and the modulation VCA's control (`eg1_mvca`).
//!
//! The model, each part as the circuit is:
//! - **Q20** as a one-port at its collector for each key state: the current the collector
//!   takes at each collector voltage, tabulated at construction from the trigger network's DC
//!   solve (Gummel-Poon, its terminal resistances, the diodes) at the trigger's two levels;
//!   the key state changes where the trigger crosses the level that puts the unloaded collector
//!   at half the rail, located within the sample.
//! - **The delay network**: C39 (explicit second-order Runge-Kutta: its time constants are
//!   tens of milliseconds and more), the terminal and D25 (its junction law with RS and GMIN)
//!   solved each evaluation by a two-unknown Newton, and the first inverter's gate behind its
//!   protection resistor and input capacitance (backward Euler, sub-stepped where it moves
//!   fast), with `control` the two inverters' DC transfer from their square-law channels
//!   (tabulated, cubic Hermite with exact slopes). The Schmitt trigger's fold and its slow
//!   passage come from that transfer and the gate's own time constant, not from a threshold.
//! - **The envelope**: C38 through IC19's third pair, each channel's level-1 current with VR28
//!   or VR29 and the reference's Thevenin source in series, solved by Newton each evaluation,
//!   integrated by fourth-order Runge-Kutta, with the leakages ngspice adds (IC18.a's input
//!   bias, the pads' and channels' junctions through GMIN).
//! - **The outputs**: affine in `env`, from the output network's DC solve (both TL082 halves'
//!   macromodels, every branch), with each jack node's source resistance for a voice that loads
//!   it.
//!
//! Left out: the inverters' and Q20's internal charges (nanoseconds to a microsecond; Q20's
//! storage moves its edge by about a microsecond), and the TL082s' poles (3 MHz).

use super::vco_prep::Net;
use crate::{adapt, calibration::Calibration};
use ms20_circuit::{
    Panel, circuit, devices as md,
    part::{Kind, POT_MIN, Part, Section},
};
use plugin_kit_circuit::{
    dev::{BjtP, Depletion, GMIN},
    run::pnjlim,
};
use std::sync::{Arc, Mutex};

/// Newton iterations before a solve counts a cap.
const NEWTON_CAP: u32 = 60;
/// The collector tables' span, V, and spacing.
const COLLECTOR_FROM: f64 = -0.8;
const COLLECTOR_TO: f64 = 15.8;
const COLLECTOR_STEP: f64 = 0.01;
/// The inverters' transfer table's span and spacing, V.
const TRANSFER_FROM: f64 = -1.0;
const TRANSFER_TO: f64 = 16.0;
const TRANSFER_STEP: f64 = 1e-3;
/// The terminal's drive may move this far, V, before its map is solved again (between solves
/// it is read on its tangent), where its curvature is unknown; elsewhere as far as keeps the
/// tangent's error, half the curvature times the span squared, under [`DRIVE_ERROR`], up to
/// [`DRIVE_SPAN_MAX`].
const DRIVE_SPAN: f64 = 5e-4;
const DRIVE_ERROR: f64 = 1e-7;
const DRIVE_SPAN_MAX: f64 = 5e-3;
/// Heun's rule replaces fourth-order Runge-Kutta for env where a step is under this share of
/// env's local time constant: its local error, a sixth of the share cubed, stays under 5e-9 of
/// the swing a step.
const HEUN_SPAN: f64 = 0.003;
/// Sub-steps of a sample where the gate or `control` moves fast.
const SUBSTEPS: usize = 16;
/// Longest step during Q20's switching transient, s.
const EDGE_STEP: f64 = 2.0e-6;

/// A level-1 MOS channel with W = L, in its own polarity, as ngspice's `mos1load.c` (and the
/// kit's `dev::MosP`) evaluates it: normal mode for vds >= 0, inverse otherwise.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Channel {
    pub beta: f64,
    pub von: f64,
    pub lambda: f64,
}

impl Channel {
    /// The channel of `card`'s N-channel (or, the same magnitudes, its P-channel).
    pub fn of(card: &md::Cmos) -> Self {
        Self {
            beta: card.kp,
            von: card.vto,
            lambda: card.lambda,
        }
    }

    fn normal(&self, vgs: f64, vds: f64) -> (f64, f64, f64) {
        let vgst = vgs - self.von;
        if vgst <= 0.0 {
            return (0.0, 0.0, 0.0);
        }
        let betap = self.beta * (1.0 + self.lambda * vds);
        if vgst <= vds {
            (
                betap * vgst * vgst * 0.5,
                betap * vgst,
                self.lambda * self.beta * vgst * vgst * 0.5,
            )
        } else {
            (
                betap * vds * (vgst - 0.5 * vds),
                betap * vds,
                betap * (vgst - vds) + self.lambda * self.beta * vds * (vgst - 0.5 * vds),
            )
        }
    }

    /// The drain current and its derivatives in vgs and vds.
    #[inline]
    pub fn current(&self, vgs: f64, vds: f64) -> (f64, f64, f64) {
        if vds >= 0.0 {
            self.normal(vgs, vds)
        } else {
            let (f, fg, fd) = self.normal(vgs - vds, -vds);
            (-f, -fg, fg + fd)
        }
    }
}

/// A function tabulated on a uniform grid with its slopes, read by cubic Hermite
/// interpolation (and linearly beyond its ends).
#[derive(Debug, Clone)]
pub struct Table {
    x0: f64,
    dx: f64,
    y: Vec<f64>,
    d: Vec<f64>,
}

impl Table {
    /// The table of `f` (value and slope) from `x0` by `dx`, `n` points.
    fn of(
        x0: f64,
        dx: f64,
        n: usize,
        mut f: impl FnMut(f64) -> Result<(f64, f64), String>,
    ) -> Result<Self, String> {
        let (mut y, mut d) = (Vec::with_capacity(n), Vec::with_capacity(n));
        for k in 0..n {
            let (v, s) = f(x0 + k as f64 * dx)?;
            if !v.is_finite() || !s.is_finite() {
                return Err("non-finite table entry".into());
            }
            y.push(v);
            d.push(s);
        }
        Ok(Self { x0, dx, y, d })
    }

    /// The table of values `y` with slopes by central differences (one-sided at the ends).
    fn of_values(x0: f64, dx: f64, y: Vec<f64>) -> Self {
        let n = y.len();
        let d = (0..n)
            .map(|k| {
                if k == 0 {
                    (y[1] - y[0]) / dx
                } else if k == n - 1 {
                    (y[n - 1] - y[n - 2]) / dx
                } else {
                    (y[k + 1] - y[k - 1]) / (2.0 * dx)
                }
            })
            .collect();
        Self { x0, dx, y, d }
    }

    /// The value and slope at `x`.
    #[inline]
    pub fn eval(&self, x: f64) -> (f64, f64) {
        let n = self.y.len();
        let f = (x - self.x0) / self.dx;
        if f <= 0.0 {
            return (self.y[0] + self.d[0] * (x - self.x0), self.d[0]);
        }
        let k = f as usize;
        if k >= n - 1 {
            let xe = self.x0 + (n - 1) as f64 * self.dx;
            return (self.y[n - 1] + self.d[n - 1] * (x - xe), self.d[n - 1]);
        }
        let t = f - k as f64;
        let (y0, y1) = (self.y[k], self.y[k + 1]);
        let (m0, m1) = (self.d[k] * self.dx, self.d[k + 1] * self.dx);
        let t2 = t * t;
        let t3 = t2 * t;
        let v = (2.0 * t3 - 3.0 * t2 + 1.0) * y0
            + (t3 - 2.0 * t2 + t) * m0
            + (-2.0 * t3 + 3.0 * t2) * y1
            + (t3 - t2) * m1;
        let s = ((6.0 * t2 - 6.0 * t) * y0
            + (3.0 * t2 - 4.0 * t + 1.0) * m0
            + (-6.0 * t2 + 6.0 * t) * y1
            + (3.0 * t2 - 2.0 * t) * m1)
            / self.dx;
        (v, s)
    }
}

/// An unbuffered CMOS inverter's output at input `vin` on `vdd`, unloaded (N and P channels of
/// equal magnitude), and its slope: a safeguarded Newton on the output.
pub fn inverter(ch: &Channel, vdd: f64, vin: f64) -> Result<(f64, f64), String> {
    // F(vo) = Ip - In, decreasing in vo.
    let f = |vo: f64| {
        let (ip, gp, dp) = ch.current(vdd - vin, vdd - vo);
        let (inn, gn, dn) = ch.current(vin, vo);
        (ip - inn, -dp - dn, -gp - gn)
    };
    let (mut lo, mut hi) = (-1.0, vdd + 1.0);
    let mut vo = 0.5 * vdd;
    for _ in 0..200 {
        let (r, dr, _) = f(vo);
        if r > 0.0 {
            lo = vo;
        } else {
            hi = vo;
        }
        let mut next = if dr < 0.0 { vo - r / dr } else { f64::NAN };
        if !(next > lo && next < hi) {
            next = 0.5 * (lo + hi);
        }
        if (next - vo).abs() < 1e-13 || hi - lo < 1e-13 {
            let (_, dr, dvin) = f(next);
            return Ok((next, -dvin / dr));
        }
        vo = next;
    }
    Err("inverter transfer capped".into())
}

/// The data every EG1 of one card and one trigger network shares.
#[derive(Debug)]
struct Shared {
    key: Vec<u64>,
    /// `control` at the first inverter's gate: two inverters in series.
    transfer: Table,
    /// The current Q20's collector node takes from outside at each collector voltage, A: with no
    /// key (Q20 on) and with a key held (Q20 off).
    up: Table,
    down: Table,
    /// The trigger level at which the unloaded collector stands at half the rail, V.
    threshold: f64,
}

static SHARED: Mutex<Vec<Arc<Shared>>> = Mutex::new(Vec::new());

fn value(parts: &[Part], name: &str) -> Result<f64, String> {
    parts
        .iter()
        .find(|p| p.refdes == name)
        .and_then(|p| match p.kind {
            Kind::R(v) | Kind::C(v) | Kind::Ce(v) => Some(v),
            _ => None,
        })
        .ok_or_else(|| format!("missing {name}"))
}

fn track(parts: &[Part], name: &str) -> Result<f64, String> {
    parts
        .iter()
        .find(|p| p.refdes == name)
        .and_then(|p| match p.kind {
            Kind::Rheostat { r, .. } => Some(r),
            _ => None,
        })
        .ok_or_else(|| format!("missing rheostat {name}"))
}

fn subset(parts: &[Part], names: &[&str]) -> Vec<Part> {
    parts
        .iter()
        .filter(|p| names.contains(&p.refdes.as_str()))
        .cloned()
        .collect()
}

/// A rheostat's resistance at electrical fraction `pos`, as the netlist writes it.
fn rheostat(r: f64, pos: f64) -> Result<f64, String> {
    if !pos.is_finite() || !(0.0..=1.0).contains(&pos) {
        return Err("control fraction outside 0 to 1".into());
    }
    Ok((r * pos).max(POT_MIN))
}

/// The supply rail `vp`, V.
fn vdd() -> f64 {
    circuit::RAILS
        .iter()
        .find(|r| r.0 == "vp")
        .map(|r| r.1)
        .unwrap_or(15.0)
}

const TRIGGER_PARTS: [&str; 7] = ["R158", "D24", "D23", "Q20", "R157", "R156", "R155"];

impl Shared {
    fn get(parts: &[Part], card: &md::Cmos, levels: (f64, f64)) -> Result<Arc<Self>, String> {
        let mut key: Vec<u64> = vec![
            card.kp.to_bits(),
            card.vto.to_bits(),
            card.lambda.to_bits(),
            levels.0.to_bits(),
            levels.1.to_bits(),
        ];
        let trigger = subset(parts, &TRIGGER_PARTS);
        if trigger.len() != TRIGGER_PARTS.len() {
            return Err("missing a trigger part".into());
        }
        key.extend(format!("{trigger:?}").bytes().map(u64::from));
        let mut cache = SHARED.lock().map_err(|_| "EG1 cache poisoned")?;
        if let Some(s) = cache.iter().find(|s| s.key == key) {
            return Ok(s.clone());
        }
        let ch = Channel::of(card);
        let v = vdd();
        let n = ((TRANSFER_TO - TRANSFER_FROM) / TRANSFER_STEP).round() as usize + 1;
        let transfer = Table::of(TRANSFER_FROM, TRANSFER_STEP, n, |g| {
            let (a, da) = inverter(&ch, v, g)?;
            let (b, db) = inverter(&ch, v, a)?;
            Ok((b, db * da))
        })?;
        let r155 = value(&trigger, "R155")?;
        let collector = |level: f64| -> Result<Table, String> {
            let mut net = Net::of_parts(Section::Eg1, &trigger)?;
            net.fix("eg1_trigger", level)?;
            let n = ((COLLECTOR_TO - COLLECTOR_FROM) / COLLECTOR_STEP).round() as usize + 1;
            let kc = net.index("eg1_trigger_collector").ok_or("no collector")?;
            let ki = net.index("Q20:0").ok_or("no Q20 collector resistance")?;
            let rc = md::Q2SC1685S.rc;
            let mut guess: Vec<f64> = Vec::new();
            let mut y = Vec::with_capacity(n);
            for k in 0..n {
                let vc = COLLECTOR_FROM + k as f64 * COLLECTOR_STEP;
                net.fix("eg1_trigger_collector", vc)?;
                let x = net.dc(&guess)?;
                let ic = (x[kc] - x[ki]) / rc;
                y.push(ic - (v - vc) / r155);
                guess = x;
            }
            Ok(Table::of_values(COLLECTOR_FROM, COLLECTOR_STEP, y))
        };
        let up = collector(levels.0)?;
        let down = collector(levels.1)?;
        // The unloaded collector's voltage at a trigger level, and the level at half the rail.
        let open = |level: f64| -> Result<f64, String> {
            let mut net = Net::of_parts(Section::Eg1, &trigger)?;
            net.fix("eg1_trigger", level)?;
            let x = net.dc(&[])?;
            Ok(x[net.index("eg1_trigger_collector").ok_or("no collector")?])
        };
        let (mut lo, mut hi) = (levels.1.min(levels.0), levels.0.max(levels.1));
        if (open(lo)? - 0.5 * v) * (open(hi)? - 0.5 * v) >= 0.0 {
            return Err("the trigger levels do not switch Q20".into());
        }
        let low_side = open(lo)? > 0.5 * v;
        for _ in 0..60 {
            let mid = 0.5 * (lo + hi);
            if (open(mid)? > 0.5 * v) == low_side {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let s = Arc::new(Self {
            key,
            transfer,
            up,
            down,
            threshold: 0.5 * (lo + hi),
        });
        cache.push(s.clone());
        Ok(s)
    }
}

/// The S-trigger's two levels, V: no key and a key held (the lab's bench: 5 and 0 V).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TriggerLevels {
    pub up: f64,
    pub down: f64,
}

impl Default for TriggerLevels {
    fn default() -> Self {
        Self { up: 5.0, down: 0.0 }
    }
}

/// One output node, affine in `env`: `open = a env + b` V with nothing connected, and its
/// source resistance, ohm (zero for an op-amp's own output).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Node {
    pub a: f64,
    pub b: f64,
    pub r: f64,
}

impl Node {
    #[inline]
    pub fn at(&self, env: f64) -> f64 {
        self.a * env + self.b
    }
    /// The node's voltage with a load of `g` siemens to `v` volts.
    pub fn loaded(&self, env: f64, g: f64, v: f64) -> f64 {
        (self.at(env) + self.r * g * v) / (1.0 + self.r * g)
    }
}

/// EG1's output nodes, as `patches.rs` names them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Outputs {
    /// IC18.a's output.
    pub buffer: Node,
    /// IC18.b's output.
    pub negative: Node,
    /// EG1 REVERSE OUT (J11).
    pub reverse: Node,
    /// The total modulation's EG1 input (J6's normal).
    pub vco: Node,
    /// EG1 OUT (J12).
    pub j12: Node,
    /// The modulation VCA's control (J15's normal).
    pub mvca: Node,
}

/// One sample's outputs (each node with nothing connected).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Output {
    pub env: f64,
    pub buffer: f64,
    pub negative: f64,
    pub reverse: f64,
    pub vco: f64,
    pub j12: f64,
    pub mvca: f64,
    /// IC19's `control` (diagnostic).
    pub control: f64,
}

/// A switching event, timed within the sample.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// The trigger turns Q20 off (a key pressed).
    KeyDown,
    /// The trigger turns Q20 on (the key released).
    KeyUp,
    /// `control` rises through half the rail: the delay has ended, the attack starts.
    AttackOn,
    /// `control` falls through half the rail: the release starts.
    AttackOff,
}

/// Work and caps (required zero).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counters {
    pub newton: u64,
    /// The iterations by solve.
    pub newton_terminal: u64,
    pub newton_gate: u64,
    pub newton_channel: u64,
    pub substeps: u64,
    pub events: u64,
    pub capped: u64,
    /// The caps by solve: the terminal's map, the gate's step, a channel's current.
    pub capped_terminal: u64,
    pub capped_gate: u64,
    pub capped_channel: u64,
}

/// Q20's trigger network with junction and diffusion charges, integrated across key edges.
#[derive(Debug, Clone)]
struct Q20Net {
    r158: f64,
    r157: f64,
    r156: f64,
    r155: f64,
    q: BjtP,
    depletion: Depletion,
    tt: f64,
    vt: f64,
    crit_q: f64,
    crit_d: f64,
    levels: TriggerLevels,
}

impl Q20Net {
    fn new(parts: &[Part], levels: TriggerLevels) -> Result<Self, String> {
        let model = |name: &str| -> Result<&str, String> {
            match &parts
                .iter()
                .find(|p| p.refdes == name)
                .ok_or_else(|| format!("missing {name}"))?
                .kind
            {
                Kind::Q(m) | Kind::D(m) => Ok(m),
                _ => Err(format!("wrong device {name}")),
            }
        };
        let bjt_name = model("Q20")?;
        let lib = adapt::circuit().library;
        let q_card = lib
            .bjts
            .iter()
            .find(|m| m.name == bjt_name)
            .ok_or("missing Q20 card")?;
        let q = BjtP::new(q_card);
        let d_name = model("D24")?;
        if model("D23")? != d_name {
            return Err("D23 and D24 must share one card".into());
        }
        let d_card = md::DIODES
            .iter()
            .copied()
            .find(|d| d.name == d_name)
            .ok_or("missing trigger diode card")?;
        let vt = plugin_kit_circuit::dev::vt();
        let nvt = d_card.n * vt;
        Ok(Self {
            r158: value(parts, "R158")?,
            r157: value(parts, "R157")?,
            r156: value(parts, "R156")?,
            r155: value(parts, "R155")?,
            q,
            depletion: Depletion::new(d_card.cjo, 1.0, 0.5),
            tt: d_card.tt,
            vt,
            crit_q: vt * libm::log(vt / (std::f64::consts::SQRT_2 * q_card.is)),
            crit_d: nvt * libm::log(nvt / (std::f64::consts::SQRT_2 * d_card.is)),
            levels,
        })
    }
}

/// Solve a 4 by 4 system by Gaussian elimination with partial pivoting.
fn solve4(mut m: [[f64; 4]; 4], mut rhs: [f64; 4]) -> Option<[f64; 4]> {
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
            return None;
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
    dx.iter().all(|v| v.is_finite()).then_some(dx)
}

#[inline]
fn phi1(z: f64) -> f64 {
    if z.abs() < 1e-6 {
        1.0 + z * (0.5 + z / 6.0)
    } else {
        libm::expm1(z) / z
    }
}

#[inline]
fn phi2(z: f64) -> f64 {
    if z.abs() < 1e-4 {
        0.5 + z * (1.0 / 6.0 + z * (1.0 / 24.0 + z / 120.0))
    } else {
        (libm::expm1(z) - z) / (z * z)
    }
}

/// The panel's resistances and the constants they set.
#[derive(Debug, Clone, Copy)]
struct Controls {
    r27: f64,
    r28: f64,
    /// VR29 plus the reference's source resistance.
    r29: f64,
    /// RK4 steps' longest length, s.
    h_env: f64,
}

#[derive(Debug, Clone)]
pub struct Eg1 {
    shared: Arc<Shared>,
    h: f64,
    vdd: f64,
    ch: Channel,
    // The delay network.
    r194: f64,
    c39: f64,
    rprot: f64,
    rleak: f64,
    cin: f64,
    a_x: f64,
    a_t: f64,
    a_g: f64,
    k_y: f64,
    k_t: f64,
    k_g: f64,
    k_i: f64,
    d_is: f64,
    d_nvt: f64,
    d_rs: f64,
    // The envelope.
    c38: f64,
    vref: f64,
    rref: f64,
    ib: f64,
    tracks: [f64; 3],
    controls: Controls,
    outputs: Outputs,
    /// IC18.a's and IC18.b's closed-loop time constants (the macromodel's pole), s.
    tau_b: f64,
    tau_n: f64,
    /// env's slope at the end of the last step, V/s.
    slope: f64,
    /// `control` when env was last integrated.
    settled_at: f64,
    // State.
    pub time: f64,
    key: bool,
    y: f64,
    g: f64,
    /// `control` at `g`.
    t: f64,
    /// The delay network stood still over the last sample (it is skipped until the key or
    /// the panel changes).
    still: bool,
    env: f64,
    trigger: f64,
    /// Warm starts: D25's junction voltage, the collector, the channels' currents.
    u: f64,
    c: f64,
    i_n: f64,
    i_p: f64,
    /// Where each channel's current was last solved (env, control) and its slopes there, for
    /// the next solve's first-order start.
    at_n: [f64; 4],
    at_p: [f64; 4],
    /// The terminal's map at the last solve: its drive, voltage and slope, and whether it holds
    /// (for the present key state and DELAY).
    drive: f64,
    drive_x: f64,
    drive_slope: f64,
    drive_valid: bool,
    /// The map's curvature from the last two solves (NaN: unknown) and the span it allows.
    drive_curve: f64,
    drive_span: f64,
    /// Q20's trigger network and dynamic edge state ([pullup, diode, base, collector]).
    q20: Q20Net,
    edge_active: bool,
    edge_time: f64,
    q20_s: [f64; 4],
    q20_s_prev: [f64; 4],
    q20_q_prev: Option<([f64; 4], f64)>,
    // Cached no-key rest state for zero-allocation real-time resets.
    rest_y: f64,
    rest_g: f64,
    rest_t: f64,
    rest_env: f64,
    pub counters: Counters,
    pub events: Option<Vec<(f64, Event)>>,
}

impl Eg1 {
    /// EG1 at the electrical `panel` in `cal`, at `rate` Hz, with the bench's trigger levels,
    /// settled with no key.
    pub fn new(panel: &Panel, cal: &Calibration, rate: f64) -> Result<Self, String> {
        Self::with_levels(panel, cal, rate, TriggerLevels::default())
    }

    /// As [`Eg1::new`] with the trigger's levels `levels`.
    pub fn with_levels(
        panel: &Panel,
        cal: &Calibration,
        rate: f64,
        levels: TriggerLevels,
    ) -> Result<Self, String> {
        if !rate.is_finite() || rate < 1000.0 {
            return Err("invalid rate".into());
        }
        for v in [panel.eg1.delay, panel.eg1.attack, panel.eg1.release] {
            if !v.is_finite() || !(0.0..=1.0).contains(&v) {
                return Err("an EG1 control outside 0 to 1".into());
            }
        }
        let parts = cal.parts(&[Section::Eg1], panel)?;
        let card = md::CMOS
            .iter()
            .copied()
            .find(|m| m.name == "CD4007")
            .ok_or("missing CD4007")?;
        let shared = Shared::get(&parts, card, (levels.up, levels.down))?;
        let (r194, r167, r166) = (
            value(&parts, "R194")?,
            value(&parts, "R167")?,
            value(&parts, "R166")?,
        );
        let (rprot, rleak, cin) = (card.protection_r, 1e12, card.cin);
        let gp = 1.0 / r167 + 1.0 / r166 + 1.0 / rprot;
        let (a_x, a_t, a_g) = (1.0 / r167 / gp, 1.0 / r166 / gp, 1.0 / rprot / gp);
        let dd = 1.0 / r194 + (1.0 - a_x) / r167;
        let d25 = md::D1S1555;
        let (r159, r160) = (value(&parts, "R159")?, value(&parts, "R160")?);
        let v = vdd();
        let tl082 = md::OATL082;
        let outputs = Self::outputs(&parts)?;
        // The macromodel's dominant pole, Cx / gm = 1 / (2 pi gbw), in each closed loop: the
        // follower's (1 + 1 / a0), the inverter's noise gain (R162 + R163) / R163.
        let pole = 1.0 / (2.0 * std::f64::consts::PI * tl082.gbw);
        let (r162, r163) = (value(&parts, "R162")?, value(&parts, "R163")?);
        let noise = (r162 + r163) / r163;
        let tau_b = pole / (1.0 + 1.0 / tl082.a0);
        let tau_n = pole * noise / (1.0 + noise / tl082.a0);
        let mut s = Self {
            shared,
            h: 1.0 / rate,
            vdd: v,
            ch: Channel::of(card),
            r194,
            c39: value(&parts, "C39")?,
            rprot,
            rleak,
            cin,
            a_x,
            a_t,
            a_g,
            k_y: 1.0 / (r194 * dd),
            k_t: a_t / (r167 * dd),
            k_g: a_g / (r167 * dd),
            k_i: 1.0 / dd,
            d_is: d25.is,
            d_nvt: d25.n * plugin_kit_circuit::dev::vt(),
            d_rs: d25.rs,
            c38: value(&parts, "C38")?,
            vref: v * r160 / (r159 + r160),
            rref: r159 * r160 / (r159 + r160),
            ib: tl082.ib,
            tracks: [
                track(&parts, "VR27")?,
                track(&parts, "VR28")?,
                track(&parts, "VR29")?,
            ],
            controls: Controls {
                r27: 1.0,
                r28: 1.0,
                r29: 1.0,
                h_env: 1.0,
            },
            outputs,
            tau_b,
            tau_n,
            slope: 0.0,
            settled_at: f64::NAN,
            time: 0.0,
            key: false,
            y: 0.0,
            g: 0.0,
            t: 0.0,
            still: false,
            env: 0.0,
            trigger: levels.up,
            u: 0.0,
            c: 0.0,
            i_n: 0.0,
            i_p: 0.0,
            at_n: [f64::NAN; 4],
            at_p: [f64::NAN; 4],
            drive: 0.0,
            drive_x: 0.0,
            drive_slope: 0.0,
            drive_valid: false,
            drive_curve: f64::NAN,
            drive_span: DRIVE_SPAN,
            q20: Q20Net::new(&parts, levels)?,
            edge_active: false,
            edge_time: 0.0,
            q20_s: [0.0; 4],
            q20_s_prev: [0.0; 4],
            q20_q_prev: None,
            rest_y: 0.0,
            rest_g: 0.0,
            rest_t: 0.0,
            rest_env: 0.0,
            counters: Counters::default(),
            events: None,
        };
        s.set_panel(panel)?;
        s.rest()?;
        s.rest_y = s.y;
        s.rest_g = s.g;
        s.rest_t = s.t;
        s.rest_env = s.env;
        Ok(s)
    }

    /// The output network's affine maps and source resistances, from its DC solve.
    fn outputs(parts: &[Part]) -> Result<Outputs, String> {
        let names = [
            "IC18.a", "IC18.b", "R163", "R162", "R164", "R165", "R1", "R2", "R19", "R18", "R20",
            "R21",
        ];
        let sub = subset(parts, &names);
        if sub.len() != names.len() {
            return Err("missing an output part".into());
        }
        let nodes = [
            "eg1_buffer",
            "eg1_negative",
            "eg1_reverse",
            "eg1_vco",
            "eg1_j12",
            "eg1_mvca",
        ];
        let solve = |env: f64, probe: Option<(&str, f64)>| -> Result<Vec<f64>, String> {
            let mut net = Net::of_parts(Section::Eg1, &sub)?;
            net.fix("eg1_env", env)?;
            if let Some((n, i)) = probe {
                net.inject(n, i)?;
            }
            let x = net.dc(&[])?;
            nodes
                .iter()
                .map(|n| net.index(n).map(|k| x[k]).ok_or(format!("missing {n}")))
                .collect()
        };
        let (lo, hi, mid) = (solve(0.0, None)?, solve(10.0, None)?, solve(5.0, None)?);
        let mut out = [Node {
            a: 0.0,
            b: 0.0,
            r: 0.0,
        }; 6];
        for k in 0..6 {
            let (a, b) = ((hi[k] - lo[k]) / 10.0, lo[k]);
            if (a * 5.0 + b - mid[k]).abs() > 1e-9 {
                return Err(format!("{} is not affine in env", nodes[k]));
            }
            // Drawing 10 uA: the source resistance.
            let drawn = solve(5.0, Some((nodes[k], 10e-6)))?;
            out[k] = Node {
                a,
                b,
                r: ((mid[k] - drawn[k]) / 10e-6).max(0.0),
            };
        }
        Ok(Outputs {
            buffer: out[0],
            negative: out[1],
            reverse: out[2],
            vco: out[3],
            j12: out[4],
            mvca: out[5],
        })
    }

    /// The output nodes' maps.
    pub fn output_nodes(&self) -> &Outputs {
        &self.outputs
    }

    /// The trigger level at which the key state changes, V.
    pub fn trigger_threshold(&self) -> f64 {
        self.shared.threshold
    }

    /// Applies an electrical panel's DELAY, ATTACK and RELEASE (no allocation).
    pub fn set_panel(&mut self, panel: &Panel) -> Result<(), String> {
        let r27 = rheostat(self.tracks[0], panel.eg1.delay)?;
        let r28 = rheostat(self.tracks[1], panel.eg1.attack)?;
        let r29 = rheostat(self.tracks[2], panel.eg1.release)? + self.rref;
        // The fastest envelope time constant: the channel's resistance at full drive with
        // the shorter series resistance.
        let ron = 1.0 / (self.ch.beta * (self.vdd - self.ch.von));
        let tau = (ron + r28.min(r29)) * self.c38;
        self.controls = Controls {
            r27,
            r28,
            r29,
            h_env: tau / 16.0,
        };
        self.drive_valid = false;
        self.still = false;
        Ok(())
    }

    /// Records events from now on.
    pub fn record_events(&mut self) {
        self.events = Some(Vec::new());
    }

    /// `control` and its slope at gate voltage `g`.
    #[inline]
    fn control(&self, g: f64) -> (f64, f64) {
        self.shared.transfer.eval(g)
    }

    /// D25's current at junction voltage `u` with GMIN, and its slope.
    #[inline]
    fn diode(&self, u: f64) -> (f64, f64) {
        let e = ((u / self.d_nvt).min(80.0)).exp();
        (
            self.d_is * (e - 1.0) + GMIN * u,
            self.d_is * e / self.d_nvt + GMIN,
        )
    }

    /// Trigger diode (D23 or D24): charge, capacitance, current, conductance at junction `v`.
    #[inline]
    fn trig_diode(&self, v: f64) -> (f64, f64, f64, f64) {
        let (q, cj) = self.q20.depletion.qc(v);
        let (i, g) = self.diode(v);
        (q + self.q20.tt * i, cj + self.q20.tt * g, i, g)
    }

    /// Delay branch current `ib` entering Q20's collector from the terminal at `w = z - c`,
    /// and its slope `dib/dw >= 0` (the conductance seen by the collector).
    fn delay_branch(&mut self, w: f64) -> (f64, f64) {
        let r27 = self.controls.r27;
        let k_i = self.k_i;
        let a = 1.0 + k_i / r27;
        if w <= 0.1 {
            // D25 reverse-biased or tiny (< 15 nA): exact linear branch.
            let g = 1.0 / (r27 + k_i);
            return (w * g, g);
        }
        let b = a * self.d_rs + k_i;
        let mut u = self.u.clamp(0.0, 0.9);
        let mut converged = false;
        let (mut id, mut gd) = (0.0, 0.0);
        for _ in 0..NEWTON_CAP {
            self.counters.newton += 1;
            self.counters.newton_terminal += 1;
            (id, gd) = self.diode(u);
            let f = a * u + b * id - w;
            let df = a + b * gd;
            let du = -f / df;
            let target = u + du;
            let base = u.max(0.3);
            let step = if target > base {
                base + (target - base).min(0.1) - u
            } else {
                du
            };
            u += step;
            if step.abs() < 1e-12 {
                (id, gd) = self.diode(u);
                converged = true;
                break;
            }
        }
        if !converged || !u.is_finite() {
            self.counters.capped += 1;
            self.counters.capped_terminal += 1;
        }
        self.u = u;
        let df = a + b * gd;
        let v = u + self.d_rs * id;
        let ib = v / r27 + id;
        let dib_du = (1.0 + self.d_rs * gd) / r27 + gd;
        (ib, dib_du / df)
    }

    /// Q20 trigger-network charges at state `s = [p, d, b, c]` and trigger voltage `trig`.
    #[inline]
    fn q20_charges(&self, s: &[f64; 4], trig: f64) -> [f64; 4] {
        let (q24, ..) = self.trig_diode(s[0] - trig);
        let (q23, ..) = self.trig_diode(s[0] - s[1]);
        let mut o = [0.0; 4];
        let mut j = [0.0; 8];
        self.q20.q.eval(&[s[2], s[2] - s[3]], &mut o, &mut j);
        [q24 + q23, -q23, o[2] + o[3], -o[3]]
    }

    /// Q20 trigger-network residual and 4x4 Jacobian at state `s`, drive `z`, trigger `trig`,
    /// time-rate weights `(a0, a1, a2, h, q_now, q_old)` (`dc` drops charge rates).
    #[allow(clippy::too_many_arguments)]
    fn q20_eval(
        &mut self,
        s: &[f64; 4],
        trig: f64,
        z: f64,
        h: f64,
        a0: f64,
        a1: f64,
        a2: f64,
        q_now: &[f64; 4],
        q_old: &[f64; 4],
        dc: bool,
    ) -> ([f64; 4], [[f64; 4]; 4], f64) {
        let dt = if dc { 0.0 } else { a0 / h };
        let (q24, c24, i24, g24) = self.trig_diode(s[0] - trig);
        let (q23, c23, i23, g23) = self.trig_diode(s[0] - s[1]);
        let mut o = [0.0; 4];
        let mut j = [0.0; 8];
        self.q20.q.eval(&[s[2], s[2] - s[3]], &mut o, &mut j);
        let (ib, g_ext) = self.delay_branch(z - s[3]);
        let q = [q24 + q23, -q23, o[2] + o[3], -o[3]];
        let rate = |i: usize| {
            if dc {
                0.0
            } else {
                (q[i] * a0 + q_now[i] * a1 + q_old[i] * a2) / h
            }
        };
        let (r158, r157, r156, r155) = (self.q20.r158, self.q20.r157, self.q20.r156, self.q20.r155);
        let r = [
            rate(0) + (s[0] - self.vdd) / r158 + i24 + i23,
            rate(1) - i23 + (s[1] - s[2]) / r157,
            rate(2) + (s[2] - s[1]) / r157 + s[2] / r156 + o[1],
            rate(3) + (s[3] - self.vdd) / r155 + o[0] - ib,
        ];
        let m = [
            [
                dt * (c24 + c23) + 1.0 / r158 + g24 + g23,
                -dt * c23 - g23,
                0.0,
                0.0,
            ],
            [
                -dt * c23 - g23,
                dt * c23 + g23 + 1.0 / r157,
                -1.0 / r157,
                0.0,
            ],
            [
                0.0,
                -1.0 / r157,
                dt * (j[4] + j[5] + j[6] + j[7]) + 1.0 / r157 + 1.0 / r156 + j[2] + j[3],
                -dt * (j[5] + j[7]) - j[3],
            ],
            [
                0.0,
                0.0,
                -dt * (j[6] + j[7]) + j[0] + j[1],
                dt * j[7] + 1.0 / r155 - j[1] + g_ext,
            ],
        ];
        (r, m, ib)
    }

    /// One implicit step (BDF2 or backward Euler, or DC when `dc` is true) of Q20's trigger
    /// network over `h` with trigger moving from `prev` to `trig` and delay drive `z`.
    /// Returns `(next_state, terminal_x, max_charge_rate)`.
    fn q20_step(&mut self, h: f64, prev: f64, trig: f64, z: f64, dc: bool) -> ([f64; 4], f64, f64) {
        let q_now = self.q20_charges(&self.q20_s, prev);
        let (a0, a1, a2, q_old) = match self.q20_q_prev {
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
        let mut s = self.q20_s;
        if let (Some((_, h_old)), false) = (self.q20_q_prev, dc) {
            let w = (h / h_old).min(2.0);
            for (si, (&cur, &prev)) in s
                .iter_mut()
                .zip(self.q20_s.iter().zip(self.q20_s_prev.iter()))
            {
                *si += (cur - prev) * w;
            }
        }
        let vt = self.q20.vt;
        let crit_q = self.q20.crit_q;
        let nvt = self.d_nvt;
        let crit_d = self.q20.crit_d;
        let mut converged = false;
        let mut ib_final = 0.0;
        for it in 0..NEWTON_CAP {
            self.counters.newton += 1;
            self.counters.newton_terminal += 1;
            let (r, m, ib) = self.q20_eval(&s, trig, z, h, a0, a1, a2, &q_now, &q_old, dc);
            ib_final = ib;
            let Some(dx) = solve4(m, r.map(|v| -v)) else {
                break;
            };
            let old = s;
            for i in 0..4 {
                s[i] += dx[i].clamp(-2.0, 2.0);
            }
            let v24 = pnjlim(s[0] - trig, old[0] - trig, nvt, crit_d).0;
            s[0] = trig + v24;
            let v23 = pnjlim(s[0] - s[1], old[0] - old[1], nvt, crit_d).0;
            s[1] = s[0] - v23;
            let vbe = pnjlim(s[2], old[2], vt, crit_q).0;
            let vbc = pnjlim(s[2] - s[3], old[2] - old[3], vt, crit_q).0;
            s[2] = vbe;
            s[3] = vbe - vbc;
            if it > 0 && dx.iter().all(|v| v.abs() < 1e-8) {
                converged = true;
                break;
            }
        }
        if !converged || !s.iter().all(|v| v.is_finite()) {
            self.counters.capped += 1;
            self.counters.capped_terminal += 1;
        }
        let q1 = self.q20_charges(&s, trig);
        let max_rate = if dc {
            0.0
        } else {
            (0..4)
                .map(|i| ((q1[i] * a0 + q_now[i] * a1 + q_old[i] * a2) / h).abs())
                .fold(0.0f64, f64::max)
        };
        if !dc {
            self.q20_q_prev = Some((q_now, h));
            self.q20_s_prev = self.q20_s;
        }
        self.q20_s = s;
        let x = z - self.k_i * ib_final;
        (s, x, max_rate)
    }

    /// Initializes Q20's dynamic state at the DC operating point for `(trig, z)`.
    fn enter_edge(&mut self, trig: f64, z: f64) {
        let on = trig >= self.shared.threshold;
        self.q20_s = if on {
            [4.3, 3.6, 0.65, self.c.clamp(0.0, self.vdd)]
        } else {
            [trig + 0.65, trig + 0.1, 0.0, self.c.clamp(0.0, self.vdd)]
        };
        self.q20_s_prev = self.q20_s;
        self.q20_q_prev = None;
        let (s, _, _) = self.q20_step(1.0, trig, trig, z, true);
        self.q20_s = s;
        self.q20_s_prev = s;
        self.q20_q_prev = None;
        self.edge_active = true;
        self.edge_time = 0.0;
        self.drive_valid = false;
        self.still = false;
    }

    /// The delay network's terminal: given C39 `y`, `control` `t` and gate `g` in key state
    /// `key`, the terminal voltage. It depends on them only through the drive
    /// `z = k_y y + k_t t + k_g g`; its map `x(z)` (VR27 and D25 into Q20's collector) is solved
    /// by Newton on D25's junction voltage and the collector voltage, and read on its tangent
    /// while the drive stays within [`DRIVE_SPAN`] of the last solve.
    fn terminal(&mut self, y: f64, t: f64, g: f64, key: bool) -> f64 {
        let z = self.k_y * y + self.k_t * t + self.k_g * g;
        if self.drive_valid && (z - self.drive).abs() <= self.drive_span {
            return self.drive_x + self.drive_slope * (z - self.drive);
        }
        let (x, slope) = self.solve_terminal(z, key);
        // The curvature from this solve and the last (on the same map), and the span it allows.
        if self.drive_valid && (z - self.drive).abs() > 1e-9 {
            let curve = (slope - self.drive_slope) / (z - self.drive);
            // The larger of the last two, so a growing bend is not outrun.
            let c = if self.drive_curve.is_nan() {
                curve.abs()
            } else {
                curve.abs().max(self.drive_curve)
            };
            self.drive_curve = curve.abs();
            self.drive_span = if c > 0.0 {
                libm::sqrt(2.0 * DRIVE_ERROR / c).clamp(DRIVE_SPAN, DRIVE_SPAN_MAX)
            } else {
                DRIVE_SPAN_MAX
            };
        } else {
            self.drive_curve = f64::NAN;
            self.drive_span = DRIVE_SPAN;
        }
        (self.drive, self.drive_x, self.drive_slope, self.drive_valid) = (z, x, slope, true);
        x
    }

    /// The terminal's map at drive `z` and its slope dx/dz.
    fn solve_terminal(&mut self, z: f64, key: bool) -> (f64, f64) {
        let (mut u, mut c) = (self.u, self.c);
        let mut converged = false;
        let (mut ib, mut di) = (0.0, 0.0);
        let (mut a11, mut a12, mut a21, mut a22) = (1.0, 0.0, 0.0, 1.0);
        for _ in 0..NEWTON_CAP {
            self.counters.newton += 1;
            self.counters.newton_terminal += 1;
            let ([r1, r2], [[b11, b12], [b21, b22]], i, d) = self.terminal_residual(z, u, c, key);
            (ib, di) = (i, d);
            (a11, a12, a21, a22) = (b11, b12, b21, b22);
            let det = a11 * a22 - a12 * a21;
            let du = (-r1 * a22 + r2 * a12) / det;
            let dc = (-r2 * a11 + r1 * a21) / det;
            // Junction limiting: forward of 0.3 V, at most 0.1 V a step from there.
            let target = u + du;
            let base = u.max(0.3);
            let du = if target > base {
                base + (target - base).min(0.1) - u
            } else {
                du
            };
            u += du;
            c += dc;
            if du.abs() < 1e-12 && dc.abs() < 1e-11 {
                converged = true;
                break;
            }
        }
        if !converged || !u.is_finite() || !c.is_finite() {
            self.counters.capped += 1;
            self.counters.capped_terminal += 1;
        }
        self.u = u;
        self.c = c;
        // d(u, c)/dz from J [du dc] = -[0, 1]; dx/dz = 1 - k_i I'(c) dc/dz.
        let det = a11 * a22 - a12 * a21;
        let dc = -a11 / det;
        let x = z - self.k_i * ib;
        (x, 1.0 - self.k_i * di * dc)
    }

    /// The terminal's residuals at drive `z`, D25's junction voltage `u` and the collector `c`,
    /// their Jacobian in (u, c), the branch current and its slope in `c`:
    /// `r1 = I(c) - v / R27 - Id(u)`, `r2 = z - k_i I(c) - c - v`, `v = u + RS Id(u)`.
    #[inline]
    fn terminal_residual(
        &self,
        z: f64,
        u: f64,
        c: f64,
        key: bool,
    ) -> ([f64; 2], [[f64; 2]; 2], f64, f64) {
        let table = if key {
            &self.shared.down
        } else {
            &self.shared.up
        };
        let r27 = self.controls.r27;
        let (id, gd) = self.diode(u);
        let v = u + self.d_rs * id;
        let dv = 1.0 + self.d_rs * gd;
        let (ib, di) = table.eval(c);
        (
            [ib - v / r27 - id, z - self.k_i * ib - c - v],
            [[-dv / r27 - gd, di], [-dv, -self.k_i * di - 1.0]],
            ib,
            di,
        )
    }

    /// The gate's flow term `phi` (Cin Rprot dg/dt) at gate `g` and terminal `x`, and its slope
    /// in `g`.
    #[inline]
    fn gate_phi(&self, g: f64, x: f64) -> (f64, f64) {
        let leak = self.rprot / self.rleak;
        let (t, dt) = self.control(g);
        (
            self.a_x * x + self.a_t * t + (self.a_g - 1.0) * g - g * leak,
            self.a_t * dt + (self.a_g - 1.0) - leak,
        )
    }

    /// The worst relative difference of each analytic Jacobian from its central difference,
    /// over a spread of operating points: the terminal's, the channels', the gate's, the
    /// inverter's and the tables' slopes.
    pub fn jacobian_errors(&mut self) -> Vec<(&'static str, f64)> {
        let rel = |a: f64, n: f64, scale: f64| (a - n).abs() / n.abs().max(scale);
        let mut out = Vec::new();
        let mut worst = 0.0f64;
        for key in [false, true] {
            for z in [0.5, 3.0, 9.0, 14.0] {
                let (_, _) = self.solve_terminal(z, key);
                for (du0, dc0) in [(0.0, 0.0), (0.05, 0.3), (-0.05, -0.3), (0.2, 1.0)] {
                    let (u, c) = (self.u + du0, self.c + dc0);
                    let (_, j, _, _) = self.terminal_residual(z, u, c, key);
                    let (h_u, h_c) = (1e-7, 1e-6);
                    let (rp, _, _, _) = self.terminal_residual(z, u + h_u, c, key);
                    let (rm, _, _, _) = self.terminal_residual(z, u - h_u, c, key);
                    let (cp, _, _, _) = self.terminal_residual(z, u, c + h_c, key);
                    let (cm, _, _, _) = self.terminal_residual(z, u, c - h_c, key);
                    for i in 0..2 {
                        let du = (rp[i] - rm[i]) / (2.0 * h_u);
                        let dc = (cp[i] - cm[i]) / (2.0 * h_c);
                        worst = worst
                            .max(rel(j[i][0], du, 1e-9))
                            .max(rel(j[i][1], dc, 1e-9));
                    }
                }
            }
        }
        out.push(("terminal", worst));
        let mut worst = 0.0f64;
        for t in [0.0, 5.0, self.vdd] {
            for v in [0.05, 0.5, 3.0, 7.0, 9.9] {
                let (_, d) = self.currents(v, t);
                let h = 1e-6;
                let fp = self.currents(v + h, t).0;
                let fm = self.currents(v - h, t).0;
                worst = worst.max(rel(d, (fp - fm) / (2.0 * h), 1e-12));
            }
        }
        out.push(("channels", worst));
        let mut worst = 0.0f64;
        for g in [3.0, 7.0, 7.43, 7.6, 12.0] {
            let (_, d) = self.gate_phi(g, 8.0);
            let h = 1e-6;
            let n = (self.gate_phi(g + h, 8.0).0 - self.gate_phi(g - h, 8.0).0) / (2.0 * h);
            worst = worst.max(rel(d, n, 1e-9));
        }
        out.push(("gate", worst));
        let mut worst = 0.0f64;
        for vin in [3.0, 7.3, 7.45, 7.55, 7.7, 12.0] {
            let (_, d) = inverter(&self.ch, self.vdd, vin).unwrap_or((f64::NAN, f64::NAN));
            let h = 1e-6;
            let p = inverter(&self.ch, self.vdd, vin + h).map_or(f64::NAN, |v| v.0);
            let m = inverter(&self.ch, self.vdd, vin - h).map_or(f64::NAN, |v| v.0);
            worst = worst.max(rel(d, (p - m) / (2.0 * h), 1e-9));
        }
        out.push(("inverter", worst));
        let mut worst = 0.0f64;
        for (table, xs) in [
            (&self.shared.transfer, [3.0, 7.0, 7.4, 7.6, 12.0]),
            (&self.shared.up, [0.1, 0.3, 2.0, 9.0, 14.5]),
            (&self.shared.down, [0.1, 0.3, 2.0, 9.0, 14.5]),
        ] {
            for x in xs {
                let (_, d) = table.eval(x);
                let h = 1e-7;
                let n = (table.eval(x + h).0 - table.eval(x - h).0) / (2.0 * h);
                worst = worst.max(rel(d, n, 1e-9));
            }
        }
        out.push(("tables", worst));
        let mut worst = 0.0f64;
        let q_now = [1e-11, -1e-11, 2e-11, -1e-11];
        let q_old = [0.8e-11, -0.8e-11, 1.5e-11, -0.8e-11];
        for (trig, z, s0) in [
            (0.0, 2.0, [0.65, 0.2, 0.05, 10.0]),
            (3.7, 8.0, [4.2, 3.5, 0.65, 5.0]),
            (5.0, 12.0, [4.5, 3.8, 0.68, 0.1]),
        ] {
            let (_, m, _) =
                self.q20_eval(&s0, trig, z, 2e-6, 1.5, -2.0, 0.5, &q_now, &q_old, false);
            let h = 1e-7;
            for col in 0..4 {
                let (mut sp, mut sm) = (s0, s0);
                sp[col] += h;
                sm[col] -= h;
                let (rp, ..) =
                    self.q20_eval(&sp, trig, z, 2e-6, 1.5, -2.0, 0.5, &q_now, &q_old, false);
                let (rm, ..) =
                    self.q20_eval(&sm, trig, z, 2e-6, 1.5, -2.0, 0.5, &q_now, &q_old, false);
                for row in 0..4 {
                    let n = (rp[row] - rm[row]) / (2.0 * h);
                    worst = worst.max(rel(m[row][col], n, 1e-9));
                }
            }
        }
        out.push(("q20", worst));
        out
    }

    /// C39's slope at `y`.
    #[inline]
    fn dy(&mut self, y: f64, t: f64, g: f64, key: bool) -> f64 {
        let x = self.terminal(y, t, g, key);
        (x - y) / (self.r194 * self.c39)
    }

    /// Exact linear exponential step of the gate when `control` holds flat at `t0`, for
    /// terminal moving linearly from `x0` to `x1` over `k` s. Returns `Some((g1, t1))` when
    /// `control` stays flat at both ends and does not cross the Schmitt midpoint.
    #[inline]
    fn gate_linear(&self, g0: f64, x0: f64, x1: f64, k: f64) -> Option<(f64, f64)> {
        let (t0, dt0) = self.control(g0);
        if dt0.abs() >= 1e-9 {
            return None;
        }
        let tau = self.cin * self.rprot;
        let leak = self.rprot / self.rleak;
        let lam = (self.a_g - 1.0 - leak) / tau;
        let u0 = (self.a_x * x0 + self.a_t * t0) / tau;
        let u1_k = self.a_x * (x1 - x0) / tau;
        let z = lam * k;
        let g = g0 + (lam * g0 + u0) * k * phi1(z) + u1_k * k * phi2(z);
        let mid = 0.5 * self.vdd;
        if (g - mid) * (g0 - mid) <= 0.0 {
            return None;
        }
        let (t, dt) = self.control(g);
        if dt.abs() < 1e-9 && (t - t0).abs() < 1e-9 {
            Some((g, t))
        } else {
            None
        }
    }

    /// The gate after `k` s from `g0`, the terminal going from `x0` to `x1`, and `control`:
    /// exact linear exponential where `control` is flat; trapezoidal (`trap`, sub-steps) or
    /// backward Euler across the Schmitt transition.
    fn gate(&mut self, g0: f64, x0: f64, x1: f64, k: f64, trap: bool) -> (f64, f64) {
        if let Some(res) = self.gate_linear(g0, x0, x1, k) {
            self.counters.newton += 1;
            self.counters.newton_gate += 1;
            return res;
        }
        let alpha = self.cin * self.rprot / k;
        let leak = self.rprot / self.rleak;
        let (t0, _) = self.control(g0);
        let phi = |s: &Self, g: f64, x: f64| s.gate_phi(g, x);
        let (w, base) = if trap {
            (
                0.5,
                0.5 * (self.a_x * x0 + self.a_t * t0 + (self.a_g - 1.0 - leak) * g0),
            )
        } else {
            (1.0, 0.0)
        };
        let f = |s: &Self, g: f64| {
            let (p, dp) = phi(s, g, x1);
            (alpha * (g - g0) - base - w * p, alpha - w * dp)
        };
        // Newton from g0 where the residual is monotone there; else march along the motion.
        let (r0, d0) = f(self, g0);
        let dir = if r0 < 0.0 { 1.0 } else { -1.0 };
        let mut g = g0;
        let mut ok = false;
        if d0 > 0.0 {
            for _ in 0..NEWTON_CAP {
                self.counters.newton += 1;
                self.counters.newton_gate += 1;
                let (r, d) = f(self, g);
                if d <= 0.0 {
                    break;
                }
                let free = -r / d;
                let step = free.clamp(-0.05, 0.05);
                g += step;
                if step.abs() < 1e-9 {
                    ok = true;
                    break;
                }
            }
        }
        if !ok {
            // The first sign change along the motion, then Illinois regula falsi.
            let (mut a, mut ra) = (g0, r0);
            let mut b = g0;
            let mut rb = r0;
            let mut found = false;
            let mut delta = 1e-4;
            for _ in 0..40 {
                b = a + dir * delta;
                rb = f(self, b).0;
                if (rb > 0.0) != (ra > 0.0) {
                    found = true;
                    break;
                }
                a = b;
                ra = rb;
                delta *= 1.5;
            }
            if !found {
                self.counters.capped += 1;
                self.counters.capped_gate += 1;
                return (g0, self.control(g0).0);
            }
            let mut side = 0i8;
            for _ in 0..NEWTON_CAP {
                self.counters.newton += 1;
                self.counters.newton_gate += 1;
                let mut m = (a * rb - b * ra) / (rb - ra);
                if !m.is_finite() || m <= a.min(b) || m >= a.max(b) {
                    m = 0.5 * (a + b);
                }
                let rm = f(self, m).0;
                if rm == 0.0 || (b - a).abs() < 1e-12 {
                    a = m;
                    b = m;
                    break;
                }
                if (rm > 0.0) == (ra > 0.0) {
                    a = m;
                    ra = rm;
                    if side == -1 {
                        rb *= 0.5;
                    }
                    side = -1;
                } else {
                    b = m;
                    rb = rm;
                    if side == 1 {
                        ra *= 0.5;
                    }
                    side = 1;
                }
            }
            g = 0.5 * (a + b);
        }
        (g, self.control(g).0)
    }

    /// The channels' currents into `env` at `env` = `v` with `control` `t`: the P-channel's
    /// from the reference, the N-channel's to ground, each through its series resistance; less
    /// the leakage. Returns the net current and its slope in `v`.
    fn currents(&mut self, v: f64, t: f64) -> (f64, f64) {
        let ch = self.ch;
        // N-channel: I = id(t - I R28, v - I R28).
        let (mut i_n, mut d_n) = (0.0, 0.0);
        if t > ch.von {
            let r = self.controls.r28;
            let [v0, t0, dv, dt] = self.at_n;
            let guess = self.i_n + dv * (v - v0) + dt * (t - t0);
            let mut i = if guess.is_finite() {
                guess.max(0.0)
            } else {
                self.i_n.max(0.0)
            };
            let mut ok = false;
            let (mut sv, mut st) = (0.0, 0.0);
            for _ in 0..NEWTON_CAP {
                self.counters.newton += 1;
                self.counters.newton_channel += 1;
                let s = i * r;
                let (id, gm, gds) = ch.current(t - s, v - s);
                let df = 1.0 + r * (gm + gds);
                let step = (id - i) / df;
                i += step;
                d_n = gds / df;
                (sv, st) = (gds / df, gm / df);
                // Quadratic convergence: a step this small leaves an error near its square.
                if step.abs() <= 1e-15 + 1e-8 * i.abs() {
                    ok = true;
                    break;
                }
            }
            if !ok || !i.is_finite() {
                self.counters.capped += 1;
                self.counters.capped_channel += 1;
            }
            self.i_n = i;
            self.at_n = [v, t, sv, st];
            i_n = i;
        }
        // P-channel: I = id(Vref - I R - t, Vref - I R - v) (source-gate, source-drain).
        let (mut i_p, mut d_p) = (0.0, 0.0);
        if self.vref - t > ch.von {
            let r = self.controls.r29;
            let [v0, t0, dv, dt] = self.at_p;
            let guess = self.i_p + dv * (v - v0) + dt * (t - t0);
            let mut i = if guess.is_finite() { guess } else { self.i_p };
            let mut ok = false;
            let (mut sv, mut st) = (0.0, 0.0);
            for _ in 0..NEWTON_CAP {
                self.counters.newton += 1;
                self.counters.newton_channel += 1;
                let src = self.vref - i * r;
                let (id, gm, gds) = ch.current(src - t, src - v);
                let df = 1.0 + r * (gm + gds);
                let step = (id - i) / df;
                i += step;
                d_p = -gds / df;
                (sv, st) = (-gds / df, -gm / df);
                // Quadratic convergence: a step this small leaves an error near its square.
                if step.abs() <= 1e-15 + 1e-8 * i.abs() {
                    ok = true;
                    break;
                }
            }
            if !ok || !i.is_finite() {
                self.counters.capped += 1;
                self.counters.capped_channel += 1;
            }
            self.i_p = i;
            self.at_p = [v, t, sv, st];
            i_p = i;
        }
        // Leakage out of env: IC18.a's input bias and four junctions' GMIN.
        (
            i_p - i_n - (self.ib + GMIN * (4.0 * v - 2.0 * self.vdd)),
            d_p - d_n - 4.0 * GMIN,
        )
    }

    /// `env` after `len` s with `control` going linearly from `t0` to `t1`: fourth-order
    /// Runge-Kutta, or Heun's second order where a step is under [`HEUN_SPAN`] of env's
    /// local time constant (its error there is under a microvolt over the whole contour).
    #[inline]
    fn envelope(&mut self, len: f64, t0: f64, t1: f64) {
        // Settled: env's slope moves it less than a picovolt and `control` holds still.
        if (self.slope * len).abs() < 1e-12
            && (t1 - t0).abs() < 1e-9
            && (self.settled_at - t1).abs() < 1e-9
        {
            return;
        }
        self.envelope_integrate(len, t0, t1);
    }

    #[inline(never)]
    fn envelope_integrate(&mut self, len: f64, t0: f64, t1: f64) {
        self.settled_at = t1;
        let n = (len / self.controls.h_env).ceil().max(1.0) as usize;
        let k = len / n as f64;
        let inv = 1.0 / self.c38;
        let mut v = self.env;
        for j in 0..n {
            let (a, b) = (j as f64 / n as f64, (j as f64 + 0.5) / n as f64);
            let c = (j + 1) as f64 / n as f64;
            let ta = t0 + (t1 - t0) * a;
            let tc = t0 + (t1 - t0) * c;
            let (f1, d1) = self.currents(v, ta);
            let k1 = f1 * inv;
            if (k * d1 * inv).abs() < HEUN_SPAN {
                let k2 = self.currents(v + k * k1, tc).0 * inv;
                v += 0.5 * k * (k1 + k2);
                self.slope = k2;
                continue;
            }
            let tb = t0 + (t1 - t0) * b;
            let k2 = self.currents(v + 0.5 * k * k1, tb).0 * inv;
            let k3 = self.currents(v + 0.5 * k * k2, tb).0 * inv;
            let k4 = self.currents(v + k * k3, tc).0 * inv;
            v += k / 6.0 * (k1 + 2.0 * k2 + 2.0 * k3 + k4);
            self.slope = k4;
        }
        self.env = v;
    }

    /// The delay network from (y, g) over `k` s in the present key state: (y, g, control).
    fn delay_step(&mut self, y: f64, g: f64, t: f64, k: f64, trap: bool) -> (f64, f64, f64) {
        let key = self.key;
        let x0 = self.terminal(y, t, g, key);
        let f0 = (x0 - y) / (self.r194 * self.c39);
        let yp = y + k * f0;
        let f1 = self.dy(yp, t, g, key);
        let y1 = y + 0.5 * k * (f0 + f1);
        let x1 = self.terminal(y1, t, g, key);
        let (g1, t1) = self.gate(g, x0, x1, k, trap);
        (y1, g1, t1)
    }

    fn log(&mut self, at: f64, e: Event) {
        self.counters.events += 1;
        if let Some(v) = self.events.as_mut() {
            v.push((at, e));
        }
    }

    /// Refines one substep `[t_start, t_start + k]` where `g` crosses `mid` with terminal moving
    /// linearly from `x0` to `x1`, resolving the Schmitt snap timing to `k / 8`.
    #[allow(clippy::too_many_arguments)]
    fn refine_crossing(
        &mut self,
        t_start: f64,
        k: f64,
        g0: f64,
        t0: f64,
        x0: f64,
        x1: f64,
    ) -> (f64, f64) {
        const FINE: usize = 8;
        let mid = 0.5 * self.vdd;
        let dk = k / FINE as f64;
        let (mut g, mut t) = (g0, t0);
        let mut xa = x0;
        let mut logged = false;
        for m in 0..FINE {
            let xb = x0 + (x1 - x0) * (m + 1) as f64 / FINE as f64;
            let (gn, tn) = self.gate(g, xa, xb, dk, true);
            if !logged && ((g - mid) * (gn - mid) < 0.0 || (gn == mid && g != mid)) {
                let f = ((mid - g) / (gn - g)).clamp(0.0, 1.0);
                let at = t_start + (m as f64 + f) * dk;
                self.envelope(f * dk, t, t);
                self.envelope((1.0 - f) * dk, tn, tn);
                self.log(
                    at,
                    if gn > g {
                        Event::AttackOn
                    } else {
                        Event::AttackOff
                    },
                );
                logged = true;
            } else {
                self.envelope(dk, t, tn);
            }
            (g, t, xa) = (gn, tn, xb);
        }
        (g, t)
    }

    #[inline(never)]
    fn run_active(&mut self, len: f64) {
        let mid = 0.5 * self.vdd;
        let (y0, g0, t0) = (self.y, self.g, self.t);
        let (u0, c0) = (self.u, self.c);
        let (y1, g1, t1) = self.delay_step(y0, g0, t0, len, false);
        let fast =
            (g1 - g0).abs() > 0.02 || (t1 - t0).abs() > 0.05 || (g1 - mid) * (g0 - mid) <= 0.0;
        if !fast {
            self.envelope(len, t0, t1);
            self.still = (y1 - y0).abs() < 1e-13 && (g1 - g0).abs() < 1e-13;
            (self.y, self.g, self.t) = (y1, g1, t1);
            return;
        }
        (self.u, self.c) = (u0, c0);
        let k = len / SUBSTEPS as f64;
        let start = self.time;
        for j in 0..SUBSTEPS {
            self.counters.substeps += 1;
            let (ya, ga, ta) = (self.y, self.g, self.t);
            let (yb, gb, tb) = self.delay_step(ya, ga, ta, k, true);
            if (ga - mid) * (gb - mid) < 0.0 || (gb == mid && ga != mid) {
                let f = ((mid - ga) / (gb - ga)).clamp(0.0, 1.0);
                let at = start + (j as f64 + f) * k;
                self.envelope(f * k, ta, ta);
                self.envelope((1.0 - f) * k, tb, tb);
                self.log(
                    at,
                    if gb > ga {
                        Event::AttackOn
                    } else {
                        Event::AttackOff
                    },
                );
            } else {
                self.envelope(k, ta, tb);
            }
            (self.y, self.g, self.t) = (yb, gb, tb);
        }
    }

    /// Advances `len` s in the static Q20 state (outside key-edge transients).
    #[inline]
    fn run(&mut self, len: f64) {
        if self.still {
            self.envelope(len, self.t, self.t);
            return;
        }
        self.run_active(len);
    }

    /// Advances `len` s with Q20's switching charges active, trigger linear from `from` to `to`.
    #[inline(never)]
    fn run_edge(&mut self, from: f64, to: f64, len: f64) {
        let mid = 0.5 * self.vdd;
        let n = (len / EDGE_STEP).ceil().max(1.0) as usize;
        let k = len / n as f64;
        let start = self.time;
        let tau_y = self.r194 * self.c39;
        let mut env_dt = 0.0;
        let mut env_t = self.t;
        let mut tr_a = from;
        let z_init = self.k_y * self.y + self.k_t * self.t + self.k_g * self.g;
        let ib0 = self.delay_branch(z_init - self.q20_s[3]).0;
        let mut x_prev = z_init - self.k_i * ib0;
        for j in 0..n {
            if !self.edge_active {
                if env_dt > 0.0 {
                    self.envelope(env_dt, env_t, env_t);
                }
                let rem = (n - j) as f64 * k;
                self.time = start + j as f64 * k;
                self.run(rem);
                self.time = start;
                return;
            }
            self.counters.substeps += 1;
            let tr_b = from + (to - from) * (j + 1) as f64 / n as f64;
            let (ya, ga, ta) = (self.y, self.g, self.t);
            let z = self.k_y * ya + self.k_t * ta + self.k_g * ga;
            let (s1, x1, max_rate) = self.q20_step(k, tr_a, tr_b, z, false);
            let a = 0.5 * k / tau_y;
            let yb = (ya + a * (x_prev + x1 - ya)) / (1.0 + a);
            let (mut gb, mut tb) = self.gate(ga, x_prev, x1, k, true);
            if (ga - mid) * (gb - mid) < 0.0 || (gb == mid && ga != mid) {
                if env_dt > 0.0 {
                    self.envelope(env_dt, env_t, env_t);
                    env_dt = 0.0;
                }
                (gb, tb) = self.refine_crossing(start + j as f64 * k, k, ga, ta, x_prev, x1);
                env_t = tb;
            } else if (tb - ta).abs() > 1e-3 || (ta - env_t).abs() > 1e-3 {
                if env_dt > 0.0 {
                    self.envelope(env_dt, env_t, env_t);
                    env_dt = 0.0;
                }
                self.envelope(k, ta, tb);
                env_t = tb;
            } else {
                env_dt += k;
            }
            x_prev = x1;
            tr_a = tr_b;
            self.edge_time += k;
            (self.y, self.g, self.t) = (yb, gb, tb);
            // Hand back to the static Q20 tables once the trigger is steady at one of its rails
            // and Q20's charges have settled.
            let at_rail =
                tr_b >= self.q20.levels.up - 1e-4 || (tr_b - self.q20.levels.down).abs() < 1e-3;
            let ds = (0..4)
                .map(|i| (s1[i] - self.q20_s_prev[i]).abs())
                .fold(0.0f64, f64::max);
            if (to - from).abs() == 0.0
                && at_rail
                && ((self.edge_time > 8e-6 && max_rate < 2e-6 && ds < 2e-3)
                    || self.edge_time >= 35e-6)
            {
                self.edge_active = false;
                self.key = tr_b < self.shared.threshold;
                self.c = s1[3];
                self.drive_valid = false;
                self.still = false;
            }
        }
        if env_dt > 0.0 {
            self.envelope(env_dt, env_t, env_t);
        }
    }

    #[inline]
    fn run_segment(&mut self, from: f64, to: f64, len: f64) {
        let settled = if self.key {
            (to - self.q20.levels.down).abs() < 1e-3
        } else {
            to >= self.q20.levels.up - 1e-4
        };
        if !self.edge_active && (to - from).abs() <= 1e-9 && settled {
            self.run(len);
            return;
        }
        self.run_segment_edge(from, to, len);
    }

    #[cold]
    #[inline(never)]
    fn run_segment_edge(&mut self, from: f64, to: f64, len: f64) {
        if !self.edge_active {
            let z = self.k_y * self.y + self.k_t * self.t + self.k_g * self.g;
            self.enter_edge(from, z);
        }
        self.run_edge(from, to, len);
    }

    /// Advances `seconds` with the trigger going linearly from `from` to `to` V; returns the
    /// outputs at the end.
    #[inline]
    pub fn advance(&mut self, from: f64, to: f64, seconds: f64) -> Result<Output, String> {
        if !from.is_finite() || !to.is_finite() || !seconds.is_finite() || seconds <= 0.0 {
            return Err("invalid EG1 step".into());
        }
        if seconds > 1e-3 {
            return Err("an EG1 step longer than a millisecond".into());
        }
        let th = self.shared.threshold;
        if (from < th) == (to < th) {
            let t0 = self.time;
            self.run_segment(from, to, seconds);
            self.time = t0 + seconds;
            self.trigger = to;
            return Ok(self.output());
        }
        self.advance_crossing(from, to, seconds)
    }

    #[cold]
    #[inline(never)]
    fn advance_crossing(&mut self, from: f64, to: f64, seconds: f64) -> Result<Output, String> {
        let th = self.shared.threshold;
        let held = |v: f64| v < th;
        let f = ((th - from) / (to - from)).clamp(0.0, 1.0);
        let at = f * seconds;
        if at > 0.0 {
            self.run_segment(from, th, at);
        }
        self.time += at;
        let e = if held(to) {
            Event::KeyDown
        } else {
            Event::KeyUp
        };
        let now = self.time;
        self.log(now, e);
        let left = seconds - at;
        if left > 0.0 {
            let t0 = self.time;
            self.run_segment(th, to, left);
            self.time = t0 + left;
        }
        self.trigger = to;
        Ok(self.output())
    }

    /// One sample at the construction's rate, the trigger moving linearly to `trigger` V.
    pub fn step(&mut self, trigger: f64) -> Result<Output, String> {
        let from = self.trigger;
        self.advance(from, trigger, self.h)
    }

    /// The outputs now.
    pub fn output(&self) -> Output {
        let o = &self.outputs;
        let e = self.env;
        // Each amplifier lags env by its time constant at env's present slope (both are
        // microseconds' fractions, far inside a sample).
        let eb = e - self.tau_b * self.slope;
        let en = e - (self.tau_b + self.tau_n) * self.slope;
        Output {
            env: e,
            buffer: o.buffer.at(eb),
            negative: o.negative.at(en),
            reverse: o.reverse.at(eb),
            vco: o.vco.at(en),
            j12: o.j12.at(en),
            mvca: o.mvca.at(en),
            control: self.t,
        }
    }

    /// C39's voltage and the gate's (diagnostic).
    pub fn delay_state(&self) -> (f64, f64) {
        (self.y, self.g)
    }

    /// Resets EG1 immediately to its settled no-key rest state (zero allocations).
    pub fn reset_to_rest(&mut self) {
        self.key = false;
        self.y = self.rest_y;
        self.g = self.rest_g;
        self.t = self.rest_t;
        self.env = self.rest_env;
        self.slope = 0.0;
        self.settled_at = f64::NAN;
        self.still = false;
        self.trigger = self.q20.levels.up;
        self.drive_valid = false;
        self.edge_active = false;
        self.edge_time = 0.0;
        self.q20_q_prev = None;
    }

    /// Settles every state with no key (the trigger at its no-key level).
    pub fn rest(&mut self) -> Result<(), String> {
        self.key = false;
        // C39 where the terminal equals it (no current in R194), the gate on its low branch.
        let mut g = 0.0;
        let mut y = 0.0;
        for _ in 0..200 {
            let (t, _) = self.control(g);
            // Secant on h(y) = x(y) - y.
            let (mut a, mut b) = (-1.0, self.vdd + 1.0);
            for _ in 0..100 {
                let m = 0.5 * (a + b);
                let x = self.terminal(m, t, g, false);
                if x - m > 0.0 {
                    a = m;
                } else {
                    b = m;
                }
            }
            y = 0.5 * (a + b);
            let x = self.terminal(y, t, g, false);
            // The gate at rest: p = g.
            let mut lo = -1.0;
            let mut hi = 0.5 * self.vdd - 0.3;
            for _ in 0..100 {
                let m = 0.5 * (lo + hi);
                let (tm, _) = self.control(m);
                let r = self.a_x * x + self.a_t * tm + (self.a_g - 1.0) * m
                    - m * self.rprot / self.rleak;
                if r > 0.0 {
                    lo = m;
                } else {
                    hi = m;
                }
            }
            let next = 0.5 * (lo + hi);
            if (next - g).abs() < 1e-13 {
                g = next;
                break;
            }
            g = next;
        }
        self.y = y;
        self.g = g;
        let (t, _) = self.control(g);
        self.t = t;
        self.still = false;
        self.edge_active = false;
        self.edge_time = 0.0;
        self.q20_q_prev = None;
        // env where the channels' currents balance the leakage.
        let (mut lo, mut hi) = (-1.0, self.vdd);
        for _ in 0..100 {
            let m = 0.5 * (lo + hi);
            if self.currents(m, t).0 > 0.0 {
                lo = m;
            } else {
                hi = m;
            }
        }
        self.env = 0.5 * (lo + hi);
        if self.counters.capped > 0 {
            return Err("EG1's rest capped a solve".into());
        }
        self.counters = Counters::default();
        Ok(())
    }
}
