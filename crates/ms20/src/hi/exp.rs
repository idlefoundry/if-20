//! A block stepped by the exponential integrator (`docs/realtime/filter-hi.md`, "Twice the
//! rate"): its linear network with each nonlinear device's operating-point conductance (the
//! split's linear part) discretised exactly, `x(t + h) = e^(A h) x(t) + integral of e^(A (h - s))
//! w(s)`, its signal input a cubic through four samples (one sample of look-ahead), the devices'
//! remainder about that linear part (their charges still the trapezoidal rule's companions) a line
//! between the step's ends. The step's end is found by Newton's method on the controls, as the
//! trapezoidal block's.

#![allow(clippy::needless_range_loop)]

use super::expm::phis;
use super::lin::{Continuous, Lin};
use super::rev1::{CAP, Counters, Devices, Linear, Options};
use plugin_kit_circuit::la::{Lu, Mat};

/// A block on the exponential integrator: `M` capacitors, `P` controls, `U` inputs (the
/// constant first; input `SIG` the signal, the rest held over a step), `O` reads.
#[derive(Debug, Clone)]
pub struct ExpBlock<const M: usize, const P: usize, const U: usize, const O: usize> {
    phi: [[f64; M]; M],
    xc: [[f64; U]; M],
    xs: [[f64; M]; 4],
    xy0: [[f64; P]; M],
    xy1: [[f64; P]; M],
    px: [[f64; M]; P],
    pc: [[f64; U]; P],
    ps: [[f64; P]; 4],
    py0: [[f64; P]; P],
    k: [[f64; P]; P],
    co: [[f64; M]; O],
    oc: [[f64; U]; O],
    os: [f64; O],
    fo: [[f64; P]; O],
    /// Each state's capacitor terminals.
    pub states: Vec<(String, String)>,
    /// Every node's voltage, for diagnostics: `Cv x + Dv u + Fv y`.
    cv: Mat,
    dv: Mat,
    fv: Mat,
    /// The devices' linear part (their static conductance at the operating point), the
    /// charges' operating-point capacitances, how their currents enter the outputs, and those
    /// capacitances' own trapezoidal histories (taken back out of the devices' companions).
    g_op: [[f64; P]; P],
    c_op: [f64; P],
    t: [[f64; P]; P],
    hl: [f64; P],
    cq: f64,
    y_op: [f64; P],
    p_op: [f64; P],
    pub x: [f64; M],
    /// The signal at the last three steps, the remainder at the last step.
    s: [f64; 3],
    pub y: [f64; P],
    pub p1: [f64; P],
    p2: [f64; P],
    guess: u8,
    periodic: bool,
    hist: [[f64; P]; 32],
    count: u64,
    mean: f64,
    crossings: [f64; 2],
    limit: f64,
    pub tol: f64,
    /// The last step's inputs, for diagnostics.
    pub u_last: [f64; U],
}

pub const SIG: usize = 1;

fn rows<const R: usize, const C: usize>(m: &Mat) -> [[f64; C]; R] {
    assert_eq!((m.rows, m.cols), (R, C), "block size");
    std::array::from_fn(|i| std::array::from_fn(|j| m[(i, j)]))
}

/// The cubic through samples at -1, 0, 1 and 2 of the step, as powers of the step's fraction.
const CUBIC: [[f64; 4]; 4] = [
    [0.0, -1.0 / 3.0, 0.5, -1.0 / 6.0],
    [1.0, -0.5, -1.0, 0.5],
    [0.0, 1.0, 0.5, -0.5],
    [0.0, -1.0 / 6.0, 0.0, 1.0 / 6.0],
];

