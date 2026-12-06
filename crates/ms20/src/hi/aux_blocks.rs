//! The auxiliary patchbay blocks at HI (D108): KLM-128's sample-and-hold
//! (`ms20_circuit::circuit::sample_hold`), its optical modulation VCA
//! (`circuit::modulation_vca`), and the centre-tapped wheel with the MS-102 button
//! (`circuit::wheel`). Every resistor, capacitor, trim and device card is read from the
//! calibration's typed parts; every law is the lab's (`ms20-lab`'s `models.rs`): the op-amp
//! macromodel (dominant pole, slew-limited `tanh` input stage, softplus rail clamp), the
//! provisional null-port law (D15) and the HTV photocoupler's LED / light-memory / conductance law
//! (D30), with SPICE's level-1 JFET, junction-diode and Gummel-Poon cards at 25 C and ngspice's
//! GMIN on every junction. plugin-kit's engine has no model for the null-port amplifier or the
//! photocoupler (`adapt` refuses both), so these models are held to ngspice 47 on the lab's own
//! decks (`tests/hi_aux.rs`).
//!
//! **Sample and hold.** IC2.a buffers `@sh_input` (with its bias current through R5); IC2.b
//! compares `@sh_clock` (through R8) with R6/R9's reference and slews its output at the
//! macromodel's own rate between its clamps. That drive reaches F1's gate through D1: high, D1
//! is reverse biased and R3 holds the gate a few millivolts above the source (D1's leakage), so
//! F1 conducts and C1 tracks IC2.a through R4 and F1's channel; low, D1 pulls the gate about 0.4
//! V above the drive and F1 pinches off, leaving C1 with IC1's bias current and F1's gate
//! leakage. The network is solved quasi-statically (gate KCL with both gate junctions, D1 and
//! R3; the channel with R4 and both ohmic contacts) and C1 integrated exactly:
//!
//! - tracking (drive at its upper clamp): C1's charging current against the voltage across the
//!   switch is the device-level solve's, tabulated at build ([`SampleHold::new`]) over the whole
//!   swing (it is shift invariant: only differences enter), so the JFET's current limit, its
//!   asymmetric gate clamp and R4 are all in it; each sample integrates C1 exactly for a source
//!   linear across the sample (first-order hold), at the midpoint resistance;
//! - holding (drive at its lower clamp): the solved gate's leakage and IC1's bias current
//!   discharge C1; where the held voltage is low enough for F1 to conduct again (below about
//!   -11.4 V) the full solve runs each sample;
//! - the edges: the comparator's slew, the gate's quasi-static path, the channel's cut-off and
//!   the gate charge each junction capacitance pushes into C1 (the pedestal) run in
//!   one-microsecond substeps, with the full solve only while the gate is near pinch-off.
//!
//! IC1's output is C1 plus the null port's offset (VR1, R11), at its closed-loop gain, soft
//! clamped where the CA3140's output saturates; R7 is [`SampleHold::OUTPUT_RESISTANCE`].
//!
//! **Modulation VCA.** IC3.a inverts the input by R15/R17 (its bias currents through R16 and the
//! summing node included). TR1, R22..R27 and D2 drive the LED from `@eg1_mvca`; their DC solve
//! (Gummel-Poon with RB, RE and RC, D2's clamp, the LED's junction and series resistance, TR1's
//! saturation) is tabulated at build over -16..16 V. The light state follows the LED current
//! through the law's first-order memory (exact for a control linear across the sample), and
//! the cell's conductance is the law's power of it. IC3.b converts the cell's current through
//! R14 + (R12 || VR2), with both amplifiers' finite gain and bias currents, soft clamped at the
//! OA4558's swing; R23 is [`ModulationVca::OUTPUT_RESISTANCE`].
//!
//! **Wheel.** The printed 10KB track as `circuit::wheel` writes it: two 5k halves on a grounded
//! midpoint, each half a pot at the lab's halves (clamped at `POT_MIN`), returned as the wiper's
//! Thevenin voltage and resistance; the button as its closed contact or open anchor.
//!
//! Building is not for the audio thread (the tables take milliseconds); stepping allocates
//! nothing.

use crate::adapt::{OPAMP_CLAMP_G, OPAMP_CLAMP_KNEE};
use crate::calibration::Calibration;
use ms20_circuit::Panel;
use ms20_circuit::circuit;
use ms20_circuit::devices as md;
use ms20_circuit::part::{Kind, POT_MIN, Part, Section};

/// ngspice's Boltzmann constant and electron charge (`const.h`), for the cards' thermal
/// voltage at the lab's `.temp 25` (TNOM 25).
const BOLTZMANN: f64 = 1.380_648_52e-23;
const CHARGE: f64 = 1.602_176_620_8e-19;
const KELVIN: f64 = 273.15;
/// ngspice's default GMIN, S, across every junction.
const GMIN: f64 = 1e-12;
/// The op-amp macromodel's input transconductance, S (`models::opamp`).
const OPAMP_GM: f64 = 1e-3;
/// Exponentials continue linearly above this argument (Newton stays finite).
const EXP_LIMIT: f64 = 80.0;
/// SPICE's forward-bias depletion coefficient FC and the JFET's grading (level 1).
const FC: f64 = 0.5;
/// The longest substep at the sample-and-hold's clock edges, s.
const EDGE_SUBSTEP: f64 = 1e-6;
/// The photocoupler law's constants (`models::library`, D30): the LED half-wave's smoothing
/// (squared, A^2) and offset (A), and the light state's smoothing (squared), its law's base and
/// its dark floor (half the smoothing's root).
const LED_SMOOTH: f64 = 1e-22;
const LED_OFFSET: f64 = 5e-12;
const LIGHT_SMOOTH: f64 = 1e-12;
const LIGHT_BASE: f64 = 1e-4;
const LIGHT_FLOOR: f64 = 5e-7;
/// The LED driver's table: control range, V, and step (below -4 V D2 holds TR1 off).
const LED_TABLE: (f64, f64, f64) = (-4.0, 16.0, 1.0 / 256.0);
/// The tracking table: voltage across the switch, V, and step.
const TRACK_TABLE: (f64, f64, f64) = (-30.0, 30.0, 1.0 / 32.0);

fn thermal_voltage() -> f64 {
    BOLTZMANN * (md::TEMP_C + KELVIN) / CHARGE
}

fn finite(v: f64) -> f64 {
    if v.is_finite() {
        v.clamp(-1e3, 1e3)
    } else {
        0.0
    }
}

/// `exp(z)` and its derivative, continued linearly above [`EXP_LIMIT`].
fn lexp(z: f64) -> (f64, f64) {
    if z > EXP_LIMIT {
        let e = EXP_LIMIT.exp();
        (e * (1.0 + z - EXP_LIMIT), e)
    } else {
        let e = z.exp();
        (e, e)
    }
}

/// The macromodel's overflow-safe softplus (`models::softplus`).
fn softplus(z: f64) -> f64 {
    z.max(0.0) + OPAMP_CLAMP_KNEE * (-z.abs() / OPAMP_CLAMP_KNEE).exp().ln_1p()
}

