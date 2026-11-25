//! EG2-specific hybrid event model. No shared network/stepper is used here.
//! Device equations are used only to prepare circuit-derived transfer/flow tables.
//! See docs/realtime/eg2-hi.md for the reduction and its validation status.

use crate::adapt;
use ms20_circuit::{
    Panel, Trims,
    circuit::{self, Build},
    devices,
    part::{Kind, POT_MIN, Section},
};
use plugin_kit_circuit::dev::{BjtP, MosP};
use std::sync::Arc;

const NQ: usize = 64;
const NH: usize = 128;
const QMIN: f64 = -16.0;
const QMAX: f64 = 1.0;
const HMAX: f64 = 15.01;
const ROOT_CAP: usize = 64;

#[derive(Debug, Clone, Copy, Default)]
pub struct EventCounters {
    pub events: u64,
    pub roots: u64,
    pub iterations: u64,
    pub capped: u64,
}

fn root(
    c: &mut EventCounters,
    lo: f64,
    hi: f64,
    f: impl FnMut(f64) -> f64,
    tol: f64,
) -> Result<f64, String> {
    root_with_cap(c, lo, hi, f, tol, ROOT_CAP)
}
fn root_with_cap(
    c: &mut EventCounters,
    lo: f64,
    hi: f64,
    mut f: impl FnMut(f64) -> f64,
    tol: f64,
    cap: usize,
) -> Result<f64, String> {
    c.roots += 1;
    let (mut a, mut b) = (lo, hi);
    let (mut fa, mut fb) = (f(a), f(b));
    if !fa.is_finite() || !fb.is_finite() || fa * fb > 0.0 {
        return Err(format!("unbracketed EG2 root: {a} {b}: {fa} {fb}"));
    }
    if fa == 0.0 {
        return Ok(a);
    }
    if fb == 0.0 {
        return Ok(b);
    }
    if fa.abs() < fb.abs() {
        std::mem::swap(&mut a, &mut b);
        std::mem::swap(&mut fa, &mut fb);
    }
    let (mut last, mut flast) = (a, fa);
    let mut previous = a;
    let mut bisected = true;
    for _ in 0..cap {
        c.iterations += 1;
        if (b - a).abs() <= tol || 0.5 * (a + b) == a || 0.5 * (a + b) == b {
            return Ok(b);
        }
        let mut at = if fa != flast && fb != flast {
            a * fb * flast / ((fa - fb) * (fa - flast))
                + b * fa * flast / ((fb - fa) * (fb - flast))
                + last * fa * fb / ((flast - fa) * (flast - fb))
        } else {
            b - fb * (b - a) / (fb - fa)
        };
        let near = (3.0 * a + b) * 0.25;
        let unsafe_step = at < near.min(b)
            || at > near.max(b)
            || if bisected {
                (at - b).abs() >= (b - last).abs() * 0.5 || (b - last).abs() < tol
            } else {
                (at - b).abs() >= (last - previous).abs() * 0.5 || (last - previous).abs() < tol
            };
        if !at.is_finite() || unsafe_step {
            at = 0.5 * (a + b);
            bisected = true;
        } else {
            bisected = false;
        }
        let value = f(at);
        if !value.is_finite() {
            return Err("non-finite EG2 root".into());
        }
        if value == 0.0 {
            return Ok(at);
        }
        previous = last;
        last = b;
        flast = fb;
        if fa * value < 0.0 {
            b = at;
            fb = value;
        } else {
            a = at;
            fa = value;
        }
        if fa.abs() < fb.abs() {
            std::mem::swap(&mut a, &mut b);
            std::mem::swap(&mut fa, &mut fb);
        }
    }
    c.capped += 1;
    Err("EG2 closed-form event root capped".into())
}

fn phi1(z: f64) -> f64 {
    if z.abs() < 1e-6 {
        1.0 + z * (0.5 + z / 6.0)
    } else {
        libm::expm1(z) / z
    }
}
fn phi2(z: f64) -> f64 {
    if z.abs() < 1e-4 {
        0.5 + z * (1.0 / 6.0 + z * (1.0 / 24.0 + z / 120.0))
    } else {
        (libm::expm1(z) - z) / (z * z)
    }
}
fn ramp(x: f64, a: f64, b: f64, c: f64, h: f64, v: f64, t: f64) -> f64 {
    x + (a * x + b + c * h) * t * phi1(a * t) + c * v * t * t * phi2(a * t)
}