impl<const M: usize, const P: usize, const U: usize, const O: usize> ExpBlock<M, P, U, O> {
    /// The block from `lin` (its linear network, devices as ports), the devices' linearisation
    /// at the operating point `p_op` (`lin_op`: their Jacobians and the charges'), their charge
    /// companion factor `c`, the static output `y_op` there, and the step `h`.
    pub fn new(
        lin: &Lin,
        lin_op: &Linear<P>,
        c: f64,
        y_op: [f64; P],
        p_op: [f64; P],
        h: f64,
        o: Options,
    ) -> Result<Self, String> {
        let (f, dq, gh) = lin_op;
        // The static conductance: dy/dp less the charges' companions (y = i + T (c q - hq),
        // T = -gh).
        let g_op: [[f64; P]; P] = std::array::from_fn(|j| {
            std::array::from_fn(|k| {
                let mut v = f[j][k];
                for q in 0..P {
                    v += c * gh[j][q] * dq[q][k];
                }
                v
            })
        });
        // The split's linear part into the network: each output's `G (p - p_op) + y_op`.
        let mut l = lin.clone();
        let outs = l.out_nodes();
        let ports = l.port_nodes.clone();
        // Each charge's own capacitance at the operating point (charge `i` is control `i`'s)
        // as a capacitor across its control, exact with the network.
        let c_op: [f64; P] = std::array::from_fn(|i| dq[i][i]);
        for i in 0..P {
            if c_op[i] > 0.0 {
                l.c(&format!("device {i}"), &ports[i].0, &ports[i].1, c_op[i]);
            }
        }
        // How each charge's current enters the outputs (y = i + T (c q - hq), T = -gh).
        let t: [[f64; P]; P] = std::array::from_fn(|j| std::array::from_fn(|q| -gh[j][q]));
        for (j, o) in outs.iter().enumerate() {
            for (node, coef) in o {
                let mut constant = y_op[j];
                for k in 0..P {
                    constant -= g_op[j][k] * p_op[k];
                    if g_op[j][k] != 0.0 {
                        l.vccs(node, "0", &ports[k].0, &ports[k].1, coef * g_op[j][k]);
                    }
                }
                l.inj(node, 0, coef * constant);
            }
        }
        let cont: Continuous = l.continuous()?;
        let ah = cont.a.scale(h);
        let [e, p1, p2, p3, p4] = phis(&ah);
        let phi_k = [&p1, &p2, &p3, &p4];
        let fact = [1.0, 1.0, 2.0, 6.0];
        // Gamma for a cubic node: h sum_m c_m m! phi_(m + 1).
        let gam = |coef: &[f64; 4]| {
            let mut g = Mat::zeros(M, M);
            for m in 0..4 {
                g = g.add(&phi_k[m].scale(h * coef[m] * fact[m]));
            }
            g
        };
        let gz = p1.scale(h);
        let gf0 = p1.sub(&p2).scale(h);
        let gf1 = p2.scale(h);
        // Inputs: the signal column alone, and the held ones with the signal's column zeroed.
        let mut bc = cont.bu.clone();
        let mut bs = Mat::zeros(M, 1);
        for i in 0..M {
            bs[(i, 0)] = cont.bu[(i, SIG)];
            bc[(i, SIG)] = 0.0;
        }
        let xc = gz.mul(&bc);
        let xs: Vec<Mat> = CUBIC.iter().map(|c| gam(c).mul(&bs)).collect();
        let (xy0, xy1) = (gf0.mul(&cont.e), gf1.mul(&cont.e));
        let px = cont.cp.mul(&e);
        let mut dpc = cont.dp.clone();
        for i in 0..P {
            dpc[(i, SIG)] = 0.0;
        }
        let pc = cont.cp.mul(&xc).add(&dpc);
        let mut ps = [[0.0; P]; 4];
        for (k, xsk) in xs.iter().enumerate() {
            let v = cont.cp.mul(xsk);
            for i in 0..P {
                // The signal's own feedthrough at the step's end (node 1).
                ps[k][i] = v[(i, 0)] + if k == 2 { cont.dp[(i, SIG)] } else { 0.0 };
            }
        }
        let py0 = cont.cp.mul(&xy0);
        let k = cont.cp.mul(&xy1).add(&cont.fp);
        let mut doc = cont.d_o.clone();
        for i in 0..O {
            doc[(i, SIG)] = 0.0;
        }
        let all = [&e, &xc, &xy0, &xy1, &px, &pc, &py0, &k];
        if all.iter().any(|m| m.a.iter().any(|v| !v.is_finite())) {
            return Err("non-finite exponential block".into());
        }
        let col = |m: &Mat| -> [f64; M] { std::array::from_fn(|i| m[(i, 0)]) };
        Ok(ExpBlock {
            phi: rows(&e),
            xc: rows(&xc),
            xs: [col(&xs[0]), col(&xs[1]), col(&xs[2]), col(&xs[3])],
            xy0: rows(&xy0),
            xy1: rows(&xy1),
            px: rows(&px),
            pc: rows(&pc),
            ps,
            py0: rows(&py0),
            k: rows(&k),
            co: rows(&cont.co),
            oc: rows(&doc),
            os: std::array::from_fn(|i| cont.d_o[(i, SIG)]),
            fo: rows(&cont.fo),
            states: cont.states.clone(),
            cv: cont.cv,
            dv: cont.dv,
            fv: cont.fv,
            g_op,
            c_op,
            t,
            hl: std::array::from_fn(|i| c * c_op[i] * p_op[i]),
            cq: c,
            y_op,
            p_op,
            x: [0.0; M],
            s: [0.0; 3],
            y: [0.0; P],
            p1: p_op,
            p2: p_op,
            guess: 1,
            periodic: o.period,
            hist: [p_op; 32],
            count: 0,
            mean: 0.0,
            crossings: [f64::NAN; 2],
            limit: o.limit,
            tol: super::rev1::TOL,
            u_last: [0.0; U],
        })
    }