fn logistic(z: f64) -> f64 {
    1.0 / (1.0 + (-z / OPAMP_CLAMP_KNEE).exp())
}

/// The root of a monotone `f` (value, derivative) bracketed by `lo` and `hi`: Newton from `x0`,
/// bisection wherever a step leaves the bracket. No allocation.
fn solve_monotone(
    mut f: impl FnMut(f64) -> (f64, f64),
    mut lo: f64,
    mut hi: f64,
    x0: f64,
    increasing: bool,
    tol: f64,
) -> f64 {
    let mut x = if x0.is_finite() {
        x0.clamp(lo, hi)
    } else {
        0.5 * (lo + hi)
    };
    for _ in 0..200 {
        let (fx, dfx) = f(x);
        if fx == 0.0 {
            return x;
        }
        if (fx < 0.0) == increasing {
            lo = x;
        } else {
            hi = x;
        }
        let mut next = x - fx / dfx;
        if !(next > lo && next < hi) {
            next = 0.5 * (lo + hi);
        }
        let step = (next - x).abs();
        x = next;
        if step <= tol || hi - lo <= tol {
            break;
        }
    }
    x
}

/// Exact first-order integration of `dv/dt = (s(t) - v) / tau` over `h` for a source linear from
/// `s0` to `s1`.
fn first_order(v: f64, s0: f64, s1: f64, h: f64, tau: f64) -> f64 {
    let rise = -(-h / tau).exp_m1();
    let a = 1.0 - rise;
    a * v + s1 - a * s0 - (s1 - s0) * (tau / h) * rise
}

/// SPICE's depletion charge for zero-bias capacitance `c0`, potential `pb` and grading 0.5.
fn depletion_charge(c0: f64, pb: f64, v: f64) -> f64 {
    let fcpb = FC * pb;
    if v < fcpb {
        2.0 * c0 * pb * (1.0 - (1.0 - v / pb).sqrt())
    } else {
        let f1 = 2.0 * pb * (1.0 - (1.0 - FC).sqrt());
        let f2 = (1.0 - FC).powf(1.5);
        let f3 = 1.0 - FC * 1.5;
        c0 * (f1 + (f3 * (v - fcpb) + 0.25 / pb * (v * v - fcpb * fcpb)) / f2)
    }
}

/// SPICE's depletion capacitance (the charge's derivative).
fn depletion_cap(c0: f64, pb: f64, v: f64) -> f64 {
    if v < FC * pb {
        c0 / (1.0 - v / pb).sqrt()
    } else {
        c0 / (1.0 - FC).powf(1.5) * (1.0 - FC * 1.5 + 0.5 * v / pb)
    }
}

fn find<'a>(parts: &'a [Part], name: &str) -> Result<&'a Part, String> {
    parts
        .iter()
        .find(|p| p.refdes == name)
        .ok_or_else(|| format!("missing {name}"))
}

fn ohms(parts: &[Part], name: &str) -> Result<f64, String> {
    match find(parts, name)?.kind {
        Kind::R(v) => Ok(v),
        _ => Err(format!("{name} is not a resistor")),
    }
}

fn farads(parts: &[Part], name: &str) -> Result<f64, String> {
    match find(parts, name)?.kind {
        Kind::C(v) | Kind::Ce(v) => Ok(v),
        _ => Err(format!("{name} is not a capacitor")),
    }
}

fn card<T: 'static>(
    parts: &[Part],
    name: &str,
    cards: &'static [&'static T],
    model: impl Fn(&Kind) -> Option<&'static str>,
    card_name: impl Fn(&T) -> &'static str,
) -> Result<&'static T, String> {
    let m = model(&find(parts, name)?.kind).ok_or_else(|| format!("{name}: wrong kind"))?;
    cards
        .iter()
        .copied()
        .find(|c| card_name(c) == m)
        .ok_or_else(|| format!("{name}: no card {m}"))
}

fn opamp(parts: &[Part], name: &str) -> Result<&'static md::OpAmp, String> {
    card(
        parts,
        name,
        md::OPAMPS,
        |k| match k {
            Kind::OpAmp(m) => Some(*m),
            _ => None,
        },
        |c| c.name,
    )
}

fn diode(parts: &[Part], name: &str) -> Result<&'static md::Diode, String> {
    card(
        parts,
        name,
        md::DIODES,
        |k| match k {
            Kind::D(m) => Some(*m),
            _ => None,
        },
        |c| c.name,
    )
}

fn subcircuit(parts: &[Part], name: &str) -> Result<&'static str, String> {
    match find(parts, name)?.kind {
        Kind::Subcircuit { model, .. } => Ok(model),
        _ => Err(format!("{name} is not a subcircuit")),
    }
}

fn rails() -> Result<(f64, f64), String> {
    let rail = |n: &str| {
        circuit::RAILS
            .iter()
            .find(|r| r.0 == n)
            .map(|r| r.1)
            .ok_or_else(|| format!("no rail {n}"))
    };
    Ok((rail("vp")?, rail("vn")?))
}

fn check_rate(rate: f64) -> Result<f64, String> {
    if rate.is_finite() && (1_000.0..=10_000_000.0).contains(&rate) {
        Ok(1.0 / rate)
    } else {
        Err(format!("invalid sample rate {rate}"))
    }
}

/// A junction (SPICE's diode law with ngspice's GMIN): current and conductance at `v`.
#[derive(Debug, Clone, Copy)]
struct Junction {
    is: f64,
    nvt: f64,
}

impl Junction {
    fn current(&self, v: f64) -> (f64, f64) {
        if v <= -5.0 * self.nvt {
            (-self.is + GMIN * v, GMIN)
        } else {
            let (e, de) = lexp(v / self.nvt);
            (
                self.is * (e - 1.0) + GMIN * v,
                self.is * de / self.nvt + GMIN,
            )
        }
    }

    /// The forward voltage carrying `i` (no GMIN; `i` well above the saturation current).
    fn voltage(&self, i: f64) -> f64 {
        self.nvt * (i / self.is).max(-0.5).ln_1p()
    }
}

/// One amplifier of the macromodel (`models::opamp`) on rails `vp`, `vn`.
#[derive(Debug, Clone, Copy)]
struct Amp {
    rx: f64,
    cx: f64,
    imax: f64,
    top: f64,
    bottom: f64,
    /// The internal node's clamps with the input stage saturated either way.
    hi: f64,
    lo: f64,
}

impl Amp {
    fn new(o: &md::OpAmp, vp: f64, vn: f64) -> Amp {
        let cx = OPAMP_GM / (std::f64::consts::TAU * o.gbw);
        let mut a = Amp {
            rx: o.a0 / OPAMP_GM,
            cx,
            imax: o.sr * cx * (1.0 + o.rout / o.sr_load),
            top: vp - o.vsat_pos,
            bottom: vn + o.vsat_neg,
            hi: 0.0,
            lo: 0.0,
        };
        a.hi = a.settle(a.imax);
        a.lo = a.settle(-a.imax);
        a
    }