#[derive(Debug, Clone)]
struct Parts {
    vp: f64,
    vn: f64,
    r: std::collections::HashMap<String, f64>,
    n: MosP,
    p: MosP,
    bjt: BjtP,
    bjt_card: devices::Bjt,
    diode: devices::Diode,
    gate: devices::Cmos,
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
        let mut r = std::collections::HashMap::new();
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
                .ok_or("missing part")?
                .kind
            {
                Kind::Subcircuit { model, .. } | Kind::Q(model) | Kind::D(model) => Ok(model),
                _ => Err(format!("wrong device {name}")),
            }
        };
        let gate = **devices::CMOS
            .iter()
            .find(|m| m.name == model("IC23.a").unwrap_or(""))
            .ok_or("IC23 card")?;
        for name in ["IC23.b", "IC23.c", "IC23.d", "IC23.e", "IC23.f"] {
            if model(name)? != gate.name {
                return Err("different IC23 gate cards".into());
            }
        }
        let lib = adapt::circuit().library;
        let mos = |suffix: &str| -> Result<MosP, String> {
            Ok(MosP::new(
                lib.mos
                    .iter()
                    .find(|m| m.name == format!("{}_{suffix}", gate.name))
                    .ok_or("MOS card")?,
            ))
        };
        let bjt_card = **devices::BJTS
            .iter()
            .find(|m| m.name == model("Q21").unwrap_or(""))
            .ok_or("Q21 card")?;
        if model("Q22")? != bjt_card.name {
            return Err("different Q21/Q22 cards".into());
        }
        let bjt = BjtP::new(
            lib.bjts
                .iter()
                .find(|m| m.name == bjt_card.name)
                .ok_or("BJT card")?,
        );
        let diode = **devices::DIODES
            .iter()
            .find(|d| d.name == model("D28").unwrap_or(""))
            .ok_or("D28 card")?;
        for name in ["D26", "D27", "D29", "D30", "D31"] {
            if model(name)? != diode.name {
                return Err("different EG2 diode cards".into());
            }
        }
        let rail = |n: &str| {
            circuit::RAILS
                .iter()
                .find(|(name, _)| *name == n)
                .map(|(_, v)| *v)
                .ok_or("rail")
        };
        Ok(Self {
            vp: rail("vp")?,
            vn: rail("vn")?,
            r,
            n: mos("N")?,
            p: mos("P")?,
            bjt,
            bjt_card,
            diode,
            gate,
        })
    }
    fn v(&self, name: &str) -> f64 {
        self.r[name]
    }
    fn channel(m: &MosP, sign: f64, d: f64, s: f64, g: f64, bulk: f64) -> (f64, f64, f64) {
        let v = [
            sign * (g - s),
            sign * (d - s),
            sign * (bulk - s),
            sign * (bulk - d),
        ];
        let mut i = [0.0; 3];
        let mut j = [0.0; 12];
        m.eval(&v, &mut i, &mut j);
        (sign * i[0], j[1], -j[0] - j[1])
    }
    fn inv(&self, x: f64, c: &mut EventCounters) -> Result<(f64, f64), String> {
        let current = |y: f64| {
            let (n, nd, _) = Self::channel(&self.n, 1.0, y, 0.0, x, 0.0);
            let (p, pd, _) = Self::channel(&self.p, -1.0, y, self.vp, x, self.vp);
            (n + p, nd + pd)
        };
        let y = root(c, 0.0, self.vp, |v| current(v).0, 1e-12)?;
        let mut i = [0.0; 3];
        let mut j = [0.0; 12];
        self.n.eval(&[x, y, 0.0, -y], &mut i, &mut j);
        let gn = j[0];
        self.p.eval(
            &[self.vp - x, self.vp - y, 0.0, y - self.vp],
            &mut i,
            &mut j,
        );
        let gp = j[0];
        Ok((y, -(gn + gp) / current(y).1))
    }
    fn diode_drop(&self, i: f64) -> f64 {
        self.diode.n
            * plugin_kit_circuit::dev::vt()
            * libm::log1p((i / self.diode.is).max(-0.999999999999))
            + self.diode.rs * i
    }
    fn diode_current(&self, v: f64, c: &mut EventCounters) -> Result<f64, String> {
        if v < -1.0 {
            return Ok(-self.diode.is);
        }
        let mut hi = (v.max(0.0) / self.diode.rs).max(self.diode.is);
        let mut found = false;
        for _ in 0..ROOT_CAP {
            if self.diode_drop(hi) >= v {
                found = true;
                break;
            }
            c.iterations += 1;
            hi *= 2.0;
        }
        if !found {
            c.capped += 1;
            return Err("diode bracket capped".into());
        }
        root(
            c,
            -self.diode.is * (1.0 - 1e-12),
            hi,
            |i| self.diode_drop(i) - v,
            1e-15,
        )
    }
    /// A grounded NPN between two external Thevenin sources. Its internal RB/RE/RC
    /// and the shared Gummel-Poon currents are retained; this is prepare-time only.
    fn npn(
        &self,
        vb: f64,
        rb: f64,
        vc: f64,
        rc: f64,
        c: &mut EventCounters,
    ) -> Result<(f64, f64, f64, f64, f64), String> {
        self.npn_with_cap(vb, rb, vc, rc, c, 96)
    }
    fn npn_with_cap(
        &self,
        vb: f64,
        rb: f64,
        vc: f64,
        rc: f64,
        c: &mut EventCounters,
        cap: usize,
    ) -> Result<(f64, f64, f64, f64, f64), String> {
        c.roots += 1;
        let m = self.bjt_card;
        let (mut be, mut bc) = (0.6, (0.6 - vc).min(0.6));
        let vt = plugin_kit_circuit::dev::vt();
        let crit = vt * libm::log(vt / (std::f64::consts::SQRT_2 * m.is));
        for _ in 0..cap {
            c.iterations += 1;
            let mut o = [0.0; 4];
            let mut j = [0.0; 8];
            self.bjt.eval(&[be, bc], &mut o, &mut j);
            let (ic, ib) = (o[0], o[1]);
            let ve = m.re * (ic + ib);
            let fb = be + ve + (m.rb + rb) * ib - vb;
            let fc = be - bc + ve + (m.rc + rc) * ic - vc;
            let (j00, j01) = (
                1.0 + m.re * (j[0] + j[2]) + (m.rb + rb) * j[2],
                m.re * (j[1] + j[3]) + (m.rb + rb) * j[3],
            );
            let (j10, j11) = (
                1.0 + m.re * (j[0] + j[2]) + (m.rc + rc) * j[0],
                -1.0 + m.re * (j[1] + j[3]) + (m.rc + rc) * j[1],
            );
            let det = j00 * j11 - j01 * j10;
            let db = (fb * j11 - fc * j01) / det;
            let dc = (fc * j00 - fb * j10) / det;
            if !db.is_finite() || !dc.is_finite() {
                return Err("non-finite prepare-time NPN solve".into());
            }
            if db.abs().max(dc.abs()) < 1e-11 {
                // First charge moment of the eliminated grounded NPN. The
                // intrinsic base/collector charges add current to both KCL rows.
                let cb0 = m.re * j[4] + (m.rb + rb) * (j[4] + j[6]);
                let cb1 = m.re * j[5] + (m.rb + rb) * (j[5] + j[7]);
                let cc0 = m.re * j[4] - (m.rc + rc) * j[6];
                let cc1 = m.re * j[5] - (m.rc + rc) * j[7];
                let w0 = 1.0 + m.re * (j[0] + j[2]) + m.rc * j[0];
                let w1 = -1.0 + m.re * (j[1] + j[3]) + m.rc * j[1];
                let moment = |z0: f64, z1: f64| {
                    let r0 = cb0 * z0 + cb1 * z1;
                    let r1 = cc0 * z0 + cc1 * z1;
                    let d0 = -(j11 * r0 - j01 * r1) / det;
                    let d1 = -(-j10 * r0 + j00 * r1) / det;
                    w0 * d0
                        + w1 * d1
                        + (m.re * j[4] - m.rc * j[6]) * z0
                        + (m.re * j[5] - m.rc * j[7]) * z1
                };
                let ca00 = (j11 * cb0 - j01 * cc0) / det;
                let ca01 = (j11 * cb1 - j01 * cc1) / det;
                let ca10 = (-j10 * cb0 + j00 * cc0) / det;
                let ca11 = (-j10 * cb1 + j00 * cc1) / det;
                let tr = ca00 + ca11;
                let dc = ca00 * ca11 - ca01 * ca10;
                let discriminant = tr * tr - 4.0 * dc;
                let tau = if discriminant >= 0.0 {
                    0.5 * (tr + discriminant.sqrt())
                } else {
                    2.0 * dc / tr
                };
                if !tau.is_finite() || tau <= 0.0 {
                    return Err("non-passive NPN charge reduction".into());
                }
                return Ok((
                    be + ve + m.rb * ib,
                    be - bc + ve + m.rc * ic,
                    moment(j11 / det, -j10 / det),
                    moment(-j01 / det, j00 / det),
                    tau,
                ));
            }
            be = plugin_kit_circuit::run::pnjlim(be - db, be, vt, crit).0;
            bc = plugin_kit_circuit::run::pnjlim(bc - dc, bc, vt, crit).0;
        }
        c.capped += 1;
        Err("prepare-time NPN solve capped".into())
    }
}

#[derive(Debug, Clone, Copy)]
struct PulsePoint {
    f: f64,
    pulse: f64,
    col: f64,
}
#[derive(Debug, Clone, Copy)]
struct Plane {
    a: f64,
    b: f64,
    c: f64,
}
#[derive(Debug)]
struct MemoryData {
    p: Parts,
    q_on: [Vec<PulsePoint>; 2],
    h: [Vec<Plane>; 4],
    trip: f64,
    trigger: f64,
    col_on: f64,
    fold: f64,
    delay: Vec<(f64, f64)>,
    prep: EventCounters,
}