    /// At rest: the capacitors' voltages `x`, the signal held at `s0`.
    pub fn rest(&mut self, x: [f64; M], s0: f64) {
        self.hl = std::array::from_fn(|i| self.cq * self.c_op[i] * self.p_op[i]);
        self.x = x;
        self.s = [s0; 3];
        self.y = [0.0; P];
    }

    /// The remainder `y(p) - y_op - G (p - p_op) - T (c C p - hl)` and its Jacobian, from the
    /// devices' (whose charge companions carry the whole charge).
    #[inline]
    fn remainder<D: Devices<P>>(
        &self,
        d: &mut D,
        p: &[f64; P],
        y: &mut [f64; P],
        f: &mut [[f64; P]; P],
    ) {
        d.eval(p, y, f);
        let lin: [f64; P] = std::array::from_fn(|q| self.cq * self.c_op[q] * p[q] - self.hl[q]);
        for i in 0..P {
            let mut s = self.y_op[i];
            for &(at, n) in D::BLOCKS {
                if (at..at + n).contains(&i) {
                    for k in at..at + n {
                        s += self.g_op[i][k] * (p[k] - self.p_op[k]);
                        f[i][k] -= self.g_op[i][k] + self.cq * self.t[i][k] * self.c_op[k];
                        s += self.t[i][k] * lin[k];
                    }
                }
            }
            y[i] -= s;
        }
    }