    /// The internal node where input current `i` balances Rx and the clamp (DC).
    fn settle(&self, i: f64) -> f64 {
        solve_monotone(
            |x| {
                let (zh, zl) = (x - self.top, self.bottom - x);
                (
                    x / self.rx + OPAMP_CLAMP_G * (softplus(zh) - softplus(zl)) - i,
                    1.0 / self.rx + OPAMP_CLAMP_G * (logistic(zh) + logistic(zl)),
                )
            },
            self.bottom - 10.0,
            self.top + 10.0,
            (self.rx * i).clamp(self.bottom, self.top),
            true,
            1e-13,
        )
    }

    /// A closed-loop output `y` limited where the loop opens at the clamps (the clamp's knee).
    fn clamp(&self, y: f64) -> f64 {
        if y < self.hi - 0.5 && y > self.lo + 0.5 {
            y
        } else {
            y - softplus(y - self.hi) + softplus(self.lo - y)
        }
    }

    /// The input stage's current for differential input `vd`.
    fn drive(&self, vd: f64) -> f64 {
        let z = OPAMP_GM * vd / self.imax;
        if z.abs() >= 20.0 {
            self.imax.copysign(z)
        } else {
            self.imax * z.tanh()
        }
    }
}

/// SPICE's level-1 JFET channel (B = 1), symmetric in drain and source.
#[derive(Debug, Clone, Copy)]
struct Channel {
    vto: f64,
    beta: f64,
    lambda: f64,
}

impl Channel {
    /// Current and its partials in vgs and vds, for vds >= 0.
    fn forward(&self, vgs: f64, vds: f64) -> (f64, f64, f64) {
        let vgst = vgs - self.vto;
        if vgst <= 0.0 {
            return (0.0, 0.0, 0.0);
        }
        let betap = self.beta * (1.0 + self.lambda * vds);
        if vgst >= vds {
            let i = betap * vds * (2.0 * vgst - vds);
            (
                i,
                2.0 * betap * vds,
                self.beta * self.lambda * vds * (2.0 * vgst - vds) + 2.0 * betap * (vgst - vds),
            )
        } else {
            (
                betap * vgst * vgst,
                2.0 * betap * vgst,
                self.beta * self.lambda * vgst * vgst,
            )
        }
    }

    /// Drain-to-source current at terminal voltages and its partials in vd and vs (the gate's
    /// is minus their sum).
    fn current(&self, vd: f64, vg: f64, vs: f64) -> (f64, f64, f64) {
        if vd >= vs {
            let (i, gm, gds) = self.forward(vg - vs, vd - vs);
            (i, gds, -gm - gds)
        } else {
            let (i, gm, gds) = self.forward(vg - vd, vs - vd);
            (-i, gm + gds, -gds)
        }
    }
}

/// The switch network: R4 from IC2.a to F1's drain, R3 from it to the gate, D1 from the gate to
/// IC2.b's output, F1 (both gate junctions and their depletion charge, both ohmic contacts) onto
/// C1.
#[derive(Debug, Clone, Copy)]
struct Switch {
    ch: Channel,
    gate_j: Junction,
    d1: Junction,
    rd: f64,
    rs: f64,
    r3: f64,
    r4: f64,
    cgs: f64,
    cgd: f64,
    pb: f64,
    /// D1's zero-bias capacitance (its card's CJO; VJ and M at SPICE's defaults, 1 V and 0.5).
    cd1: f64,
}

/// D1's junction potential, V (SPICE's default VJ; the card sets none).
const D1_VJ: f64 = 1.0;

/// The switch's solved state, also each solve's warm start and the gate's charge history.
#[derive(Debug, Clone, Copy, Default)]
struct Operating {
    g: f64,
    i_ch: f64,
    igs: f64,
    igd: f64,
    /// F1's drain node (R4, R3), and its internal drain and source.
    n: f64,
    d: f64,
    s: f64,
    /// The drive the gate was solved at.
    x: f64,
}

impl Switch {
    /// The gate from its KCL at the drain node `n`, internal drain `d` and source `s` and drive
    /// `x`, from `g0`: quasi-static, or with the gate's charge (both junctions and D1) by
    /// backward Euler over `hs` from `prior`; and the gate's sensitivity to `n`.
    fn gate(
        &self,
        n: f64,
        d: f64,
        s: f64,
        x: f64,
        g0: f64,
        prior: Option<(f64, &Operating)>,
    ) -> (f64, f64) {
        let (mut lo, mut hi) = (n.min(d).min(s).min(x) - 1.0, n.max(d).max(s) + 1.0);
        if let Some((_, p)) = prior {
            lo = lo.min(p.g - 1.0);
            hi = hi.max(p.g + 1.0);
        }
        let q0 = prior.map_or(0.0, |(_, p)| {
            self.q_gs(p.g - p.s)
                + self.q_gd(p.g - p.d)
                + depletion_charge(self.cd1, D1_VJ, p.g - p.x)
        });
        let kcl = |g: f64| {
            let (a, ga) = self.gate_j.current(g - d);
            let (b, gb) = self.gate_j.current(g - s);
            let (c, gc) = self.d1.current(g - x);
            let mut f = (n - g) / self.r3 - a - b - c;
            let mut df = -1.0 / self.r3 - ga - gb - gc;
            let mut num = 1.0 / self.r3 + ga;
            if let Some((hs, _)) = prior {
                let q =
                    self.q_gs(g - s) + self.q_gd(g - d) + depletion_charge(self.cd1, D1_VJ, g - x);
                let cgd = depletion_cap(self.cgd, self.pb, g - d);
                let c = depletion_cap(self.cgs, self.pb, g - s)
                    + cgd
                    + depletion_cap(self.cd1, D1_VJ, g - x);
                f -= (q - q0) / hs;
                df -= c / hs;
                num += cgd / hs;
            }
            (f, df, num)
        };
        let g = solve_monotone(
            |g| {
                let (f, df, _) = kcl(g);
                (f, df)
            },
            lo,
            hi,
            g0,
            false,
            1e-10,
        );
        let (_, df, num) = kcl(g);
        (g, num / -df)
    }