impl MemoryData {
    fn prepare(p: Parts) -> Result<Self, String> {
        let mut count = EventCounters::default();
        let vt = plugin_kit_circuit::dev::vt();
        let m = p.bjt_card;
        // Q22's midpoint transfer, including its base/emitter series drops.
        let ic = p.vp * 0.5 / p.v("R185");
        let be = root(
            &mut count,
            0.0,
            0.9,
            |be| {
                let mut o = [0.0; 4];
                let mut j = [0.0; 8];
                p.bjt.eval(&[be, be - p.vp * 0.5], &mut o, &mut j);
                o[0] - ic
            },
            1e-12,
        )?;
        let mut o = [0.0; 4];
        let mut j = [0.0; 8];
        p.bjt.eval(&[be, be - p.vp * 0.5], &mut o, &mut j);
        let vb = be + m.rb * o[1] + m.re * (o[0] + o[1]);
        let i27 = o[1] + vb / p.v("R186");
        let pull = vb + i27 * p.v("R187") + p.diode_drop(i27);
        let i31 = (p.vp - pull) / p.v("R193") - i27;
        let trigger = pull - p.diode_drop(i31);
        // Saturated Q22's rail source. D27's small-signal drop is updated to the
        // bias current; D31's small resting shunt is included in the next revision.
        let mut drop = 0.5;
        let mut col_on = 0.1;
        for _ in 0..4 {
            let rb0 = p.v("R193") + p.v("R187");
            let rb = 1.0 / (1.0 / rb0 + 1.0 / p.v("R186"));
            let vbth = (p.vp - drop) * rb / rb0;
            let (base, col, _, _, _) = p.npn(vbth, rb, p.vp, p.v("R185"), &mut count)?;
            col_on = col;
            drop = p.diode_drop((p.vp - drop - base) / rb0);
        }
        let mut inner = EventCounters::default();
        let mut compound = |x: f64| -> Result<(f64, f64), String> {
            let (b, db) = p.inv(x, &mut inner)?;
            let (y, dy) = p.inv(b, &mut inner)?;
            Ok((y, db * dy))
        };
        let ratio = p.v("R190") / p.v("R188");
        let feedback = ratio / (1.0 + ratio);
        let xf = root(
            &mut count,
            0.0,
            p.vp * 0.5,
            |x| compound(x).map_or(f64::NAN, |(_, d)| feedback * d - 1.0),
            1e-12,
        )?;
        let fold = (1.0 + ratio) * xf - ratio * compound(xf)?.0;
        let tau1 = (p.v("R190") * p.v("R188") / (p.v("R190") + p.v("R188")) + p.gate.protection_r)
            * p.gate.cin;
        let tau2 = (p.v("R189") + p.gate.protection_r) * p.gate.cin;
        let mut delay = Vec::new();
        // Prepared regeneration threshold versus local C42 slew. Each interval
        // solves a scalar affine RC with a ramp input in closed form.
        for k in 0..64 {
            let speed = libm::exp(libm::log(0.05) + k as f64 / 63.0 * libm::log(5000.0 / 0.05));
            let h0 = fold - (0.05f64).max(speed * (tau1 + tau2) * 32.0);
            let mut x = root(
                &mut count,
                0.0,
                xf,
                |x| x - feedback * compound(x).map_or(f64::NAN, |v| v.0) - h0 / (1.0 + ratio),
                1e-12,
            )?;
            let mut h = h0;
            while x < p.vp * 0.5 - 1e-12 {
                let dx = if x < xf - 0.08 { 0.02 } else { 0.00025 };
                let target = (x + dx).min(p.vp * 0.5);
                let (g0, _) = compound(x)?;
                let (g1, _) = compound(target)?;
                let (_, dg) = compound(0.5 * (x + target))?;
                let gain = feedback * dg;
                let lambda = 0.5
                    * (-1.0 / tau1 - 1.0 / tau2
                        + ((1.0 / tau1 - 1.0 / tau2).powi(2) + 4.0 * gain / (tau1 * tau2)).sqrt());
                let tau = if (gain - 1.0).abs() < 1e-5 {
                    tau1 + tau2
                } else {
                    (gain - 1.0) / lambda
                };
                let f0 = (-x + feedback * g0) / tau;
                let f1 = (-target + feedback * g1) / tau;
                let a = (f1 - f0) / (target - x);
                let b = f0 - a * x;
                let c = 1.0 / ((1.0 + ratio) * tau);
                let mut hi = ((2.0 * (target - x) / (c * speed)).sqrt()).max(1e-9);
                let fun = |t: f64| ramp(x, a, b, c, h, speed, t) - target;
                let mut n = 0;
                while fun(hi) < 0.0 && n < ROOT_CAP {
                    hi *= 2.0;
                    n += 1;
                }
                count.iterations += n as u64;
                if n == ROOT_CAP && fun(hi) < 0.0 {
                    count.capped += 1;
                    return Err(format!("latch bracket capped: {count:?}"));
                }
                if !fun(hi).is_finite() {
                    hi = hi.min(100.0 / a.abs().max(1.0));
                }
                let dt = root(&mut count, 0.0, hi, fun, 1e-12)?;
                h += speed * dt;
                x = target;
            }
            delay.push((libm::log(speed), h));
        }
        // IC23.f output is loaded by R189/D29 at the IC23.c midpoint.
        let y = p.vp * 0.5;
        let i29 = (p.vp - y) / p.v("R189");
        let fout = y - p.diode_drop(i29);
        let trip = root(
            &mut count,
            0.0,
            p.vp,
            |input| {
                let (n, _, _) = Parts::channel(&p.n, 1.0, fout, 0.0, input, 0.0);
                let (pm, _, _) = Parts::channel(&p.p, -1.0, fout, p.vp, input, p.vp);
                n + pm - i29
            },
            1e-12,
        )?;
        let mut q_on: [Vec<PulsePoint>; 2] = [Vec::new(), Vec::new()];
        for (mode, points) in q_on.iter_mut().enumerate() {
            let source = if mode == 0 { col_on } else { p.vp };
            let rout = if mode == 0 {
                m.rc + vt / (p.vp / p.v("R185"))
            } else {
                p.v("R185")
            };
            for k in 0..=NQ {
                let q = QMIN + (QMAX - QMIN) * k as f64 / NQ as f64;
                let reverse_ac = (source + q + rout * p.diode.is) / (1.0 + rout / p.v("R191"));
                if reverse_ac + p.diode.is * p.v("R192") < -1.0 {
                    let j = reverse_ac / p.v("R191") - p.diode.is;
                    points.push(PulsePoint {
                        f: -j / p.v("C43"),
                        pulse: -p.diode.is * p.v("R192"),
                        col: source - rout * j,
                    });
                    continue;
                }
                // Parametrise by diode current; the two resistor KCL equations
                // make q a strictly increasing function of it.
                let rq = p.v("R192");
                let r1 = p.v("R191");
                let current = root(
                    &mut count,
                    -p.diode.is * (1.0 - 1e-12),
                    0.001,
                    |i| {
                        let pulse = i * rq;
                        let ac = pulse + p.diode_drop(i);
                        let j = ac / r1 + i;
                        ac - source + rout * j - q
                    },
                    1e-15,
                )?;
                let pulse = current * rq;
                let ac = pulse + p.diode_drop(current);
                let j = ac / r1 + current;
                points.push(PulsePoint {
                    f: -j / p.v("C43"),
                    pulse,
                    col: source - rout * j,
                });
            }
        }
        let mut h: [Vec<Plane>; 4] = std::array::from_fn(|_| Vec::new());
        for (mode, table) in h.iter_mut().enumerate() {
            let key = mode / 2;
            let hold_high = mode % 2 == 1;
            let mut values = vec![0.0; (NH + 1) * (NQ + 1)];
            for ih in 0..=NH {
                let hv = HMAX * ih as f64 / NH as f64;
                for iq in 0..=NQ {
                    let gate = q_on[key][iq].col;
                    let rh = p.v("VR34");
                    let u = root(
                        &mut count,
                        -0.02,
                        p.vp + 0.02,
                        |u| {
                            let (n, _, _) = Parts::channel(&p.n, 1.0, u, 0.0, gate, 0.0);
                            let (pm, _, _) = Parts::channel(&p.p, -1.0, u, p.vp, gate, p.vp);
                            n + pm + (u - hv) / rh
                                - p.diode_current(hv - u, &mut inner).unwrap_or(f64::NAN)
                        },
                        1e-12,
                    )?;
                    let (n, _, _) = Parts::channel(&p.n, 1.0, u, 0.0, gate, 0.0);
                    let (pm, _, _) = Parts::channel(&p.p, -1.0, u, p.vp, gate, p.vp);
                    values[ih * (NQ + 1) + iq] = (-n
                        - pm
                        - (hv - if hold_high { p.vp } else { 0.0 }) / (p.v("R190") + p.v("R188")))
                        / p.v("C42");
                }
            }
            let dh = HMAX / NH as f64;
            let dq = (QMAX - QMIN) / NQ as f64;
            for ih in 0..NH {
                for iq in 0..NQ {
                    let f00 = values[ih * (NQ + 1) + iq];
                    let f10 = values[(ih + 1) * (NQ + 1) + iq];
                    let f01 = values[ih * (NQ + 1) + iq + 1];
                    let f11 = values[(ih + 1) * (NQ + 1) + iq + 1];
                    let a = (f10 + f11 - f00 - f01) / (2.0 * dh);
                    let c = (f01 + f11 - f00 - f10) / (2.0 * dq);
                    let b = 0.25 * (f00 + f10 + f01 + f11)
                        - a * ((ih as f64 + 0.5) * dh)
                        - c * (QMIN + (iq as f64 + 0.5) * dq);
                    table.push(Plane { a, b, c });
                }
            }
        }
        count.roots += inner.roots;
        count.iterations += inner.iterations;
        count.capped += inner.capped;
        Ok(Self {
            p,
            q_on,
            h,
            trip,
            trigger,
            col_on,
            fold,
            delay,
            prep: count,
        })
    }
    fn critical(&self, speed: f64, rising: bool) -> f64 {
        let l = libm::log(speed.clamp(0.05, 5000.0));
        let k = self
            .delay
            .partition_point(|p| p.0 < l)
            .clamp(1, self.delay.len() - 1);
        let (a, b) = (self.delay[k - 1], self.delay[k]);
        let h = a.1 + (b.1 - a.1) * (l - a.0) / (b.0 - a.0);
        if rising { h } else { self.p.vp - h }
    }
}

