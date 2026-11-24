//! A small device-level network stepped on the audio grid: the offline network's own device
//! equations (`vco_prep::Net`, the same cards, junction limiting and charges), BDF2 at a fixed
//! step, Newton's method to the offline solve's convergence test, and inputs at its boundary
//! (held nodes) that move from sample to sample. Every buffer is allocated when it is built; a
//! step allocates nothing. A step whose Newton iteration fails is split into four, then sixteen,
//! counted (`RtStats`); one that still fails keeps its last state and is counted as failed.
//!
//! This is the dense form, for validation: its cost grows as the cube of the node count.

use super::vco_prep::{Net, solve};

/// Newton iterations allowed a step (the offline solve's cap).
const CAP: usize = 60;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct RtStats {
    pub steps: u64,
    pub newton: u64,
    /// Steps split after a failed Newton iteration, and steps that failed when split.
    pub split: u64,
    pub failed: u64,
}

#[derive(Debug, Clone)]
pub struct RtNet {
    net: Net,
    /// The step, s.
    h: f64,
    /// The solution now and one step before, the charges at both, the step between them.
    x: Vec<f64>,
    xp: Vec<f64>,
    q1: Vec<f64>,
    q2: Vec<f64>,
    h1: f64,
    order2: bool,
    lims: Vec<f64>,
    trial_lims: Vec<f64>,
    xt: Vec<f64>,
    f: Vec<f64>,
    jac: Vec<Vec<f64>>,
    q: Vec<f64>,
    dq: Vec<Vec<f64>>,
    a: Vec<Vec<f64>>,
    b: Vec<f64>,
    cn: Vec<(usize, usize)>,
    pub stats: RtStats,
}

impl RtNet {
    /// `net` (its inputs held with `Net::fix`) stepped at `rate`, from its operating point.
    pub fn new(net: Net, rate: f64) -> Result<Self, String> {
        let x = net.dc(&[])?;
        Self::from_state(net, rate, x)
    }

    /// `net` stepped at `rate` from node voltages `x0` (held nodes take their held values).
    pub fn from_state(net: Net, rate: f64, mut x0: Vec<f64>) -> Result<Self, String> {
        let n = net.nodes();
        if x0.len() != n || x0.iter().any(|v| !v.is_finite()) || !rate.is_finite() || rate <= 0.0 {
            return Err("invalid start".into());
        }
        for (k, v) in x0.iter_mut().enumerate() {
            if let Some(h) = net.held(k) {
                *v = h;
            }
        }
        let c = net.charge_nodes().len();
        let mut s = Self {
            h: 1.0 / rate,
            xp: x0.clone(),
            q1: vec![0.0; c],
            q2: vec![0.0; c],
            h1: 1.0 / rate,
            order2: false,
            lims: vec![0.0; net.junctions()],
            trial_lims: vec![0.0; net.junctions()],
            xt: x0.clone(),
            f: vec![0.0; n],
            jac: vec![vec![0.0; n]; n],
            q: vec![0.0; c],
            dq: vec![vec![0.0; n]; c],
            a: vec![vec![0.0; n]; n],
            b: vec![0.0; n],
            cn: net.charge_nodes(),
            x: x0,
            net,
            stats: RtStats::default(),
        };
        let mut old = s.lims.clone();
        s.net.eval(
            &s.x, &mut old, true, 0.0, &mut s.f, &mut s.jac, &mut s.q, &mut s.dq,
        );
        s.lims = old;
        s.q1.copy_from_slice(&s.q);
        Ok(s)
    }

    pub fn net(&self) -> &Net {
        &self.net
    }

    /// Node `k`'s voltage now.
    #[inline]
    pub fn v(&self, k: usize) -> f64 {
        self.x[k]
    }

    /// Sets held node `k` (an input) for the next step.
    #[inline]
    pub fn set(&mut self, k: usize, volts: f64) {
        self.net.set_held(k, volts);
    }

    /// Forgets the history (after a discontinuity in an input): the next step is backward Euler.
    pub fn restart(&mut self) {
        self.order2 = false;
    }

    /// One sample. Returns false if the step failed even when split (its last state kept).
    pub fn step(&mut self) -> bool {
        self.stats.steps += 1;
        let h = self.h;
        if self.attempt(h) {
            return true;
        }
        for parts in [4usize, 16] {
            self.stats.split += 1;
            let mut ok = true;
            for _ in 0..parts {
                if !self.attempt(h / parts as f64) {
                    ok = false;
                    break;
                }
            }
            if ok {
                return true;
            }
        }
        self.stats.failed += 1;
        false
    }

    fn attempt(&mut self, h: f64) -> bool {
        let n = self.x.len();
        let (a0, a1, a2) = if self.order2 {
            let r = h / self.h1;
            (
                (1.0 + 2.0 * r) / ((1.0 + r) * h),
                -(1.0 + r) / h,
                r * r / ((1.0 + r) * h),
            )
        } else {
            (1.0 / h, -1.0 / h, 0.0)
        };
        // The guess: the line through the last two solutions.
        let r = if self.order2 { h / self.h1 } else { 0.0 };
        for k in 0..n {
            self.xt[k] = match self.net.held(k) {
                Some(v) => v,
                None => self.x[k] + r * (self.x[k] - self.xp[k]),
            };
        }
        self.trial_lims.copy_from_slice(&self.lims);
        let mut ok = false;
        for _ in 0..CAP {
            self.stats.newton += 1;
            let lim = self.net.eval(
                &self.xt,
                &mut self.trial_lims,
                false,
                0.0,
                &mut self.f,
                &mut self.jac,
                &mut self.q,
                &mut self.dq,
            );
            for (row, src) in self.a.iter_mut().zip(&self.jac) {
                row.copy_from_slice(src);
            }
            self.b.copy_from_slice(&self.f);
            for (k, &(p, m)) in self.cn.iter().enumerate() {
                let i = a0 * self.q[k] + a1 * self.q1[k] + a2 * self.q2[k];
                self.b[p] += i;
                self.b[m] -= i;
                for (col, d) in self.dq[k].iter().enumerate() {
                    if *d != 0.0 {
                        let g = a0 * d;
                        self.a[p][col] += g;
                        self.a[m][col] -= g;
                    }
                }
            }
            self.b.iter_mut().for_each(|v| *v = -*v);
            for i in 0..n {
                if self.net.held(i).is_some() {
                    self.a[i].iter_mut().for_each(|v| *v = 0.0);
                    self.a[i][i] = 1.0;
                    self.b[i] = 0.0;
                }
            }
            if !solve(&mut self.a, &mut self.b) {
                break;
            }
            let mut small = true;
            for (xi, d) in self.xt.iter_mut().zip(&self.b) {
                if !d.is_finite() || d.abs() > 1e-9 + 1e-9 * xi.abs() {
                    small = false;
                }
                *xi += d;
            }
            if self.xt.iter().any(|v| !v.is_finite()) {
                break;
            }
            if small && !lim {
                ok = true;
                break;
            }
        }
        if !ok {
            return false;
        }
        // The charges at the solution.
        self.net.eval(
            &self.xt,
            &mut self.trial_lims,
            false,
            0.0,
            &mut self.f,
            &mut self.jac,
            &mut self.q,
            &mut self.dq,
        );
        self.q2.copy_from_slice(&self.q1);
        self.q1.copy_from_slice(&self.q);
        self.xp.copy_from_slice(&self.x);
        self.x.copy_from_slice(&self.xt);
        self.lims.copy_from_slice(&self.trial_lims);
        self.h1 = h;
        self.order2 = true;
        true
    }
}