    /// The network's solve at IC2.a's output `vb`, C1 at `vs` and drive `x`, from `op`: the gate
    /// quasi-static, or dynamic over `hs` from `op` as the last substep left it.
    fn solve(&self, vb: f64, vs: f64, x: f64, op: &mut Operating, sweeps: usize, hs: Option<f64>) {
        let before = *op;
        let prior = hs.map(|h| (h, &before));
        let mut n = op.n;
        let (mut d, mut s) = (op.d, op.s);
        for _ in 0..sweeps {
            d = n - self.rd * (op.i_ch - op.igd);
            s = vs + self.rs * (op.i_ch + op.igs);
            let (g, k) = self.gate(n, d, s, x, op.g, prior);
            op.g = g;
            op.igd = self.gate_j.current(g - d).0;
            op.igs = self.gate_j.current(g - s).0;
            let ir3 = (n - g) / self.r3;
            let v_eff = vb - self.r4 * (ir3 - op.igd);
            let rt = self.r4 + self.rd + self.rs;
            let end = (v_eff - vs - self.rs * op.igs) / rt;
            let (lo, hi) = if end >= 0.0 { (0.0, end) } else { (end, 0.0) };
            let i0 = op.i_ch;
            let igs = op.igs;
            op.i_ch = if hi - lo < 1e-18 {
                0.0
            } else {
                // The gate follows the drain node (sensitivity k).
                solve_monotone(
                    |i| {
                        let vd = v_eff - (self.r4 + self.rd) * i;
                        let vsi = vs + self.rs * (i + igs);
                        let vg = g - k * self.r4 * (i - i0);
                        let (ich, pd, ps) = self.ch.current(vd, vg, vsi);
                        let pg = -(pd + ps);
                        (
                            i - ich,
                            1.0 + pd * (self.r4 + self.rd) - ps * self.rs + pg * k * self.r4,
                        )
                    },
                    lo,
                    hi,
                    i0,
                    true,
                    1e-13 * (hi - lo).abs().max(1e-6),
                )
            };
            let n1 = vb - self.r4 * (op.i_ch + ir3 - op.igd);
            op.g = g + k * (n1 - n);
            n = n1;
        }
        op.n = n;
        op.d = d;
        op.s = s;
        op.x = x;
    }

    fn q_gs(&self, v: f64) -> f64 {
        depletion_charge(self.cgs, self.pb, v)
    }

    fn q_gd(&self, v: f64) -> f64 {
        depletion_charge(self.cgd, self.pb, v)
    }
}

/// A uniform table with Catmull-Rom interpolation, clamped at its ends.
#[derive(Debug, Clone)]
struct Table {
    lo: f64,
    inv: f64,
    y: Vec<f64>,
}

impl Table {
    fn at(&self, x: f64) -> f64 {
        let last = self.y.len() - 1;
        let u = ((x - self.lo) * self.inv).clamp(0.0, last as f64);
        let i = (u as usize).min(last - 1);
        let t = u - i as f64;
        let (y1, y2) = (self.y[i], self.y[i + 1]);
        let y0 = if i > 0 { self.y[i - 1] } else { 2.0 * y1 - y2 };
        let y3 = if i + 2 <= last {
            self.y[i + 2]
        } else {
            2.0 * y2 - y1
        };
        y1 + 0.5
            * t
            * (y2 - y0
                + t * (2.0 * y0 - 5.0 * y1 + 4.0 * y2 - y3 + t * (3.0 * (y1 - y2) + y3 - y0)))
    }
}

/// KLM-128's sample-and-hold at HI. `step` takes `@sh_input` and `@sh_clock` as ideal sources
/// (a patch cord's); with the clock jack open its own divider holds it at
/// [`SampleHold::clock_open_voltage`] (tracking).
#[derive(Debug, Clone)]
pub struct SampleHold {
    h: f64,
    substeps: usize,
    sub_decay: f64,
    c1: f64,
    /// IC1's input bias current, A, drawn from C1.
    leak: f64,
    buf_gain: f64,
    buf_offset: f64,
    buf: Amp,
    cmp: Amp,
    cmp_offset: f64,
    vd_track: f64,
    vd_hold: f64,
    out_gain: f64,
    out_offset: f64,
    out_amp: Amp,
    sw: Switch,
    track: Table,
    gate_offset: f64,
    input_r: f64,
    clock_r: f64,
    clock_open: f64,
    // State.
    vs: f64,
    x: f64,
    vb: f64,
    vd: f64,
    out: f64,
    /// The gate as the last sample or substep left it.
    g_last: f64,
    /// D1's forward drop while it clamps the gate (the last estimate).
    v_d1: f64,
    op: Operating,
    op_valid: bool,
    /// Time the drive has spent at its upper clamp since it last left it, s.
    high_time: f64,
}

/// How long after the drive reaches its upper clamp the gate's own charging (R3 into the
/// junctions' charge, a few microseconds) is followed before tracking returns to the table, s.
const HANDOVER: f64 = 20e-6;

impl SampleHold {
    /// R7, ohm: IC1's output to `@sh_output`.
    pub const OUTPUT_RESISTANCE: f64 = 1000.0;