/// One triangular affine RC segment: q is independent, h is driven by q.
#[derive(Debug, Clone, Copy)]
struct MemoryCurve {
    q: f64,
    h: f64,
    qa: f64,
    qb: f64,
    p: Plane,
}
impl MemoryCurve {
    fn at(&self, t: f64) -> (f64, f64) {
        let q0 = self.q;
        let qinf = -self.qb / self.qa;
        let qdelta = q0 - qinf;
        let hforce = self.p.b + self.p.c * qinf;
        let hd0 = self.p.a * self.h + hforce;
        let divided = if ((self.p.a - self.qa) * t).abs() < 1e-5 {
            libm::exp(self.qa * t) * t * phi1((self.p.a - self.qa) * t)
        } else {
            (libm::exp(self.p.a * t) - libm::exp(self.qa * t)) / (self.p.a - self.qa)
        };
        let h = self.h + hd0 * t * phi1(self.p.a * t) + self.p.c * qdelta * divided;
        (qinf + qdelta * libm::exp(self.qa * t), h)
    }
    fn hd(&self, t: f64) -> f64 {
        let (q, h) = self.at(t);
        self.p.a * h + self.p.b + self.p.c * q
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    TriggerOn,
    TriggerOff,
    HoldOn,
    HoldOff,
    AttackOn,
    AttackOff,
}

#[derive(Debug, Clone, Copy)]
struct CompPoint {
    f: f64,
    gate: f64,
    lag_e: f64,
    lag_x: f64,
    tau: f64,
}
#[derive(Debug, Clone, Copy)]
struct Drive {
    lower: f64,
    upper: f64,
    source: f64,
    ron: f64,
    center: f64,
    slope: f64,
}
#[derive(Debug, Clone, Copy)]
struct ControlCell {
    flow: Plane,
    gate: f64,
    lo: f64,
    hi: f64,
    eq: f64,
    de: f64,
    dx: f64,
    dp: f64,
    pin: f64,
    le: f64,
    lx: f64,
    lp: f64,
    tau: f64,
}
#[derive(Debug)]
struct CompData {
    p: Parts,
    es: Vec<f64>,
    xs: Vec<f64>,
    points: [Vec<CompPoint>; 2],
    cap: f64,
    tau: f64,
    drives: Vec<Drive>,
    switch_pin: f64,
    prep: EventCounters,
}
impl CompData {
    fn prepare(p: Parts) -> Result<Self, String> {
        let mut count = EventCounters::default();
        let mut es = vec![-0.01];
        for k in 0..20 {
            es.push(k as f64 * 0.2);
        }
        for k in 0..=550 {
            es.push(3.8 + k as f64 * 0.004);
        }
        for k in 1..=140 {
            es.push(6.0 + k as f64 * 0.1);
        }
        es.sort_by(f64::total_cmp);
        es.dedup_by(|a, b| (*a - *b).abs() < 1e-10);
        let xs: Vec<_> = (0..=128).map(|k| -16.0 + k as f64 * 0.25).collect();
        let cap = p.v("C41") + p.gate.cin;
        let tau = (p.v("R183") + p.gate.protection_r) * p.gate.cin;
        let mut points: [Vec<CompPoint>; 2] = [Vec::new(), Vec::new()];
        for (state, table) in points.iter_mut().enumerate() {
            let rail = if state == 0 { 0.0 } else { p.vp };
            let gon = p.gate.kp * (p.vp - p.gate.vto);
            let ron = 1.0 / gon;
            let rfeedback = p.v("R182") + ron;
            let rb = 1.0 / (1.0 / p.v("R181") + 1.0 / p.v("R176") + 1.0 / rfeedback);
            let rc = 1.0 / (1.0 / p.v("R184") + 1.0 / p.v("R200"));
            for &e in &es {
                for &x in &xs {
                    let vb = (e / p.v("R181") + p.vn / p.v("R176") + rail / rfeedback) * rb;
                    let vc = (p.vp / p.v("R184") + x / p.v("R200")) * rc;
                    let (base, col, lb, lc, tau) = p
                        .npn(vb, rb, vc, rc, &mut count)
                        .map_err(|err| format!("Q21 state {state}, env {e}, C41 {x}: {err}"))?;
                    let gate = (gon * rail + base / p.v("R182")) / (gon + 1.0 / p.v("R182"));
                    let protection = if x < -0.6 {
                        (-0.6 - x) / (p.v("R183") + p.gate.protection_r)
                    } else {
                        0.0
                    };
                    table.push(CompPoint {
                        f: ((col - x) / p.v("R200") + protection) / cap,
                        gate,
                        lag_e: lb * rb / p.v("R181"),
                        lag_x: lc * rc / p.v("R200"),
                        tau,
                    });
                }
            }
        }
        let mut boundaries = Vec::new();
        for k in 0..60 {
            let output = p.vp - 0.125 - k as f64 * 0.25;
            let input = root(
                &mut count,
                0.0,
                p.vp,
                |x| {
                    let (n, _, _) = Parts::channel(&p.n, 1.0, output, 0.0, x, 0.0);
                    let (pm, _, _) = Parts::channel(&p.p, -1.0, output, p.vp, x, p.vp);
                    n + pm
                },
                1e-12,
            )?;
            boundaries.push(input);
        }
        let mut drives = Vec::new();
        drives.push(Drive {
            lower: -1.0,
            upper: p.gate.vto,
            source: p.vp,
            ron: 1.0 / (p.gate.kp * (p.vp - p.gate.vto)),
            center: 0.0,
            slope: 0.0,
        });
        for k in 0..=60 {
            let source = if k == 0 {
                p.vp - 0.0625
            } else if k == 60 {
                0.0625
            } else {
                p.vp - k as f64 * 0.25
            };
            let lower = if k == 0 {
                p.gate.vto
            } else {
                boundaries[k - 1]
            };
            let upper = if k == 60 {
                p.vp - p.gate.vto
            } else {
                boundaries[k]
            };
            let input = 0.5 * (lower + upper);
            let (_, gn, _) = Parts::channel(&p.n, 1.0, source, 0.0, input, 0.0);
            let (_, gp, _) = Parts::channel(&p.p, -1.0, source, p.vp, input, p.vp);
            drives.push(Drive {
                lower,
                upper,
                source,
                ron: 1.0 / (gn + gp),
                center: input,
                slope: -if k == 0 || k == 60 { 0.125 } else { 0.25 } / (upper - lower),
            });
        }
        drives.push(Drive {
            lower: p.vp - p.gate.vto,
            upper: p.vp + 1.0,
            source: 0.0,
            ron: 1.0 / (p.gate.kp * (p.vp - p.gate.vto)),
            center: p.vp,
            slope: 0.0,
        });
        let ic = p.vp * 0.5 / p.v("R184");
        let be = root(
            &mut count,
            0.0,
            0.9,
            |be| {
                let mut o = [0.0; 4];
                let mut j = [0.0; 8];
                p.bjt.eval(&[be, be - p.vp * 0.5], &mut o, &mut j);
                o[0] - ic
            },
            1e-12,
        )?;
        let mut o = [0.0; 4];
        let mut j = [0.0; 8];
        p.bjt.eval(&[be, be - p.vp * 0.5], &mut o, &mut j);
        let base = be + p.bjt_card.re * (o[0] + o[1]) + p.bjt_card.rb * o[1];
        let switch_pin = root(
            &mut count,
            0.0,
            p.vp,
            |input| {
                let (n, _, _) = Parts::channel(&p.n, 1.0, p.vp * 0.5, 0.0, input, 0.0);
                let (pm, _, _) = Parts::channel(&p.p, -1.0, p.vp * 0.5, p.vp, input, p.vp);
                n + pm + (p.vp * 0.5 - base) / p.v("R182")
            },
            1e-12,
        )?;
        Ok(Self {
            p,
            es,
            xs,
            points,
            cap,
            tau,
            drives,
            switch_pin,
            prep: count,
        })
    }
    fn shared(p: &Parts) -> Result<Arc<Self>, String> {
        static TABLE: std::sync::OnceLock<Arc<CompData>> = std::sync::OnceLock::new();
        if let Some(t) = TABLE.get() {
            let same = ["R181", "R176", "R182", "R184", "R200", "R183", "C41"]
                .iter()
                .all(|n| p.v(n) == t.p.v(n))
                && p.gate == t.p.gate
                && p.bjt_card == t.p.bjt_card
                && p.vp == t.p.vp
                && p.vn == t.p.vn;
            if same {
                return Ok(t.clone());
            }
        }
        let t = Arc::new(Self::prepare(p.clone())?);
        let _ = TABLE.set(t.clone());
        Ok(t)
    }
    fn cell(&self, e: f64, x: f64, state: bool) -> (Plane, f64, usize, usize) {
        let ie = self
            .es
            .partition_point(|v| *v < e)
            .clamp(1, self.es.len() - 1)
            - 1;
        let ix = self
            .xs
            .partition_point(|v| *v < x)
            .clamp(1, self.xs.len() - 1)
            - 1;
        let n = self.xs.len();
        let tab = &self.points[usize::from(state)];
        let (a, b, c, d) = (
            tab[ie * n + ix],
            tab[(ie + 1) * n + ix],
            tab[ie * n + ix + 1],
            tab[(ie + 1) * n + ix + 1],
        );
        let de = self.es[ie + 1] - self.es[ie];
        let dx = self.xs[ix + 1] - self.xs[ix];
        let ax = (c.f + d.f - a.f - b.f) / (2.0 * dx);
        let ae = (b.f + d.f - a.f - c.f) / (2.0 * de);
        let constant = 0.25 * (a.f + b.f + c.f + d.f)
            - ax * 0.5 * (self.xs[ix] + self.xs[ix + 1])
            - ae * 0.5 * (self.es[ie] + self.es[ie + 1]);
        let u = (e - self.es[ie]) / de;
        let v = (x - self.xs[ix]) / dx;
        let gate =
            (1.0 - u) * ((1.0 - v) * a.gate + v * c.gate) + u * ((1.0 - v) * b.gate + v * d.gate);
        (
            Plane {
                a: ax,
                b: constant,
                c: ae,
            },
            gate,
            ie,
            ix,
        )
    }
    fn drive(&self, pin: f64) -> Drive {
        let k = self
            .drives
            .partition_point(|d| d.upper < pin)
            .min(self.drives.len() - 1);
        self.drives[k]
    }
    fn driven(&self, e: f64, x: f64, pin: f64, drive: Drive) -> ControlCell {
        let rbase = self.p.v("R182");
        let ron0 = 1.0 / (self.p.gate.kp * (self.p.vp - self.p.gate.vto));
        let rf0 = rbase + ron0;
        let rf = rbase + drive.ron;
        let scale = 1.0 + rbase / ron0;
        let source = drive.source + drive.slope * (pin - drive.center);
        let gain = self.p.v("R181") * (1.0 / rf0 - 1.0 / rf);
        let fixed = e + self.p.v("R181") * source / rf;
        // The base interpolation is affine in equivalent E in a cell, so the
        // finite inverter output resistance is eliminated analytically.
        let n = self.xs.len();
        let tab = &self.points[0];
        let ix = self
            .xs
            .partition_point(|v| *v < x)
            .clamp(1, self.xs.len() - 1)
            - 1;
        let dx = self.xs[ix + 1] - self.xs[ix];
        let v = (x - self.xs[ix]) / dx;
        let base_at =
            |k: usize| scale * ((1.0 - v) * tab[k * n + ix].gate + v * tab[k * n + ix + 1].gate);
        // Binary lookup on a monotone, piecewise-affine coordinate transform.
        // This is not an iterative device solve and has no convergence stop.
        let (mut lo, mut hi) = (0, self.es.len() - 1);
        while hi - lo > 1 {
            let mid = (lo + hi) / 2;
            if self.es[mid] - self.p.v("R181") * source / rf - gain * base_at(mid) < e {
                lo = mid
            } else {
                hi = mid
            }
        }
        let ie = lo;
        let de = self.es[ie + 1] - self.es[ie];
        let be = (base_at(ie + 1) - base_at(ie)) / de;
        let b0 = base_at(ie) - be * self.es[ie];
        let eq = (fixed + gain * b0) / (1.0 - gain * be);
        let (a, b, c, d) = (
            tab[ie * n + ix],
            tab[(ie + 1) * n + ix],
            tab[ie * n + ix + 1],
            tab[(ie + 1) * n + ix + 1],
        );
        let bx = scale
            * (c.gate - a.gate + (d.gate - b.gate - c.gate + a.gate) * (eq - self.es[ie]) / de)
            / dx;
        let (f, g, _, _) = self.cell(eq, x, false);
        let base = g * scale;
        let ae = 1.0 / (1.0 - gain * be);
        let ax = gain * bx * ae;
        let ap = self.p.v("R181") * drive.slope / rf * ae;
        let current = f.a * x + f.b + f.c * eq;
        let u = (eq - self.es[ie]) / (self.es[ie + 1] - self.es[ie]);
        let lerp = |a: f64, b: f64, c: f64, d: f64| {
            (1.0 - u) * ((1.0 - v) * a + v * c) + u * ((1.0 - v) * b + v * d)
        };
        let le = lerp(a.lag_e, b.lag_e, c.lag_e, d.lag_e);
        let lx = lerp(a.lag_x, b.lag_x, c.lag_x, d.lag_x);
        let rc = self.p.v("R200") * self.cap;
        let pp = f.c * ap;
        let aa = f.a + f.c * ax;
        let cc = f.c * ae;
        let plane = Plane {
            a: aa,
            c: cc,
            b: current - aa * x - cc * e - pp * pin,
        };
        let output = (source * rbase + base * drive.ron) / (rbase + drive.ron);
        let lo = self.es[ie];
        let hi = self.es[ie + 1];
        let _ = ix;
        let tau = lerp(a.tau, b.tau, c.tau, d.tau);
        ControlCell {
            flow: plane,
            gate: output,
            lo,
            hi,
            eq,
            de: ae,
            dx: ax,
            dp: ap,
            pin: pp,
            le: le * ae / rc,
            lx: (lx + le * ax) / rc,
            lp: le * ap / rc,
            tau,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct CompCurve {
    lambda: [plugin_kit_circuit::la::C64; 3],
    initial: [[plugin_kit_circuit::la::C64; 3]; 3],
    force: [[plugin_kit_circuit::la::C64; 3]; 3],
    derivative: [[plugin_kit_circuit::la::C64; 3]; 3],
    g: [f64; 4],
    d: [f64; 4],
    tau: f64,
    charge_tau: f64,
    start: [f64; 3],
}
impl CompCurve {
    fn new(
        x: f64,
        pin: f64,
        lag: f64,
        e: [f64; 4],
        cell: ControlCell,
        tau: f64,
    ) -> Result<Self, String> {
        use plugin_kit_circuit::la::C64 as C;
        let p = cell.flow;
        let tq = cell.tau;
        let m = [
            [p.a, cell.pin, 1.0 / tq],
            [1.0 / tau, -1.0 / tau, 0.0],
            [
                cell.lx * p.a + cell.lp / tau,
                cell.lx * cell.pin - cell.lp / tau,
                (cell.lx - 1.0) / tq,
            ],
        ];
        let scale = m.iter().flatten().fold(1.0f64, |a, b| a.max(b.abs()));
        let n = m.map(|r| r.map(|v| v / scale));
        let tr = n[0][0] + n[1][1] + n[2][2];
        let c2 = n[0][0] * n[1][1] + n[0][0] * n[2][2] + n[1][1] * n[2][2]
            - n[0][1] * n[1][0]
            - n[0][2] * n[2][0]
            - n[1][2] * n[2][1];
        let det = n[0][0] * (n[1][1] * n[2][2] - n[1][2] * n[2][1])
            - n[0][1] * (n[1][0] * n[2][2] - n[1][2] * n[2][0])
            + n[0][2] * (n[1][0] * n[2][1] - n[1][1] * n[2][0]);
        let pp = c2 - tr * tr / 3.0;
        let qq = -2.0 * tr * tr * tr / 27.0 + tr * c2 / 3.0 - det;
        let disc = qq * qq / 4.0 + pp * pp * pp / 27.0;
        let lambda = if disc <= 0.0 {
            let r = 2.0 * libm::sqrt(-pp / 3.0);
            let theta = libm::acos((3.0 * qq / pp / r).clamp(-1.0, 1.0)) / 3.0;
            std::array::from_fn(|k| {
                C::new(
                    tr / 3.0 + r * libm::cos(theta - k as f64 * 2.0 * std::f64::consts::PI / 3.0),
                    0.0,
                )
            })
        } else {
            let u = libm::cbrt(-qq / 2.0 + disc.sqrt());
            let v = libm::cbrt(-qq / 2.0 - disc.sqrt());
            [
                C::new(tr / 3.0 + u + v, 0.0),
                C::new(tr / 3.0 - (u + v) / 2.0, 3.0f64.sqrt() * (u - v) / 2.0),
                C::new(tr / 3.0 - (u + v) / 2.0, -3.0f64.sqrt() * (u - v) / 2.0),
            ]
        };
        let mut initial = [[C::ZERO; 3]; 3];
        let mut force = initial;
        let mut derivative = initial;
        let start = [x, pin, lag * tq];
        let f = [1.0, 0.0, cell.lx];
        let d = [0.0, 0.0, cell.le];
        for i in 0..3 {
            let j = (i + 1) % 3;
            let k = (i + 2) % 3;
            let denominator = (lambda[i] - lambda[j]) * (lambda[i] - lambda[k]);
            if denominator.abs() < 1e-16 {
                return Err("degenerate comparator charge modes".into());
            }
            for row in 0..3 {
                for col in 0..3 {
                    let n2 = (0..3).map(|z| n[row][z] * n[z][col]).sum::<f64>();
                    let proj = (C::new(n2, 0.0) - (lambda[j] + lambda[k]).scale(n[row][col])
                        + if row == col {
                            lambda[j] * lambda[k]
                        } else {
                            C::ZERO
                        })
                        / denominator;
                    initial[i][row] = initial[i][row] + proj.scale(start[col]);
                    force[i][row] = force[i][row] + proj.scale(f[col]);
                    derivative[i][row] = derivative[i][row] + proj.scale(d[col]);
                }
            }
        }
        Ok(Self {
            lambda: lambda.map(|v| v.scale(scale)),
            initial,
            force,
            derivative,
            g: [p.b + p.c * e[0], p.c * e[1], p.c * e[2], p.c * e[3]],
            d: [e[1], 2.0 * e[2], 3.0 * e[3], 0.0],
            tau,
            charge_tau: tq,
            start,
        })
    }
    fn poly(c: [f64; 4], t: f64) -> f64 {
        c[0] + t * (c[1] + t * (c[2] + t * c[3]))
    }
    fn at(&self, t: f64) -> (f64, f64, f64) {
        use plugin_kit_circuit::la::C64 as C;
        if t == 0.0 {
            return (
                self.start[0],
                self.start[1],
                self.start[2] / self.charge_tau,
            );
        }
        let mut out = [0.0; 3];
        for mode in 0..3 {
            let z = self.lambda[mode].scale(t);
            let exp = if z.im == 0.0 {
                C::new(libm::exp(z.re), 0.0)
            } else {
                z.exp()
            };
            let mut phi = [C::ZERO; 4];
            if z.abs() < 0.5 {
                for (k, p) in phi.iter_mut().enumerate() {
                    let mut factorial = 1.0;
                    for j in 1..=k + 1 {
                        factorial *= j as f64;
                    }
                    let mut term = C::new(1.0 / factorial, 0.0);
                    *p = term;
                    for n in 1..=12 {
                        term = (term * z).scale(1.0 / (n + k + 1) as f64);
                        *p = *p + term;
                    }
                }
            } else {
                phi[0] = (exp - C::ONE) / z;
                phi[1] = (phi[0] - C::ONE) / z;
                phi[2] = (phi[1] - C::new(0.5, 0.0)) / z;
                phi[3] = (phi[2] - C::new(1.0 / 6.0, 0.0)) / z;
            }
            let conv = |g: [f64; 4]| {
                (phi[0].scale(g[0])
                    + (phi[1].scale(g[1])
                        + (phi[2].scale(2.0 * g[2]) + phi[3].scale(t * 6.0 * g[3])).scale(t))
                    .scale(t))
                .scale(t)
            };
            let g = conv(self.g);
            let d = conv(self.d);
            for (i, v) in out.iter_mut().enumerate() {
                *v += (self.initial[mode][i] * exp
                    + self.force[mode][i] * g
                    + self.derivative[mode][i] * d)
                    .re;
            }
        }
        (out[0], out[1], out[2] / self.charge_tau)
    }
    fn pin_d(&self, t: f64) -> f64 {
        let (x, p, _) = self.at(t);
        (x - p) / self.tau
    }
    fn safe_horizon(&self, h: f64) -> f64 {
        let l = self.lambda.iter().map(|v| v.re).fold(0.0f64, f64::max);
        if l > 0.0 { h.min(40.0 / l) } else { h }
    }
}

#[derive(Debug)]
struct Comparator {
    data: Arc<CompData>,
    x: f64,
    pin: f64,
    lag: f64,
    direction: f64,
    high: bool,
    anchor: f64,
    curve: CompCurve,
    next: f64,
    kind: u8,
    target: f64,
    dirty: bool,
    events: EventCounters,
}
impl Comparator {
    fn new(p: &Parts) -> Result<Self, String> {
        let data = CompData::shared(p)?;
        let mut c = EventCounters::default();
        let x = root(
            &mut c,
            -0.5,
            1.0,
            |x| data.cell(0.0, x, true).0.a * x + data.cell(0.0, x, true).0.b,
            1e-12,
        )?;
        let init = data.driven(0.0, x, x, data.drive(x));
        let curve = CompCurve::new(x, x, 0.0, [0.0; 4], init, data.tau)?;
        Ok(Self {
            data,
            x,
            pin: x,
            lag: 0.0,
            direction: 0.0,
            high: true,
            anchor: 0.0,
            curve,
            next: f64::INFINITY,
            kind: 0,
            target: 0.0,
            dirty: false,
            events: EventCounters::default(),
        })
    }
    fn materialize(&mut self, time: f64) {
        if !self.dirty {
            let t = time - self.anchor;
            (self.x, self.pin, self.lag) = self.curve.at(t);
            self.direction = self.curve.pin_d(t);
        }
    }
    fn kick(&mut self, time: f64, dg: f64) {
        self.materialize(time);
        self.x += dg * self.data.p.v("C41") / self.data.cap;
        self.dirty = true;
    }
    fn gate(&self, e: f64) -> f64 {
        {
            let drive = self.data.drive(self.pin + self.direction.signum() * 1e-8);
            self.data.driven(e, self.x, drive.center, drive).gate
        }
    }
    fn plan(&mut self, time: f64, e: [f64; 4], horizon: f64) -> Result<(), String> {
        self.materialize(time);
        let drive = self.data.drive(self.pin + self.direction.signum() * 1e-8);
        let first = self.data.driven(e[0], self.x, self.pin, drive);
        let dp = (self.x - self.pin) / self.data.tau;
        let dx = first.flow.a * self.x
            + first.flow.b
            + first.flow.c * e[0]
            + first.pin * self.pin
            + self.lag;
        let eqdot = first.de * e[1] + first.dx * dx + first.dp * dp;
        // Classify a boundary using the voltage uncertainty of its time root.
        // Fast regenerative slopes can turn 10 fs into more than 10 nV.
        let time_guard = 2e-14 + f64::EPSILON * (time.abs() + 1.0) * 8.0;
        let ebias = eqdot.signum() * (1e-8 + eqdot.abs() * time_guard) / first.de;
        let xbias = dx.signum() * (1e-8 + dx.abs() * time_guard);
        let cell = self
            .data
            .driven(e[0] + ebias, self.x + xbias, self.pin, drive);
        let eq0 = cell.eq - cell.de * ebias - cell.dx * xbias;
        let ix = self
            .data
            .xs
            .partition_point(|v| *v < self.x + dx.signum() * 1e-8)
            .clamp(1, self.data.xs.len() - 1)
            - 1;
        self.curve = CompCurve::new(self.x, self.pin, self.lag, e, cell, self.data.tau)?;
        let horizon = self.curve.safe_horizon(horizon);
        self.anchor = time;
        self.dirty = false;
        let mut next = horizon;
        let mut kind = 0;
        let mut target = 0.0;
        // E is monotone inside a contour interval; stop at its table boundary.
        let equivalent = |t: f64| {
            eq0 + cell.de * (CompCurve::poly(e, t) - e[0])
                + cell.dx * (self.curve.at(t).0 - self.x)
                + cell.dp * (self.curve.at(t).1 - self.pin)
        };
        let eend = equivalent(horizon);
        let et = if eend > eq0 { cell.hi } else { cell.lo };
        if (eq0 - et) * (eend - et) < 0.0 {
            next = root(
                &mut self.events,
                0.0,
                horizon,
                |t| equivalent(t) - et,
                1e-14,
            )?;
            kind = 1;
            target = et;
        }
        let xend = self.curve.at(next).0;
        let xt = if xend > self.x {
            self.data.xs[ix + 1]
        } else {
            self.data.xs[ix]
        };
        if (self.x - xt) * (xend - xt) < 0.0 {
            let t = root(
                &mut self.events,
                0.0,
                next,
                |t| self.curve.at(t).0 - xt,
                1e-14,
            )?;
            if t < next {
                next = t;
                kind = 2;
                target = xt;
            }
        }
        // A fast input transient can rise and fall inside one contour interval.
        // Locate its extremum on the closed form before bracketing the first crossing.
        let end = next;
        let mut split = end;
        if self.curve.pin_d(0.0) * self.curve.pin_d(end) < 0.0 {
            split = root(&mut self.events, 0.0, end, |t| self.curve.pin_d(t), 1e-12)?;
        }
        let threshold = self.data.switch_pin;
        let crossing = |from: f64, to: f64| {
            let a = self.curve.at(from).1 - threshold;
            let b = self.curve.at(to).1 - threshold;
            if self.high {
                a < 0.0 && b >= 0.0
            } else {
                a > 0.0 && b <= 0.0
            }
        };
        let bracket = if crossing(0.0, split) {
            Some((0.0, split))
        } else if split < end && crossing(split, end) {
            Some((split, end))
        } else {
            None
        };
        if let Some((lo, hi)) = bracket {
            let t = root(
                &mut self.events,
                lo,
                hi,
                |t| self.curve.at(t).1 - threshold,
                1e-12,
            )?;
            if t < next {
                next = t;
                kind = 3;
                target = threshold;
            }
        }
        let pb = [drive.lower, drive.upper];
        for boundary in pb {
            let cross = |a: f64, b: f64| {
                let va = self.curve.at(a).1 - boundary;
                let vb = self.curve.at(b).1 - boundary;
                va * vb < 0.0
            };
            let bracket = if cross(0.0, split) {
                Some((0.0, split))
            } else if split < end && cross(split, end) {
                Some((split, end))
            } else {
                None
            };
            if let Some((lo, hi)) = bracket {
                let t = root(
                    &mut self.events,
                    lo,
                    hi,
                    |t| self.curve.at(t).1 - boundary,
                    1e-14,
                )?;
                if t < next {
                    next = t;
                    kind = 4;
                    target = boundary;
                }
            }
        }
        if next <= 0.0 || time + next <= time {
            return Err(format!(
                "zero-time comparator event {kind}, E {}, X {}, pin {}",
                e[0], self.x, self.pin
            ));
        }
        self.next = time + next;
        self.kind = kind;
        self.target = target;
        Ok(())
    }
}

/// Rejected circuit-derived hybrid candidate; neither fidelity nor cost is accepted. Pulse/hold memory and comparator
/// propagate only at closed-form events; the accepted contour runs at its own rate.
#[derive(Debug)]
pub struct Envelope {
    pub memory: Memory,
    comp: Comparator,
    core: super::eg2::RateTiming,
    gates: super::eg2::Gates,
    pub time: f64,
    core_end: f64,
    pub gate_events: Option<Vec<(f64, Event)>>,
    trims: Trims,
    build: Build,
    last_hold: f64,
}
impl Envelope {
    pub fn new(panel: &Panel, trims: &Trims, build: Build, rate: f64) -> Result<Self, String> {
        let memory = Memory::new(panel, trims, build)?;
        let comp = Comparator::new(&memory.data.p)?;
        let mut core = super::eg2::RateTiming::new(panel, trims, build, rate, 8)?;
        let gates = super::eg2::Gates {
            attack: comp.gate(0.0),
            decay: 0.0,
            hold: memory.data.p.vp,
        };
        let (_, h) = core.polynomial(gates)?;
        let mut m = Self {
            memory,
            comp,
            core,
            gates,
            time: 0.0,
            core_end: h,
            gate_events: None,
            trims: *trims,
            build,
            last_hold: panel.eg2.hold,
        };
        m.plan_comp()?;
        Ok(m)
    }

    /// Applies EG2 controls: ADSR updates allocate nothing; HOLD changes rebuild only `MemoryData`.
    pub fn set_panel(&mut self, panel: &Panel) -> Result<(), String> {
        if !panel.eg2.hold.is_finite() || !(0.0..=1.0).contains(&panel.eg2.hold) {
            return Err("invalid EG2 hold control".into());
        }
        self.core.set_panel(panel, self.gates)?;
        if (panel.eg2.hold - self.last_hold).abs() > 1e-12 {
            let data = Arc::new(MemoryData::prepare(Parts::new(
                panel,
                &self.trims,
                self.build,
            )?)?);
            self.memory.materialize();
            self.memory.data = data;
            self.memory.plan()?;
            self.last_hold = panel.eg2.hold;
        }
        self.plan_comp()
    }
    pub fn record_events(&mut self) {
        self.gate_events = Some(Vec::new());
    }
    fn record(&mut self, event: Event) {
        if let Some(log) = &mut self.gate_events {
            log.push((self.time, event));
        }
    }
    fn plan_comp(&mut self) -> Result<(), String> {
        let (e, h) = self.core.polynomial(self.gates)?;
        self.core_end = self.time + h;
        self.comp.plan(self.time, e, h)
    }
    fn change_hold(&mut self, old: bool) -> Result<(), String> {
        if old == self.memory.hold {
            return Ok(());
        }
        let dg = if self.memory.hold {
            -self.memory.data.p.vp
        } else {
            self.memory.data.p.vp
        };
        self.gates.hold = if self.memory.hold {
            self.memory.data.p.vp
        } else {
            0.0
        };
        self.gates.decay = if self.memory.hold {
            0.0
        } else {
            self.memory.data.p.vp
        };
        self.comp.kick(self.time, dg);
        self.record(if self.memory.hold {
            Event::HoldOn
        } else {
            Event::HoldOff
        });
        self.core.restart(self.gates)?;
        self.plan_comp()
    }
    fn advance_constant(&mut self, end: f64) -> Result<(), String> {
        while self.time < end {
            let to = end
                .min(self.core_end)
                .min(self.comp.next)
                .min(self.memory.next);
            if to <= self.time {
                return Err(format!("stalled hybrid time {} -> {to}", self.time));
            }
            self.core.step(self.gates, to - self.time, false)?;
            self.time = to;
            self.memory.time = to;
            let mem_due = to >= self.memory.next;
            if mem_due {
                self.memory.materialize();
                self.memory.counters.events += 1;
                if self.memory.kind == 1 {
                    self.memory.q = self.memory.target;
                } else if self.memory.kind == 2 {
                    self.memory.h = self.memory.target;
                }
                let old = self.memory.hold;
                if self.memory.kind == 3 {
                    self.memory.forced = false;
                    if self.memory.hold
                        && self.memory.h
                            < self
                                .memory
                                .data
                                .critical(self.memory.curve.hd(0.0).abs(), false)
                    {
                        self.memory.hold = false;
                    }
                } else if self.memory.kind == 4 {
                    self.memory.hold = !self.memory.hold;
                }
                self.memory.plan()?;
                self.change_hold(old)?;
            }
            let comp_due = to >= self.comp.next;
            let core_due = to >= self.core_end;
            if comp_due {
                self.comp.materialize(self.time);
                self.comp.events.events += 1;
                if self.comp.kind == 2 {
                    self.comp.x = self.comp.target;
                    self.comp.dirty = true;
                }
                if self.comp.kind == 3 || self.comp.kind == 4 {
                    self.comp.pin = self.comp.target;
                    self.comp.dirty = true;
                }
                if self.comp.kind == 3 {
                    self.comp.high = !self.comp.high;
                    self.comp.pin = self.comp.data.switch_pin;
                    self.comp.dirty = true;
                    self.record(if self.comp.high {
                        Event::AttackOff
                    } else {
                        Event::AttackOn
                    });
                    self.gates.attack = self.comp.gate(self.core.present().vca);
                    self.core.restart(self.gates)?;
                }
                if self.comp.kind == 4 {
                    self.gates.attack = self.comp.gate(self.core.present().vca);
                    self.core.restart(self.gates)?;
                }
            }
            if core_due {
                self.gates.attack = self.comp.gate(self.core.present().vca);
                self.core.restart(self.gates)?;
            }
            if comp_due || core_due {
                self.plan_comp()?;
            }
        }
        Ok(())
    }
    /// Linear S-trigger boundary over one host interval. All internal event times
    /// remain fractional; this call does not quantise source or latch edges.
    pub fn advance(
        &mut self,
        from: f64,
        to: f64,
        seconds: f64,
    ) -> Result<super::eg2::Output, String> {
        if !from.is_finite()
            || !to.is_finite()
            || !(-1.0..=15.0).contains(&from)
            || !(-1.0..=15.0).contains(&to)
            || !seconds.is_finite()
            || seconds <= 0.0
            || seconds > 1e-3
        {
            return Err("invalid hybrid trigger/time".into());
        }
        let end = self.time + seconds;
        let th = self.memory.trigger_threshold();
        let edge = if from >= th && to < th {
            Some(((th - from) / (to - from), true))
        } else if from < th && to >= th {
            Some(((th - from) / (to - from), false))
        } else {
            None
        };
        if let Some((fraction, off)) = edge {
            let at = self.time + fraction * seconds;
            if at > self.time {
                self.advance_constant(at)?;
            }
            self.record(if off {
                Event::TriggerOn
            } else {
                Event::TriggerOff
            });
            let old = self.memory.hold;
            self.memory.set_trigger(off)?;
            self.change_hold(old)?;
        }
        self.advance_constant(end)?;
        Ok(self.core.present())
    }
    pub fn preparation_counters(&self) -> (EventCounters, EventCounters) {
        (self.memory.data.prep, self.comp.data.prep)
    }
    pub fn present(&self) -> super::eg2::Output {
        self.core.present()
    }
    pub fn counters(&self) -> (EventCounters, EventCounters, super::eg2::Counters) {
        (self.memory.counters, self.comp.events, self.core.counters())
    }
}

/// Gate-memory candidate. The public complete envelope is added after its edge check.
#[derive(Debug)]
pub struct Memory {
    data: Arc<MemoryData>,
    pub counters: EventCounters,
    pub time: f64,
    anchor: f64,
    q: f64,
    h: f64,
    off: bool,
    pub hold: bool,
    forced: bool,
    curve: MemoryCurve,
    next: f64,
    kind: u8,
    target: f64,
}
impl Memory {
    pub fn new(panel: &Panel, trims: &Trims, build: Build) -> Result<Self, String> {
        let data = Arc::new(MemoryData::prepare(Parts::new(panel, trims, build)?)?);
        let q = -data.col_on;
        let h = data.p.vp;
        let mut m = Self {
            data,
            counters: EventCounters::default(),
            time: 0.0,
            anchor: 0.0,
            q,
            h,
            off: false,
            hold: true,
            forced: false,
            curve: MemoryCurve {
                q,
                h,
                qa: -1.0,
                qb: 0.0,
                p: Plane {
                    a: -1.0,
                    b: 0.0,
                    c: 0.0,
                },
            },
            next: f64::INFINITY,
            kind: 0,
            target: 0.0,
        };
        m.plan()?;
        Ok(m)
    }
    pub fn trigger_threshold(&self) -> f64 {
        self.data.trigger
    }
    pub fn description(&self) -> String {
        format!(
            "trigger {:.9} V, pulse {:.9} V, latch fold {:.9} V, dynamic {:.9}..{:.9} V, prepare {:?}",
            self.data.trigger,
            self.data.trip,
            self.data.fold,
            self.data.delay[0].1,
            self.data.delay[63].1,
            self.data.prep
        )
    }
    pub fn state(&self) -> (f64, f64) {
        self.curve.at(self.time - self.anchor)
    }
    fn materialize(&mut self) {
        (self.q, self.h) = self.state();
        self.anchor = self.time;
    }
    fn plan(&mut self) -> Result<(), String> {
        self.anchor = self.time;
        let mode = usize::from(self.off);
        let hm = 2 * mode + usize::from(self.hold);
        let dq = (QMAX - QMIN) / NQ as f64;
        let dh = HMAX / NH as f64;
        let points = &self.data.q_on[mode];
        let mut iq = ((self.q - QMIN) / dq).floor().max(0.0) as usize;
        iq = iq.min(NQ - 1);
        let pf = points[iq].f
            + (points[iq + 1].f - points[iq].f) * (self.q - (QMIN + iq as f64 * dq)) / dq;
        iq = (((self.q + pf.signum() * 1e-10 - QMIN) / dq)
            .floor()
            .max(0.0) as usize)
            .min(NQ - 1);
        let qa = (points[iq + 1].f - points[iq].f) / dq;
        let qb = points[iq].f - qa * (QMIN + iq as f64 * dq);
        let mut ih = ((self.h / dh).floor().max(0.0) as usize).min(NH - 1);
        let pp = self.data.h[hm][ih * NQ + iq];
        let hd = pp.a * self.h + pp.b + pp.c * self.q;
        ih = (((self.h + hd.signum() * 1e-10) / dh).floor().max(0.0) as usize).min(NH - 1);
        self.curve = MemoryCurve {
            q: self.q,
            h: self.h,
            qa,
            qb,
            p: self.data.h[hm][ih * NQ + iq],
        };
        let qinf = -qb / qa;
        let qtarget = if pf > 0.0 {
            QMIN + (iq + 1) as f64 * dq
        } else {
            QMIN + iq as f64 * dq
        };
        let ratio = (qtarget - qinf) / (self.q - qinf);
        let mut dt = if ratio > 0.0 && ratio < 1.0 {
            -libm::log(ratio) / (-qa)
        } else {
            f64::INFINITY
        };
        let mut kind = 1;
        let mut target = qtarget;
        let lim = dt.min(1000.0);
        let hend = self.curve.at(lim).1;
        let htarget = if hend > self.h {
            (ih + 1) as f64 * dh
        } else {
            ih as f64 * dh
        };
        if (self.h - htarget) * (hend - htarget) < 0.0 {
            let t = root(
                &mut self.counters,
                0.0,
                lim,
                |t| self.curve.at(t).1 - htarget,
                1e-12,
            )?;
            if t < dt {
                dt = t;
                kind = 2;
                target = htarget;
            }
        }
        // Pulse forcing is monotone within a q cell.
        let pulse0 = points[iq].pulse;
        let pulse1 = points[iq + 1].pulse;
        let qp = QMIN + iq as f64 * dq + (self.data.trip - pulse0) / (pulse1 - pulse0) * dq;
        if self.forced && qp >= QMIN + iq as f64 * dq && qp <= QMIN + (iq + 1) as f64 * dq {
            let rp = (qp - qinf) / (self.q - qinf);
            if rp > 0.0 && rp < 1.0 {
                let tp = libm::log(rp) / qa;
                if tp < dt {
                    dt = tp;
                    kind = 3;
                }
            }
        }
        if !self.forced {
            let rising = !self.hold;
            let fun = |t: f64| {
                let (_, h) = self.curve.at(t);
                h - self.data.critical(self.curve.hd(t).abs(), rising)
            };
            let a = fun(0.0);
            let b = fun(dt.min(1000.0));
            if (rising && a < 0.0 && b >= 0.0) || (!rising && a > 0.0 && b <= 0.0) {
                let t = root(&mut self.counters, 0.0, dt.min(1000.0), fun, 1e-12)?;
                if t <= dt {
                    dt = t;
                    kind = 4;
                }
            }
        }
        if dt <= 1e-12 {
            return Err(format!(
                "zero-time EG2 memory event kind {kind}: q {}, h {} at {}",
                self.q, self.h, self.time
            ));
        }
        self.next = self.time + dt;
        self.kind = kind;
        self.target = target;
        Ok(())
    }
    /// Advance memory, reporting every gate event at its fractional time. Flow-cell
    /// transitions are not gate events and do not restart C40.
    pub fn advance(&mut self, seconds: f64) -> Result<Vec<(f64, Event)>, String> {
        if !seconds.is_finite() || seconds <= 0.0 {
            return Err("invalid EG2 memory time".into());
        }
        let end = self.time + seconds;
        let mut events = Vec::new();
        while self.next <= end {
            self.time = self.next;
            self.materialize();
            self.counters.events += 1;
            if self.kind == 1 {
                self.q = self.target;
            } else if self.kind == 2 {
                self.h = self.target;
            }
            if self.kind == 3 {
                self.forced = false;
                if self.hold && self.h < self.data.critical(self.curve.hd(0.0).abs(), false) {
                    self.hold = false;
                    events.push((self.time, Event::HoldOff));
                }
            } else if self.kind == 4 {
                self.hold = !self.hold;
                events.push((
                    self.time,
                    if self.hold {
                        Event::HoldOn
                    } else {
                        Event::HoldOff
                    },
                ));
            }
            self.plan()?;
        }
        self.time = end;
        Ok(events)
    }
    pub fn set_trigger(&mut self, off: bool) -> Result<Option<Event>, String> {
        if self.off == off {
            return Ok(None);
        }
        self.materialize();
        self.off = off;
        let dq = (QMAX - QMIN) / NQ as f64;
        let k = (((self.q - QMIN) / dq).floor().max(0.0) as usize).min(NQ - 1);
        let v = &self.data.q_on[usize::from(off)];
        let pulse =
            v[k].pulse + (v[k + 1].pulse - v[k].pulse) * (self.q - (QMIN + k as f64 * dq)) / dq;
        self.forced = pulse > self.data.trip;
        let event = if self.forced && !self.hold {
            self.hold = true;
            Some(Event::HoldOn)
        } else {
            None
        };
        self.plan()?;
        Ok(event)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bracket_and_prepare_caps_are_counted_and_fatal() {
        let mut c = EventCounters::default();
        assert!(root_with_cap(&mut c, 0.0, 2.0, |x| x * x - 2.0, 1e-12, 0).is_err());
        assert_eq!(c.capped, 1);
        assert!(root(&mut c, 0.0, 1.0, |_| f64::NAN, 1e-12).is_err());
        assert!(root(&mut c, 0.0, 1.0, |x| x + 1.0, 1e-12).is_err());
        let p = Parts::new(&Panel::default(), &Trims::FACTORY, Build::DRAWING).expect("parts");
        assert!(
            p.npn_with_cap(0.7, 1000.0, 15.0, 100000.0, &mut c, 0)
                .is_err()
        );
        assert_eq!(c.capped, 2);
    }
    #[test]
    fn bracketed_roots_and_charge_curve_match_their_equations() {
        let mut c = EventCounters::default();
        let x = root(&mut c, 0.0, 2.0, |x| x * x - 2.0, 1e-12).expect("root");
        assert!((x - 2.0f64.sqrt()).abs() < 1e-12);
        assert_eq!(c.capped, 0);
        let cell = ControlCell {
            flow: Plane {
                a: -100.0,
                b: 30.0,
                c: 2.0,
            },
            gate: 0.0,
            lo: 0.0,
            hi: 1.0,
            eq: 0.0,
            de: 1.0,
            dx: 0.0,
            dp: 0.0,
            pin: -20.0,
            le: 0.01,
            lx: -0.02,
            lp: 0.001,
            tau: 1e-4,
        };
        let e = [0.2, 0.3, 0.4, 0.5];
        let (x, pin, lag) = (0.3, 0.2, 2.0);
        let curve = CompCurve::new(x, pin, lag, e, cell, 1e-5).expect("charge modes");
        assert_eq!(curve.at(0.0), (x, pin, lag));
        let h = 1e-10;
        let (a, b, d) = curve.at(h);
        let dx = cell.flow.a * x + cell.flow.b + cell.flow.c * e[0] + cell.pin * pin + lag;
        let dp = (x - pin) / 1e-5;
        let dl = (-lag + cell.le * e[1] + cell.lx * dx + cell.lp * dp) / cell.tau;
        for (actual, expected) in [((a - x) / h, dx), ((b - pin) / h, dp), ((d - lag) / h, dl)] {
            assert!(
                (actual - expected).abs() < 1e-4 * expected.abs().max(1.0),
                "{actual} vs {expected}"
            );
        }
    }

    #[test]
    fn envelope_set_panel_matches_fresh_on_adsr_and_hold() {
        let cal = crate::calibration::Calibration::REFERENCE_2026_11_23;
        let base = Panel::default();
        let mut target = Panel::default();
        target.eg2.hold = 0.25;
        target.eg2.attack = 0.2;
        target.eg2.decay = 0.4;
        target.eg2.sustain = 0.6;
        target.eg2.release = 0.3;
        let rate = 48_000.0;
        let dt = 1.0 / rate;
        let mut updated = Envelope::new(&base, &cal.trims, cal.build, rate).unwrap();
        updated.set_panel(&target).unwrap();
        let mut fresh = Envelope::new(&target, &cal.trims, cal.build, rate).unwrap();
        let mut max_diff = 0.0_f64;
        for n in 0..4800 {
            let (from, to) = if n == 10 {
                (5.0, 0.0)
            } else if n < 10 {
                (5.0, 5.0)
            } else if n == 2400 {
                (0.0, 5.0)
            } else if n < 2400 {
                (0.0, 0.0)
            } else {
                (5.0, 5.0)
            };
            let a = updated.advance(from, to, dt).unwrap();
            let b = fresh.advance(from, to, dt).unwrap();
            max_diff = max_diff
                .max((a.vca - b.vca).abs())
                .max((a.reverse - b.reverse).abs());
        }
        assert!(max_diff < 1e-9, "EG2 set_panel max diff = {max_diff:e}");
    }
}