    /// One step: `u` the inputs at the newest sample (its signal the look-ahead); returns the
    /// reads at the step's end, one sample behind `u`.
    #[inline]
    pub fn step<D: Devices<P>>(&mut self, d: &mut D, u: &[f64; U], n: &mut Counters) -> [f64; O] {
        let sv = [self.s[0], self.s[1], self.s[2], u[SIG]];
        let mut p0 = [0.0; P];
        for i in 0..P {
            let mut s = 0.0;
            for j in 0..M {
                s += self.px[i][j] * self.x[j];
            }
            for j in 0..U {
                s += self.pc[i][j] * u[j];
            }
            for k in 0..4 {
                s += self.ps[k][i] * sv[k];
            }
            for j in 0..P {
                s += self.py0[i][j] * self.y[j];
            }
            p0[i] = s;
        }
        let period = self.period_guess();
        let mut p: [f64; P] = match (self.guess, period) {
            (0, _) => self.p1,
            (3, Some(q)) => q,
            _ => std::array::from_fn(|i| 2.0 * self.p1[i] - self.p2[i]),
        };
        d.guess(&mut p);
        let (mut y, mut f) = ([0.0; P], [[0.0; P]; P]);
        let mut it = 0;
        loop {
            self.remainder(d, &p, &mut y, &mut f);
            it += 1;
            let mut r = [0.0; P];
            let mut jm = [[0.0; P]; P];
            for i in 0..P {
                let mut s = p[i] - p0[i];
                for l in 0..P {
                    s -= self.k[i][l] * y[l];
                }
                r[i] = s;
                for &(at, nb) in D::BLOCKS {
                    for j in at..at + nb {
                        let mut s = if i == j { 1.0 } else { 0.0 };
                        for l in at..at + nb {
                            s -= self.k[i][l] * f[l][j];
                        }
                        jm[i][j] = s;
                    }
                }
            }
            super::rev1::solve_dense(&mut jm, &mut r);
            let big = r.iter().fold(0.0f64, |m, v| m.max(v.abs()));
            if big > self.limit {
                let s = self.limit / big;
                r.iter_mut().for_each(|v| *v *= s);
            }
            let before = p;
            for i in 0..P {
                p[i] -= r[i];
            }
            if d.limit(&before, &mut p) && it < CAP {
                continue;
            }
            if big <= self.tol || it >= CAP || !big.is_finite() {
                if big > self.tol || !big.is_finite() {
                    n.capped += 1;
                }
                for &(at, nb) in D::BLOCKS {
                    for i in at..at + nb {
                        let mut s = 0.0;
                        for j in at..at + nb {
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
        let mut x = [0.0; M];
        for i in 0..M {
            let mut s = 0.0;
            for j in 0..M {
                s += self.phi[i][j] * self.x[j];
            }
            for j in 0..U {
                s += self.xc[i][j] * u[j];
            }
            for k in 0..4 {
                s += self.xs[k][i] * sv[k];
            }
            for j in 0..P {
                s += self.xy0[i][j] * self.y[j] + self.xy1[i][j] * y[j];
            }
            x[i] = s;
        }
        let mut o = [0.0; O];
        for i in 0..O {
            let mut s = self.os[i] * sv[2];
            for j in 0..M {
                s += self.co[i][j] * x[j];
            }
            for j in 0..U {
                s += self.oc[i][j] * u[j];
            }
            for j in 0..P {
                s += self.fo[i][j] * y[j];
            }
            o[i] = s;
        }
        let mut err = [0.0f64, 0.0, 0.0, f64::INFINITY];
        for i in 0..P {
            err[0] = err[0].max((p[i] - self.p1[i]).abs());
            err[1] = err[1].max((p[i] - 2.0 * self.p1[i] + self.p2[i]).abs());
        }
        if let Some(q) = period {
            err[3] = (0..P).fold(0.0f64, |m, i| m.max((p[i] - q[i]).abs()));
        }
        self.guess = [0usize, 1]
            .into_iter()
            .chain(self.periodic.then_some(3))
            .min_by(|&a, &b| err[a].total_cmp(&err[b]))
            .unwrap_or(1) as u8;
        self.track(&p);
        self.x = x;
        self.y = y;
        for q in 0..P {
            self.hl[q] = 2.0 * self.cq * self.c_op[q] * p[q] - self.hl[q];
        }
        self.s = [self.s[1], self.s[2], u[SIG]];
        self.p2 = self.p1;
        self.p1 = p;
        self.u_last = *u;
        o
    }

    fn period_guess(&self) -> Option<[f64; P]> {
        if !self.periodic {
            return None;
        }
        let t = self.crossings[1] - self.crossings[0];
        let last = self.count as f64 - self.crossings[1];
        if !(3.0..=28.0).contains(&t) || !(0.0..=1.5 * t).contains(&last) || self.count < 34 {
            return None;
        }
        let back = self.count as f64 - t;
        let k = back.floor();
        let x = back - k;
        if k + 2.0 > self.count as f64 - 1.0 {
            return None;
        }
        let at = |j: f64| -> &[f64; P] { &self.hist[(j as u64 % 32) as usize] };
        let (a, b, c, d) = (at(k - 1.0), at(k), at(k + 1.0), at(k + 2.0));
        let w = [
            -x * (x - 1.0) * (x - 2.0) / 6.0,
            (x + 1.0) * (x - 1.0) * (x - 2.0) / 2.0,
            -(x + 1.0) * x * (x - 2.0) / 2.0,
            (x + 1.0) * x * (x - 1.0) / 6.0,
        ];
        Some(std::array::from_fn(|i| {
            w[0] * a[i] + w[1] * b[i] + w[2] * c[i] + w[3] * d[i]
        }))
    }

    fn track(&mut self, p: &[f64; P]) {
        if !self.periodic {
            return;
        }
        let v = p[P - 1];
        let prev = self.hist[((self.count + 31) % 32) as usize][P - 1];
        self.mean += 0.01 * (v - self.mean);
        if self.count > 0 && prev < self.mean && v >= self.mean {
            let at = self.count as f64 - 1.0 + (self.mean - prev) / (v - prev);
            self.crossings = [self.crossings[1], at];
        }
        self.hist[(self.count % 32) as usize] = *p;
        self.count += 1;
    }

    /// Every node's voltage at the last step's end, for diagnostics.
    pub fn nodes(&self) -> Vec<f64> {
        let mut v = vec![0.0; self.cv.rows];
        let mut u = self.u_last.to_vec();
        u[SIG] = self.s[2];
        for (i, v) in v.iter_mut().enumerate() {
            for j in 0..M {
                *v += self.cv[(i, j)] * self.x[j];
            }
            for j in 0..U {
                *v += self.dv[(i, j)] * u[j];
            }
            for j in 0..P {
                *v += self.fv[(i, j)] * self.y[j];
            }
        }
        v
    }

    /// The step's linearisation about the operating point, from the signal to read `out`:
    /// `s' = A s + B u`, `o = C s + D u` over the state `[x, the charges' histories, the last
    /// remainder, the last three signal samples]`; the reads lag the input one sample.
    pub fn linearised<D: Devices<P>>(
        &self,
        d: &mut D,
        out: usize,
        c: f64,
    ) -> (Mat, Vec<f64>, Vec<f64>, f64) {
        let (f, dq, gh) = d.linear(&self.p_op);
        let fr: [[f64; P]; P] = std::array::from_fn(|i| {
            std::array::from_fn(|j| f[i][j] - self.g_op[i][j] - c * self.t[i][j] * self.c_op[j])
        });
        let mut ikf = Mat::zeros(P, P);
        for i in 0..P {
            for j in 0..P {
                let mut v = if i == j { 1.0 } else { 0.0 };
                for l in 0..P {
                    v -= self.k[i][l] * fr[l][j];
                }
                ikf[(i, j)] = v;
            }
        }
        let minv = Lu::new(&ikf).inverse();
        // The state also carries the linear capacitances' histories `hl` (last `P`).
        let dim = M + 2 * P + 3 + P;
        // The linear step on a state `st` and a new signal `un`: (next state, read).
        let apply = |st: &[f64], un: f64| -> (Vec<f64>, f64) {
            let (x, hq, yn, sh, hl) = (
                &st[..M],
                &st[M..M + P],
                &st[M + P..M + 2 * P],
                &st[M + 2 * P..M + 2 * P + 3],
                &st[M + 2 * P + 3..],
            );
            let sv = [sh[0], sh[1], sh[2], un];
            let mut rhs = [0.0; P];
            for i in 0..P {
                let mut s = 0.0;
                for j in 0..M {
                    s += self.px[i][j] * x[j];
                }
                for k in 0..4 {
                    s += self.ps[k][i] * sv[k];
                }
                for j in 0..P {
                    s += self.py0[i][j] * yn[j];
                }
                for l in 0..P {
                    for q in 0..P {
                        s += self.k[i][l] * (gh[l][q] * hq[q] + self.t[l][q] * hl[q]);
                    }
                }
                rhs[i] = s;
            }
            let dp: Vec<f64> = (0..P)
                .map(|i| (0..P).map(|j| minv[(i, j)] * rhs[j]).sum())
                .collect();
            let y: Vec<f64> = (0..P)
                .map(|i| {
                    (0..P)
                        .map(|j| fr[i][j] * dp[j] + gh[i][j] * hq[j] + self.t[i][j] * hl[j])
                        .sum()
                })
                .collect();
            let mut next = vec![0.0; dim];
            for i in 0..M {
                let mut s = 0.0;
                for j in 0..M {
                    s += self.phi[i][j] * x[j];
                }
                for k in 0..4 {
                    s += self.xs[k][i] * sv[k];
                }
                for j in 0..P {
                    s += self.xy0[i][j] * yn[j] + self.xy1[i][j] * y[j];
                }
                next[i] = s;
            }
            for i in 0..P {
                next[M + i] = 2.0 * c * (0..P).map(|j| dq[i][j] * dp[j]).sum::<f64>() - hq[i];
                next[M + P + i] = y[i];
            }
            next[M + 2 * P] = sh[1];
            next[M + 2 * P + 1] = sh[2];
            next[M + 2 * P + 2] = un;
            for q in 0..P {
                next[M + 2 * P + 3 + q] = 2.0 * c * self.c_op[q] * dp[q] - hl[q];
            }
            let mut o = self.os[out] * sv[2];
            for j in 0..M {
                o += self.co[out][j] * next[j];
            }
            for j in 0..P {
                o += self.fo[out][j] * y[j];
            }
            (next, o)
        };
        let mut a = Mat::zeros(dim, dim);
        let mut cc = vec![0.0; dim];
        for j in 0..dim {
            let mut e = vec![0.0; dim];
            e[j] = 1.0;
            let (nx, o) = apply(&e, 0.0);
            for i in 0..dim {
                a[(i, j)] = nx[i];
            }
            cc[j] = o;
        }
        let (b, dd) = apply(&vec![0.0; dim], 1.0);
        (a, b, cc, dd)
    }
}