    pub fn new(cal: &Calibration, rate: f64) -> Result<Self, String> {
        let h = check_rate(rate)?;
        let p = cal.parts(&[Section::SampleHold], &Panel::default())?;
        let (vp, vn) = rails()?;
        let vt = thermal_voltage();
        if ohms(&p, "R7")? != Self::OUTPUT_RESISTANCE {
            return Err("R7 differs from SampleHold::OUTPUT_RESISTANCE".into());
        }
        let ic2a = opamp(&p, "IC2.a")?;
        let ic2b = opamp(&p, "IC2.b")?;
        let null_name = subcircuit(&p, "IC1")?;
        let null = md::NULL_PORTS
            .iter()
            .copied()
            .find(|m| m.name == null_name)
            .ok_or_else(|| format!("IC1: no null-port law {null_name}"))?;
        let j = card(
            &p,
            "F1",
            md::JFETS,
            |k| match k {
                Kind::J(m) => Some(*m),
                _ => None,
            },
            |c| c.name,
        )?;
        let ohmic = j.ohmic().unwrap_or(md::JfetOhmic { rd: 0.0, rs: 0.0 });
        let d1 = diode(&p, "D1")?;
        let (r5, r10, r4, r3) = (
            ohms(&p, "R5")?,
            ohms(&p, "R10")?,
            ohms(&p, "R4")?,
            ohms(&p, "R3")?,
        );
        let (r38, r13, r8, r6, r9, r11) = (
            ohms(&p, "R38")?,
            ohms(&p, "R13")?,
            ohms(&p, "R8")?,
            ohms(&p, "R6")?,
            ohms(&p, "R9")?,
            ohms(&p, "R11")?,
        );
        let c1 = farads(&p, "C1")?;
        let (vr1, vr1_pos) = match find(&p, "VR1")?.kind {
            Kind::Trim { r, pos } => (r, pos),
            _ => return Err("VR1 is not a trimmer".into()),
        };
        let lower = (vr1 * vr1_pos).clamp(POT_MIN, vr1 - POT_MIN);
        let (ru, rl) = (vr1 - lower, lower);

        let buf = Amp::new(ic2a, vp, vn);
        let cmp = Amp::new(ic2b, vp, vn);
        let ca = Amp::new(null.opamp, vp, vn);
        // The null port (D15): a leg from each null pin to vn + reference_above_vn, VR1 between
        // the pins, its wiper to vn through R11; the offset is coupling * (v(null1) - v(null5)).
        // Voltages from the legs' reference.
        let leg = null.rleg;
        let w =
            (-null.reference_above_vn / r11) / (1.0 / r11 + 1.0 / (leg + ru) + 1.0 / (leg + rl));
        let null_offset = null.coupling * w * leg * (1.0 / (leg + ru) - 1.0 / (leg + rl));

        let reference = vp * r9 / (r6 + r9) - ic2b.ib * (r6 * r9 / (r6 + r9));
        let sw = Switch {
            ch: Channel {
                vto: j.vto,
                beta: j.beta,
                lambda: j.lambda,
            },
            gate_j: Junction { is: j.is, nvt: vt },
            d1: Junction {
                is: d1.is,
                nvt: d1.n * vt,
            },
            rd: ohmic.rd,
            rs: ohmic.rs,
            r3,
            r4,
            cgs: j.cgs,
            cgd: j.cgd,
            pb: j.pb,
            cd1: d1.cjo,
        };
        // The tracking table: C1's charging resistance (the voltage across the switch over C1's
        // current) with the drive high, swept outward from zero, each solve from the last.
        let (t_lo, t_hi, t_step) = TRACK_TABLE;
        let count = ((t_hi - t_lo) / t_step).round() as usize + 1;
        let zero = ((0.0 - t_lo) / t_step).round() as usize;
        let mut current = vec![0.0; count];
        let mut gate_offset = 0.0;
        for dir in [1isize, -1] {
            let mut op = Operating::default();
            let mut i = zero as isize;
            while i >= 0 && (i as usize) < count {
                let delta = if i as usize == zero {
                    0.0
                } else {
                    t_lo + i as f64 * t_step
                };
                sw.solve(delta, 0.0, cmp.hi, &mut op, 8, None);
                current[i as usize] = op.i_ch + op.igs;
                if i as usize == zero {
                    gate_offset = op.g - delta;
                }
                i += dir;
            }
        }
        let mut res = vec![0.0; count];
        for (i, r) in res.iter_mut().enumerate() {
            if i != zero {
                *r = (t_lo + i as f64 * t_step) / current[i];
            }
        }
        res[zero] = 0.5 * (res[zero - 1] + res[zero + 1]);
        if res.iter().any(|r| !r.is_finite() || *r <= 0.0) {
            return Err("sample-and-hold tracking table is not finite".into());
        }
        let substeps = (h / EDGE_SUBSTEP).ceil().max(1.0) as usize;
        let hs = h / substeps as f64;
        let edge = |x: f64| (x / (cmp.rx * cmp.imax)).atanh() * cmp.imax / OPAMP_GM;
        let mut s = SampleHold {
            h,
            substeps,
            sub_decay: (-hs / (cmp.rx * cmp.cx)).exp(),
            c1,
            leak: null.opamp.ib,
            buf_gain: ic2a.a0 / (1.0 + ic2a.a0),
            buf_offset: -ic2a.ib * r5,
            buf,
            cmp,
            cmp_offset: -ic2b.ib * r8 - reference,
            vd_track: 2.0 * edge(cmp.hi),
            vd_hold: 2.0 * edge(cmp.lo),
            out_gain: null.opamp.a0 / (1.0 + null.opamp.a0),
            out_offset: null_offset,
            out_amp: ca,
            sw,
            track: Table {
                lo: t_lo,
                inv: 1.0 / t_step,
                y: res,
            },
            gate_offset,
            input_r: r10,
            clock_r: r38 * r13 / (r38 + r13),
            clock_open: (vp / r38 - ic2b.ib) / (1.0 / r38 + 1.0 / r13),
            vs: 0.0,
            x: cmp.lo,
            vb: 0.0,
            vd: 0.0,
            out: 0.0,
            g_last: 0.0,
            v_d1: 0.4,
            op: Operating::default(),
            op_valid: false,
            high_time: 0.0,
        };
        s.reset();
        Ok(s)
    }

    /// Power-on: C1 discharged, both inputs at 0 V (holding).
    pub fn reset(&mut self) {
        self.vs = 0.0;
        self.settle(0.0, 0.0);
    }

    /// The steady state at constant inputs: tracking, C1 at IC2.a's output; holding, C1 keeps
    /// its charge. For a start that matches a DC operating point.
    pub fn settle(&mut self, input_v: f64, clock_v: f64) {
        let vb = self.buffer(finite(input_v));
        let vd = finite(clock_v) + self.cmp_offset;
        self.vb = vb;
        self.vd = vd;
        self.op_valid = false;
        if vd > 0.0 {
            self.x = self.cmp.hi;
            self.vs = vb;
            self.g_last = vb + self.gate_offset;
            self.high_time = HANDOVER;
        } else {
            self.x = self.cmp.lo;
            self.g_last = self.clamped_gate(vb, self.x);
            self.high_time = 0.0;
        }
        self.out = self.output_of(self.vs);
    }

    /// One sample: `@sh_input` and `@sh_clock`, V (linear across the sample from the last
    /// ones); returns IC1's output (before R7).
    pub fn step(&mut self, input_v: f64, clock_v: f64) -> f64 {
        let vb1 = self.buffer(finite(input_v));
        let vd1 = finite(clock_v) + self.cmp_offset;
        let (vb0, vd0) = (self.vb, self.vd);
        if self.x == self.cmp.hi && self.high_time >= HANDOVER && vd0.min(vd1) > self.vd_track {
            self.track_step(vb0, vb1, self.h);
            self.g_last = vb1 + self.gate_offset;
            self.op_valid = false;
        } else if self.x == self.cmp.lo && vd0.max(vd1) < self.vd_hold {
            self.hold_step(vb1);
        } else {
            self.edge_step(vb0, vb1, vd0, vd1);
        }
        self.vb = vb1;
        self.vd = vd1;
        self.out = self.output_of(self.vs);
        self.out
    }

    /// IC1's output (before R7), V.
    pub fn output(&self) -> f64 {
        self.out
    }

    /// C1's voltage, V.
    pub fn storage(&self) -> f64 {
        self.vs
    }

    /// Sets C1's voltage (a state restore, or a bench's start).
    pub fn set_storage(&mut self, v: f64) {
        self.vs = finite(v);
        self.op_valid = false;
        self.out = self.output_of(self.vs);
    }

    /// IC2.b's output, V (high: tracking).
    pub fn drive(&self) -> f64 {
        self.x
    }

    /// Whether the comparator sits at its upper clamp (F1 conducting).
    pub fn tracking(&self) -> bool {
        self.x == self.cmp.hi
    }

    /// The clock voltage at which IC2.b's inputs balance, V.
    pub fn clock_threshold(&self) -> f64 {
        -self.cmp_offset
    }

    /// `@sh_clock` with nothing patched (R38 and R13), V.
    pub fn clock_open_voltage(&self) -> f64 {
        self.clock_open
    }

    /// `@sh_clock`'s resistance with nothing patched, ohm.
    pub fn clock_input_resistance(&self) -> f64 {
        self.clock_r
    }

    /// `@sh_input`'s load, ohm (R10; IC2.a's input draws only its bias current).
    pub fn input_resistance(&self) -> f64 {
        self.input_r
    }

    /// C1's current, A, with the clock low, IC2.a fed `input_v` and C1 at `storage_v`: the
    /// quasi-static network solve [`SampleHold::step`] integrates while holding.
    pub fn hold_current(&self, input_v: f64, storage_v: f64) -> f64 {
        let vb = self.buffer(finite(input_v));
        let vs = finite(storage_v);
        let g = self.clamped_gate(vb, self.cmp.lo);
        if g < vb.min(vs) + self.sw.ch.vto - 0.5 {
            return self.sw.gate_j.current(g - vs).0 - self.leak;
        }
        let mut op = Operating {
            g,
            n: vb,
            d: vb,
            s: vs,
            x: self.cmp.lo,
            ..Operating::default()
        };
        self.sw.solve(vb, vs, self.cmp.lo, &mut op, 8, None);
        op.i_ch + op.igs - self.leak
    }

    fn buffer(&self, vin: f64) -> f64 {
        self.buf.clamp(self.buf_gain * (vin + self.buf_offset))
    }

    fn output_of(&self, vs: f64) -> f64 {
        self.out_amp.clamp(self.out_gain * (vs + self.out_offset))
    }

    /// The gate with D1 conducting from the drive `x` (R3's current through D1), never above
    /// its tracking level.
    fn clamped_gate(&self, vb: f64, x: f64) -> f64 {
        let mut v = 0.4;
        for _ in 0..3 {
            let i = ((vb - x - v) / (self.sw.r3 + self.sw.r4)).max(1e-12);
            v = self.sw.d1.voltage(i);
        }
        (x + v).min(vb + self.gate_offset)
    }

    /// [`SampleHold::clamped_gate`] with one refinement of the last drop (the audio thread's).
    fn clamped_gate_fast(&mut self, vb: f64, x: f64) -> f64 {
        let i = ((vb - x - self.v_d1) / (self.sw.r3 + self.sw.r4)).max(1e-12);
        self.v_d1 = self.sw.d1.voltage(i);
        (x + self.v_d1).min(vb + self.gate_offset)
    }

    fn track_step(&mut self, vb0: f64, vb1: f64, h: f64) {
        let d0 = vb0 - self.vs;
        let v1 = first_order(self.vs, vb0, vb1, h, self.c1 * self.track.at(d0));
        let d1 = vb1 - v1;
        let v = if (d1 - d0).abs() < 0.05 {
            v1
        } else {
            let r = self.track.at(0.5 * (d0 + d1));
            first_order(self.vs, vb0, vb1, h, self.c1 * r)
        };
        self.vs = v - h * self.leak / self.c1;
    }

    /// The solve's start where the last sample or substep did not solve: the gate where it was
    /// left, the channel at the table's current.
    fn seed(&mut self, vb: f64, x: f64) {
        if !self.op_valid {
            let d = vb - self.vs;
            let i = d / self.track.at(d);
            let n = vb - self.sw.r4 * i;
            self.op = Operating {
                g: self.g_last,
                i_ch: i,
                igs: 0.0,
                igd: 0.0,
                n,
                d: n,
                s: self.vs,
                x,
            };
            self.op_valid = true;
        }
    }

    /// The gate's charge into C1 as it moves from `g_old` to `g_new` (through Cgs whole; through
    /// Cgd the channel's share against R4).
    fn inject(&mut self, g_old: f64, g_new: f64, n: f64, gch: f64) {
        if g_old != g_new {
            let s = self.vs;
            let dq_gs = self.sw.q_gs(g_new - s) - self.sw.q_gs(g_old - s);
            let share = gch / (gch + 1.0 / self.sw.r4);
            let dq_gd = self.sw.q_gd(g_new - n) - self.sw.q_gd(g_old - n);
            self.vs += (dq_gs + share * dq_gd) / self.c1;
        }
    }

    /// One solved substep of `hs`, IC2.a's output linear from `vb0` to `vb1`, the drive moved
    /// from `x0` to `self.x`, the gate dynamic.
    fn solved_step(&mut self, vb0: f64, vb1: f64, hs: f64, x0: f64) {
        self.seed(vb0, x0);
        let mut op = self.op;
        self.sw.solve(vb1, self.vs, self.x, &mut op, 3, Some(hs));
        let gch = self.sw.ch.current(op.n, op.g, self.vs).1.abs();
        self.inject(self.g_last, op.g, op.n, gch);
        let delta = vb1 - self.vs;
        if op.i_ch.abs() > 1e-13 && op.i_ch * delta > 0.0 {
            self.vs = first_order(self.vs, vb0, vb1, hs, self.c1 * delta / op.i_ch);
        } else {
            self.vs += hs * op.i_ch / self.c1;
        }
        self.vs += hs * (op.igs - self.leak) / self.c1;
        self.op = op;
        self.g_last = op.g;
    }

    /// Holding, the drive settled low: the gate is D1's clamp; F1 is off unless C1 or IC2.a is
    /// low enough to bring the channel back.
    fn hold_step(&mut self, vb1: f64) {
        let g = self.clamped_gate_fast(vb1, self.x);
        if g < vb1.min(self.vs) + self.sw.ch.vto - 0.5 {
            let igs = self.sw.gate_j.current(g - self.vs).0;
            self.vs += self.h * (igs - self.leak) / self.c1;
            self.g_last = g;
            self.op_valid = false;
        } else {
            let x = self.x;
            self.solved_step(vb1, vb1, self.h, x);
        }
    }

    fn edge_step(&mut self, vb0: f64, vb1: f64, vd0: f64, vd1: f64) {
        let k = self.substeps;
        let hs = self.h / k as f64;
        for j in 0..k {
            let f0 = j as f64 / k as f64;
            let f1 = (j + 1) as f64 / k as f64;
            let vd = vd0 + (vd1 - vd0) * 0.5 * (f0 + f1);
            let target = self.cmp.rx * self.cmp.drive(vd);
            let x0 = self.x;
            self.x = (target + (self.x - target) * self.sub_decay).clamp(self.cmp.lo, self.cmp.hi);
            self.high_time = if self.x == self.cmp.hi {
                self.high_time + hs
            } else {
                0.0
            };
            let (va, vb) = (vb0 + (vb1 - vb0) * f0, vb0 + (vb1 - vb0) * f1);
            if self.high_time >= HANDOVER {
                self.track_step(va, vb, hs);
                self.g_last = vb + self.gate_offset;
                self.op_valid = false;
                continue;
            }
            // Off for certain: D1's clamp holds the gate well below pinch-off on both sides.
            let g = self.clamped_gate_fast(vb, self.x);
            if g < vb.min(self.vs) + self.sw.ch.vto - 0.5 {
                self.inject(self.g_last, g, vb, 0.0);
                let igs = self.sw.gate_j.current(g - self.vs).0;
                self.vs += hs * (igs - self.leak) / self.c1;
                self.g_last = g;
                self.op_valid = false;
            } else {
                self.solved_step(va, vb, hs, x0);
            }
        }
    }
}

/// The LED driver's DC network: R22 into TR1's base, R25 and D2 to ground, R26 and R27 on the
/// emitter, R24 and the LED from the collector to +15 V.
#[derive(Debug, Clone, Copy)]
struct LedDriver {
    q: md::Bjt,
    vt: f64,
    d2: Junction,
    led: md::Diode,
    r22: f64,
    r25: f64,
    r26: f64,
    r27: f64,
    r24: f64,
    vp: f64,
    vn: f64,
}

impl LedDriver {
    /// Gummel-Poon (ngspice, no ISE/ISC, NKF 0.5): collector and base currents.
    fn transistor(&self, vbe: f64, vbc: f64) -> (f64, f64) {
        let q = &self.q;
        let cbe = q.is * (lexp(vbe / self.vt).0 - 1.0);
        let cbc = q.is * (lexp(vbc / self.vt).0 - 1.0);
        let q1 = 1.0 / (1.0 - vbc / q.vaf);
        let q2 = cbe / q.ikf;
        let qb = q1 * (1.0 + (1.0 + 4.0 * q2).max(0.0).sqrt()) / 2.0;
        let cc = (cbe - cbc) / qb - cbc / q.br - GMIN * vbc;
        let cb = cbe / q.bf + GMIN * vbe + cbc / q.br + GMIN * vbc;
        (cc, cb)
    }

    /// The internal junctions' residuals at `vin` and the collector current.
    fn residual(&self, vin: f64, v: [f64; 2]) -> ([f64; 2], f64) {
        let (cc, cb) = self.transistor(v[0], v[1]);
        let ie = cc + cb;
        let ve = (ie + self.vn / self.r27) / (1.0 / self.r26 + 1.0 / self.r27);
        let e_int = ve + self.q.re * ie;
        let vbase = solve_monotone(
            |b| {
                let (i2, g2) = self.d2.current(-b);
                (
                    (vin - b) / self.r22 + i2 - b / self.r25 - cb,
                    -1.0 / self.r22 - g2 - 1.0 / self.r25,
                )
            },
            vin.min(0.0) - 2.0,
            vin.max(0.0) + 2.0,
            vin * self.r25 / (self.r22 + self.r25),
            false,
            1e-14,
        );
        let b_int = vbase - self.q.rb * cb;
        let led = Junction {
            is: self.led.is,
            nvt: self.led.n * self.vt,
        };
        let vled = led.voltage(cc) + self.led.rs * cc;
        let c_int = self.vp - vled - self.r24 * cc - self.q.rc * cc;
        ([b_int - e_int - v[0], b_int - c_int - v[1]], cc)
    }

    /// The LED's current at control `vin` (Newton from `guess`, which it updates).
    fn current(&self, vin: f64, guess: &mut [f64; 2]) -> Result<f64, String> {
        for _ in 0..500 {
            let (f, cc) = self.residual(vin, *guess);
            let d = 1e-7;
            let (fa, _) = self.residual(vin, [guess[0] + d, guess[1]]);
            let (fb, _) = self.residual(vin, [guess[0], guess[1] + d]);
            let j = [
                [(fa[0] - f[0]) / d, (fb[0] - f[0]) / d],
                [(fa[1] - f[1]) / d, (fb[1] - f[1]) / d],
            ];
            let det = j[0][0] * j[1][1] - j[0][1] * j[1][0];
            if !det.is_finite() || det == 0.0 {
                return Err(format!("LED driver singular at {vin} V"));
            }
            let mut s = [
                -(f[0] * j[1][1] - f[1] * j[0][1]) / det,
                -(f[1] * j[0][0] - f[0] * j[1][0]) / det,
            ];
            // Junction limiting: small steps where the junction conducts.
            for (k, sk) in s.iter_mut().enumerate() {
                let limit = if guess[k] + *sk > 0.3 { 0.05 } else { 1.0 };
                *sk = sk.clamp(-limit, limit);
            }
            guess[0] += s[0];
            guess[1] += s[1];
            if s[0].abs() < 1e-12 && s[1].abs() < 1e-12 && f[0].abs() < 1e-9 && f[1].abs() < 1e-9 {
                return Ok(cc);
            }
        }
        Err(format!("LED driver did not converge at {vin} V"))
    }
}

/// KLM-128's optical modulation VCA at HI. `step` takes `@mvca_input` and `@eg1_mvca` (J15 and
/// EG1's modulation output, one wire, D18) as ideal sources.
#[derive(Debug, Clone)]
pub struct ModulationVca {
    a_gain: f64,
    a_offset: f64,
    amp: Amp,
    r_fb: f64,
    ib: f64,
    a0: f64,
    dark_g: f64,
    lit_r: f64,
    exponent: f64,
    dark_pow: f64,
    i_ref: f64,
    decay: f64,
    foh: f64,
    led: Table,
    input_r: f64,
    // State.
    light: f64,
    u_prev: f64,
    g: f64,
    g_light: f64,
    out: f64,
}

impl ModulationVca {
    /// R23, ohm: IC3.b's output to `@mvca_output`.
    pub const OUTPUT_RESISTANCE: f64 = 470.0;

    pub fn new(cal: &Calibration, rate: f64) -> Result<Self, String> {
        let h = check_rate(rate)?;
        let p = cal.parts(&[Section::ModulationVca], &Panel::default())?;
        let (vp, vn) = rails()?;
        let vt = thermal_voltage();
        if ohms(&p, "R23")? != Self::OUTPUT_RESISTANCE {
            return Err("R23 differs from ModulationVca::OUTPUT_RESISTANCE".into());
        }
        let ic3a = opamp(&p, "IC3.a")?;
        let ic3b = opamp(&p, "IC3.b")?;
        let (r17, r15, r16, r14, r12) = (
            ohms(&p, "R17")?,
            ohms(&p, "R15")?,
            ohms(&p, "R16")?,
            ohms(&p, "R14")?,
            ohms(&p, "R12")?,
        );
        let vr2 = match find(&p, "VR2")?.kind {
            Kind::Rheostat { r, pos, .. } => (r * pos).max(POT_MIN),
            _ => return Err("VR2 is not a rheostat".into()),
        };
        let photo_name = subcircuit(&p, "PHOTO")?;
        if photo_name != md::HTV_PHOTO.name {
            return Err(format!("PHOTO: no law for {photo_name}"));
        }
        let photo = md::HTV_PHOTO;
        let q = card(
            &p,
            "TR1",
            md::BJTS,
            |k| match k {
                Kind::Q(m) => Some(*m),
                _ => None,
            },
            |c| c.name,
        )?;
        let d2 = diode(&p, "D2")?;
        let driver = LedDriver {
            q: *q,
            vt,
            d2: Junction {
                is: d2.is,
                nvt: d2.n * vt,
            },
            led: *photo.led,
            r22: ohms(&p, "R22")?,
            r25: ohms(&p, "R25")?,
            r26: ohms(&p, "R26")?,
            r27: ohms(&p, "R27")?,
            r24: ohms(&p, "R24")?,
            vp,
            vn,
        };
        let (lo, hi, step) = LED_TABLE;
        let count = ((hi - lo) / step).round() as usize + 1;
        let mut led = vec![0.0; count];
        let mut guess = [0.0, lo - vp];
        for (i, v) in led.iter_mut().enumerate() {
            *v = driver.current(lo + i as f64 * step, &mut guess)?;
        }
        let amp = Amp::new(ic3a, vp, vn);
        let fp = -ic3a.ib * r16;
        let den = 1.0 / r15 + (1.0 / r17 + 1.0 / r15) / ic3a.a0;
        let decay = (-h / photo.tau).exp();
        let mut m = ModulationVca {
            a_gain: -(1.0 / r17) / den,
            a_offset: (fp * (1.0 / r17 + 1.0 / r15) + ic3a.ib) / den,
            amp,
            r_fb: r14 + r12 * vr2 / (r12 + vr2),
            ib: ic3b.ib,
            a0: ic3b.a0,
            dark_g: 1.0 / photo.dark_r,
            lit_r: photo.lit_r,
            exponent: photo.exponent,
            dark_pow: (LIGHT_BASE + LIGHT_FLOOR).powf(photo.exponent),
            i_ref: photo.reference_i,
            decay,
            foh: (photo.tau / h) * (1.0 - decay),
            led: Table {
                lo,
                inv: 1.0 / step,
                y: led,
            },
            input_r: r17,
            light: 0.0,
            u_prev: 0.0,
            g: 0.0,
            g_light: f64::NAN,
            out: 0.0,
        };
        m.reset();
        Ok(m)
    }

    /// Power-on: both inputs at 0 V for a long time (the light at its 0 V level).
    pub fn reset(&mut self) {
        self.settle(0.0, 0.0);
    }

    /// The steady state at constant inputs (the light settled).
    pub fn settle(&mut self, input_v: f64, control_v: f64) {
        let u = self.target(finite(control_v));
        self.light = u;
        self.u_prev = u;
        self.update_g();
        self.out = self.output_at(finite(input_v));
    }

    /// One sample: `@mvca_input` and `@eg1_mvca`, V (the control linear across the sample);
    /// returns IC3.b's output (before R23).
    #[inline]
    pub fn step(&mut self, input_v: f64, control_v: f64) -> f64 {
        let u1 = self.target(finite(control_v));
        let a = self.decay;
        self.light =
            (a * self.light + u1 - a * self.u_prev - (u1 - self.u_prev) * self.foh).max(0.0);
        self.u_prev = u1;
        self.update_g();
        self.out = self.output_at(finite(input_v));
        self.out
    }

    /// Advances the photocoupler light-memory state without evaluating the algebraic conductance
    /// `powf` or amplifier output (exact when `VCA OUT` is unpatched; next `step()` computes the
    /// exact output from the up-to-date `light` state).
    #[inline]
    pub fn step_state_only(&mut self, control_v: f64) {
        let u1 = self.target(finite(control_v));
        let a = self.decay;
        self.light =
            (a * self.light + u1 - a * self.u_prev - (u1 - self.u_prev) * self.foh).max(0.0);
        self.u_prev = u1;
    }

    /// IC3.b's output (before R23), V.
    pub fn output(&self) -> f64 {
        self.out
    }

    /// The light state (the law's LED current over its reference current, remembered).
    pub fn light(&self) -> f64 {
        self.light
    }

    /// The cell's conductance, S.
    pub fn cell_conductance(&self) -> f64 {
        self.g
    }

    /// The LED's DC current, A, at control `control_v`.
    pub fn led_current(&self, control_v: f64) -> f64 {
        self.led.at(finite(control_v))
    }

    /// `@mvca_input`'s load, ohm (R17 into IC3.a's virtual ground).
    pub fn input_resistance(&self) -> f64 {
        self.input_r
    }

    /// The light state the LED current at `control_v` settles to.
    fn target(&self, control_v: f64) -> f64 {
        let i = self.led.at(control_v);
        (0.5 * (i + (i * i + LED_SMOOTH).sqrt()) - LED_OFFSET) / self.i_ref
    }

    fn update_g(&mut self) {
        if self.light != self.g_light {
            let lp = 0.5 * (self.light + (self.light * self.light + LIGHT_SMOOTH).sqrt());
            self.g =
                self.dark_g + ((LIGHT_BASE + lp).powf(self.exponent) - self.dark_pow) / self.lit_r;
            self.g_light = self.light;
        }
    }

    fn output_at(&self, vin: f64) -> f64 {
        let fd = self.amp.clamp(self.a_gain * vin + self.a_offset);
        let g = self.g;
        let d = (self.ib - g * fd) / (1.0 / self.r_fb + (g + 1.0 / self.r_fb) / self.a0);
        self.amp.clamp(d)
    }
}

/// The printed centre-tapped 10KB wheel (5k halves on a grounded midpoint) and the MS-102
/// button.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wheel {
    lower_r: f64,
    upper_r: f64,
    vp: f64,
    vn: f64,
    closed_r: f64,
    open_r: f64,
    pos: f64,
    pressed: bool,
}

impl Wheel {
    pub fn new(cal: &Calibration) -> Result<Self, String> {
        let parts = |wheel: f64, button_pressed: bool| {
            cal.parts(
                &[Section::Wheel],
                &Panel {
                    wheel,
                    button_pressed,
                    ..Panel::default()
                },
            )
        };
        let pot = |p: &[Part], name: &str| match find(p, name)?.kind {
            Kind::Pot { r, .. } => Ok(r),
            _ => Err(format!("{name} is not a pot")),
        };
        let (vp, vn) = rails()?;
        let closed_r = match find(&parts(0.5, true)?, "MS-102.contact")?.kind {
            Kind::Link(r) => r,
            _ => return Err("MS-102.contact is not a contact".into()),
        };
        Ok(Wheel {
            lower_r: pot(&parts(0.25, false)?, "WHEEL.lower")?,
            upper_r: pot(&parts(0.75, false)?, "WHEEL.upper")?,
            vp,
            vn,
            closed_r,
            open_r: ohms(&parts(0.5, false)?, "HELPER.button_anchor")?,
            pos: 0.5,
            pressed: false,
        })
    }

    /// The wheel's electrical position, 0 (down, towards -15 V) to 1 (up), 0.5 the detent.
    pub fn set_position(&mut self, pos: f64) {
        self.pos = if pos.is_finite() {
            pos.clamp(0.0, 1.0)
        } else {
            0.5
        };
    }

    pub fn set_button(&mut self, pressed: bool) {
        self.pressed = pressed;
    }

    pub fn position(&self) -> f64 {
        self.pos
    }

    /// `@wheel`'s Thevenin voltage, V, and source resistance, ohm.
    pub fn output(&self) -> (f64, f64) {
        self.thevenin(self.pos)
    }

    /// `@wheel` at `pos` as `circuit::wheel` writes it: one half fixed, the other a pot at the
    /// lab's halves (each section at least `POT_MIN`).
    pub fn thevenin(&self, pos: f64) -> (f64, f64) {
        let pos = if pos.is_finite() {
            pos.clamp(0.0, 1.0)
        } else {
            0.5
        };
        let (r, f, top, bottom) = if pos <= 0.5 {
            (self.lower_r, pos * 2.0, 0.0, self.vn)
        } else {
            (self.upper_r, (pos - 0.5) * 2.0, self.vp, 0.0)
        };
        let lower = (r * f).clamp(POT_MIN, r - POT_MIN);
        let upper = r - lower;
        (bottom + (top - bottom) * lower / r, upper * lower / r)
    }

    /// The button: pressed, and `@button`'s resistance to ground, ohm (the closed contact, or
    /// the open helper anchor).
    pub fn button(&self) -> (bool, f64) {
        (
            self.pressed,
            if self.pressed {
                self.closed_r
            } else {
                self.open_r
            },
        )
    }
}
