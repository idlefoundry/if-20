//! A block's linear network and its reduction onto its nonlinear devices' controls, for the HI
//! models written from each block's own equations (`docs/realtime/filter-hi.md`).
//!
//! A block is its nodes' current balances, `G v = Bu u + Bh h + N y`: `G` the resistors and
//! the linear (or linearised) transconductances, `u` the inputs (the constant 1 first: rails,
//! bias currents and linearised devices' operating currents ride on it), `h` each capacitor's
//! trapezoidal history and `y` the nonlinear devices' terminal currents. The trapezoidal rule
//! makes each capacitor a conductance `g = c C` (`c = 2 / step`) beside a source `h`:
//! the current from its first terminal to its second is `g v - h`, and after the step
//! `h' = 2 g v - h`.
//!
//! Every node but the devices' controls is eliminated once, when the block is built
//! ([`Lin::reduce`]): the controls are `p = Ap h + Bp u + K y(p)`, the capacitors' voltages
//! `Ac h + Bc u + Kc y` and the outputs `Ao h + Bo u + Ko y`. Newton's method then runs on the
//! controls alone. Building is not for the audio thread.

use plugin_kit_circuit::la::{Lu, Mat};

/// A terminal: ground, an unknown node, or an input times a scale (a rail is the constant
/// input times its voltage).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Node {
    Ground,
    Free(usize),
    Known { input: usize, scale: f64 },
}

#[derive(Debug, Clone)]
enum El {
    R(Node, Node, f64),
    C(Node, Node, f64),
    /// A current `g (v(cp) - v(cn))` into `to`, out of `from`.
    Vccs {
        to: Node,
        from: Node,
        cp: Node,
        cn: Node,
        g: f64,
    },
    /// A current `coef u[input]` into `node`.
    Inj(Node, usize, f64),
}

/// A block's linear network under construction.
#[derive(Debug, Clone, Default)]
pub struct Lin {
    pub names: Vec<String>,
    pub inputs: Vec<String>,
    known: Vec<(String, Node)>,
    els: Vec<El>,
    /// The capacitors' names and terminals, in the order of `h`.
    pub caps: Vec<String>,
    pub cap_nodes: Vec<(String, String)>,
    /// Each control's terminals.
    pub port_nodes: Vec<(String, String)>,
    /// Each control as (plus, minus); each device output as its injections.
    ports: Vec<(Node, Node)>,
    outs: Vec<Vec<(Node, f64)>>,
    /// The outputs: linear forms over the nodes.
    reads: Vec<Vec<(Node, f64)>>,
}

impl Lin {
    /// A network whose inputs are `1` and then `inputs`.
    pub fn new(inputs: &[&str]) -> Lin {
        let mut l = Lin {
            inputs: std::iter::once("1")
                .chain(inputs.iter().copied())
                .map(str::to_string)
                .collect(),
            ..Lin::default()
        };
        l.known.push(("0".into(), Node::Ground));
        for (i, name) in inputs.iter().enumerate() {
            l.known.push((
                name.to_string(),
                Node::Known {
                    input: i + 1,
                    scale: 1.0,
                },
            ));
        }
        l
    }

    /// `name` held at `volts` (a rail).
    pub fn fixed(&mut self, name: &str, volts: f64) {
        self.known.push((
            name.into(),
            Node::Known {
                input: 0,
                scale: volts,
            },
        ));
    }

    /// The node called `name`, made an unknown if it is new.
    pub fn node(&mut self, name: &str) -> Node {
        if let Some((_, n)) = self.known.iter().find(|(k, _)| k == name) {
            return *n;
        }
        if let Some(i) = self.names.iter().position(|n| n == name) {
            return Node::Free(i);
        }
        self.names.push(name.into());
        Node::Free(self.names.len() - 1)
    }

    pub fn input(&self, name: &str) -> usize {
        self.inputs
            .iter()
            .position(|n| n == name)
            .unwrap_or_else(|| panic!("no input {name}"))
    }

    pub fn r(&mut self, a: &str, b: &str, ohm: f64) {
        assert!(ohm.is_finite() && ohm > 0.0, "resistor {a}-{b}: {ohm}");
        let (a, b) = (self.node(a), self.node(b));
        self.els.push(El::R(a, b, ohm));
    }

    pub fn c(&mut self, name: &str, a: &str, b: &str, farad: f64) {
        assert!(
            farad.is_finite() && farad > 0.0,
            "capacitor {name}: {farad}"
        );
        self.cap_nodes.push((a.into(), b.into()));
        let (a, b) = (self.node(a), self.node(b));
        self.els.push(El::C(a, b, farad));
        self.caps.push(name.into());
    }

    pub fn vccs(&mut self, to: &str, from: &str, cp: &str, cn: &str, g: f64) {
        let el = El::Vccs {
            to: self.node(to),
            from: self.node(from),
            cp: self.node(cp),
            cn: self.node(cn),
            g,
        };
        self.els.push(el);
    }

    /// A current `coef u[input]` into `node`.
    pub fn inj(&mut self, node: &str, input: usize, coef: f64) {
        let n = self.node(node);
        self.els.push(El::Inj(n, input, coef));
    }

    /// A control `v(plus) - v(minus)`; returns its index.
    pub fn port(&mut self, plus: &str, minus: &str) -> usize {
        self.port_nodes.push((plus.into(), minus.into()));
        let p = (self.node(plus), self.node(minus));
        self.ports.push(p);
        self.ports.len() - 1
    }

    /// A device output: a current `coef y` into each node listed.
    pub fn out(&mut self, into: &[(&str, f64)]) -> usize {
        let v = into.iter().map(|&(n, c)| (self.node(n), c)).collect();
        self.outs.push(v);
        self.outs.len() - 1
    }

    /// An output read as `sum coef v(node)`.
    pub fn read(&mut self, terms: &[(&str, f64)]) -> usize {
        let v = terms.iter().map(|&(n, c)| (self.node(n), c)).collect();
        self.reads.push(v);
        self.reads.len() - 1
    }

    /// The node equations' matrices with each capacitor a conductance `c C`: `G`, the inputs'
    /// `Bu`, the capacitors' history incidence `Bh` (+1 at a capacitor's first terminal), the
    /// device outputs' `N`, and the capacitors' conductances.
    fn assemble(&self, c: f64) -> (Mat, Mat, Mat, Mat, Vec<f64>) {
        self.assemble_each(&|_| c)
    }

    /// As [`Lin::assemble`], capacitor `k` (in the order of `h`) a conductance `c(k) C`.
    fn assemble_each(&self, c: &dyn Fn(usize) -> f64) -> (Mat, Mat, Mat, Mat, Vec<f64>) {
        let n = self.names.len();
        let nu = self.inputs.len();
        let ns = self.caps.len();
        let ny = self.outs.len();
        let mut g = Mat::zeros(n, n);
        let mut bu = Mat::zeros(n, nu);
        let mut bh = Mat::zeros(n, ns);
        let mut gcap = Vec::with_capacity(ns);
        // A conductance `gv` from node `a` (row) controlled by `v(b)`: G[a][b] += gv, or the
        // input's share moved to the right.
        let stamp = |g: &mut Mat, bu: &mut Mat, row: Node, col: Node, gv: f64| {
            if let Node::Free(i) = row {
                match col {
                    Node::Free(j) => g[(i, j)] += gv,
                    Node::Known { input, scale } => bu[(i, input)] -= gv * scale,
                    Node::Ground => {}
                }
            }
        };
        let mut cap = 0;
        for el in &self.els {
            match *el {
                El::R(a, b, ohm) | El::C(a, b, ohm) => {
                    let gv = match el {
                        El::R(..) => 1.0 / ohm,
                        _ => {
                            let gv = c(cap) * ohm;
                            gcap.push(gv);
                            if let Node::Free(i) = a {
                                bh[(i, cap)] += 1.0;
                            }
                            if let Node::Free(i) = b {
                                bh[(i, cap)] -= 1.0;
                            }
                            cap += 1;
                            gv
                        }
                    };
                    stamp(&mut g, &mut bu, a, a, gv);
                    stamp(&mut g, &mut bu, a, b, -gv);
                    stamp(&mut g, &mut bu, b, b, gv);
                    stamp(&mut g, &mut bu, b, a, -gv);
                }
                El::Vccs {
                    to,
                    from,
                    cp,
                    cn,
                    g: gv,
                } => {
                    // A current into `to` is a source on its right side: G[to] -= g.
                    stamp(&mut g, &mut bu, to, cp, -gv);
                    stamp(&mut g, &mut bu, to, cn, gv);
                    stamp(&mut g, &mut bu, from, cp, gv);
                    stamp(&mut g, &mut bu, from, cn, -gv);
                }
                El::Inj(node, input, coef) => {
                    if let Node::Free(i) = node {
                        bu[(i, input)] += coef;
                    }
                }
            }
        }
        let mut ny_m = Mat::zeros(n, ny);
        for (j, o) in self.outs.iter().enumerate() {
            for &(node, coef) in o {
                if let Node::Free(i) = node {
                    ny_m[(i, j)] += coef;
                }
            }
        }
        (g, bu, bh, ny_m, gcap)
    }

    /// The reduction with each capacitor's conductance `c C`.
    pub fn reduce(&self, c: f64) -> Result<Reduced, String> {
        self.reduce_with(&|_| c)
    }

    /// The reduction with capacitor `k`'s conductance `cs[k] C` (a companion factor of its own
    /// for each capacitor: a block joining a prewarped filter to a network that is not). A factor
    /// of 0 leaves its capacitor open, as [`Lin::reduce`]'s does (a DC solve).
    pub fn reduce_each(&self, cs: &[f64]) -> Result<Reduced, String> {
        if cs.len() != self.caps.len() || cs.iter().any(|c| !c.is_finite() || *c < 0.0) {
            return Err("one finite, non-negative companion factor a capacitor".into());
        }
        self.reduce_with(&|k| cs[k])
    }

    fn reduce_with(&self, c: &dyn Fn(usize) -> f64) -> Result<Reduced, String> {
        let n = self.names.len();
        let nu = self.inputs.len();
        let ns = self.caps.len();
        let ny = self.outs.len();
        let (g, bu, bh, ny_m, gcap) = self.assemble_each(c);
        let lu = Lu::new(&g);
        if lu.rcond.is_nan() || lu.rcond <= 1e-18 {
            let empty: Vec<&str> = (0..n)
                .filter(|&i| (0..n).all(|j| g[(i, j)] == 0.0) || (0..n).all(|j| g[(j, i)] == 0.0))
                .map(|i| self.names[i].as_str())
                .collect();
            // Islands: connected nodes whose rows sum to nothing (no path to a known node).
            let mut seen = vec![false; n];
            let mut islands = Vec::new();
            for s0 in 0..n {
                if seen[s0] {
                    continue;
                }
                let mut comp = vec![s0];
                seen[s0] = true;
                let mut k = 0;
                while k < comp.len() {
                    let i = comp[k];
                    for j in 0..n {
                        if !seen[j] && (g[(i, j)] != 0.0 || g[(j, i)] != 0.0) {
                            seen[j] = true;
                            comp.push(j);
                        }
                    }
                    k += 1;
                }
                let grounded = comp.iter().any(|&i| {
                    let sum: f64 = (0..n).map(|j| g[(i, j)]).sum();
                    sum.abs() > 1e-15 * g[(i, i)].abs()
                });
                if !grounded {
                    islands.push(
                        comp.iter()
                            .map(|&i| self.names[i].clone())
                            .collect::<Vec<_>>(),
                    );
                }
            }
            return Err(format!(
                "singular block network (rcond {:e}; nodes with no conductance: {empty:?}; floating: {islands:?})",
                lu.rcond
            ));
        }
        let mh = lu.solve_mat(&bh);
        let mu = lu.solve_mat(&bu);
        let my = lu.solve_mat(&ny_m);
        // A linear form's rows over (h, u, y).
        let forms = |terms: &[Vec<(Node, f64)>]| {
            let r = terms.len();
            let (mut a, mut b, mut k) = (Mat::zeros(r, ns), Mat::zeros(r, nu), Mat::zeros(r, ny));
            for (row, t) in terms.iter().enumerate() {
                for &(node, coef) in t {
                    match node {
                        Node::Free(i) => {
                            for j in 0..ns {
                                a[(row, j)] += coef * mh[(i, j)];
                            }
                            for j in 0..nu {
                                b[(row, j)] += coef * mu[(i, j)];
                            }
                            for j in 0..ny {
                                k[(row, j)] += coef * my[(i, j)];
                            }
                        }
                        Node::Known { input, scale } => b[(row, input)] += coef * scale,
                        Node::Ground => {}
                    }
                }
            }
            (a, b, k)
        };
        let ports: Vec<Vec<(Node, f64)>> = self
            .ports
            .iter()
            .map(|&(p, m)| vec![(p, 1.0), (m, -1.0)])
            .collect();
        let mut caps = Vec::with_capacity(ns);
        for el in &self.els {
            if let El::C(a, b, _) = *el {
                caps.push(vec![(a, 1.0), (b, -1.0)]);
            }
        }
        let (ap, bp, k) = forms(&ports);
        let (ac, bc, kc) = forms(&caps);
        let (ao, bo, ko) = forms(&self.reads);
        let all = [&ap, &bp, &k, &ac, &bc, &kc, &ao, &bo, &ko];
        if all.iter().any(|m| m.a.iter().any(|v| !v.is_finite())) {
            return Err("non-finite block reduction".into());
        }
        Ok(Reduced {
            ap,
            bp,
            k,
            ac,
            bc,
            kc,
            ao,
            bo,
            ko,
            gcap,
        })
    }

    /// The block as a continuous-time state space in its capacitors' voltages `x` (each
    /// capacitor a voltage source for the node equations; no capacitor loops):
    /// `x' = A x + Bu u + E y`, the controls `p = Cp x + Dp u + Fp y`, the reads
    /// `o = Co x + Do u + Fo y`, and every node `v = Cv x + Dv u + Fv y`.
    pub fn continuous(&self) -> Result<Continuous, String> {
        let n = self.names.len();
        let nu = self.inputs.len();
        let ny = self.outs.len();
        let (g, bu, bh0, ny_m, _) = self.assemble(0.0);
        // Capacitors in parallel (the same two nodes) are one state.
        let mut pairs: Vec<(Node, Node)> = Vec::new();
        let mut farads: Vec<f64> = Vec::new();
        let mut of = Vec::new();
        for el in &self.els {
            if let El::C(a, b, f) = *el {
                if let Some(k) = pairs.iter().position(|&(x, y)| (x, y) == (a, b)) {
                    farads[k] += f;
                    of.push((k, 1.0));
                } else if let Some(k) = pairs.iter().position(|&(x, y)| (x, y) == (b, a)) {
                    farads[k] += f;
                    of.push((k, -1.0));
                } else {
                    pairs.push((a, b));
                    farads.push(f);
                    of.push((pairs.len() - 1, 1.0));
                }
            }
        }
        let m = pairs.len();
        let mut bh = Mat::zeros(n, m);
        for (c, &(k, sign)) in of.iter().enumerate() {
            for i in 0..n {
                bh[(i, k)] += sign * bh0[(i, c)];
            }
        }
        let bh = {
            // Keep one incidence a state (the sum above doubled a parallel pair's).
            let mut b = Mat::zeros(n, m);
            for (k, &(a, bb)) in pairs.iter().enumerate() {
                if let Node::Free(i) = a {
                    b[(i, k)] = 1.0;
                }
                if let Node::Free(i) = bb {
                    b[(i, k)] = -1.0;
                }
            }
            let _ = bh;
            b
        };
        // [[G, Bh], [Bh^T, 0]] [v; i] = [Bu u + N y; x - Ku u], i each capacitor's current
        // from its first terminal to its second.
        let mut big = Mat::zeros(n + m, n + m);
        for i in 0..n {
            for j in 0..n {
                big[(i, j)] = g[(i, j)];
            }
            for k in 0..m {
                big[(i, n + k)] = bh[(i, k)];
                big[(n + k, i)] = bh[(i, k)];
            }
        }
        let mut ku = Mat::zeros(m, nu);
        for (k, &(a, b)) in pairs.iter().enumerate() {
            for (node, sign) in [(a, 1.0), (b, -1.0)] {
                if let Node::Known { input, scale } = node {
                    ku[(k, input)] += sign * scale;
                }
            }
        }
        let lu = Lu::new(&big);
        if lu.rcond.is_nan() || lu.rcond <= 1e-18 {
            let zero_rows: Vec<String> = (0..n + m)
                .filter(|&i| (0..n + m).all(|j| big[(i, j)] == 0.0))
                .map(|i| {
                    if i < n {
                        self.names[i].clone()
                    } else {
                        self.caps[i - n].clone()
                    }
                })
                .collect();
            let zero_cols: Vec<String> = (0..n + m)
                .filter(|&j| (0..n + m).all(|i| big[(i, j)] == 0.0))
                .map(|i| {
                    if i < n {
                        self.names[i].clone()
                    } else {
                        self.caps[i - n].clone()
                    }
                })
                .collect();
            return Err(format!(
                "singular capacitor network (rcond {:e}; empty rows {zero_rows:?}, columns {zero_cols:?})",
                lu.rcond
            ));
        }
        let rhs = |cols: usize, f: &dyn Fn(usize, usize) -> f64| {
            let mut r = Mat::zeros(n + m, cols);
            for i in 0..n + m {
                for j in 0..cols {
                    r[(i, j)] = f(i, j);
                }
            }
            lu.solve_mat(&r)
        };
        let sx = rhs(m, &|i, j| if i == n + j { 1.0 } else { 0.0 });
        let su = rhs(nu, &|i, j| if i < n { bu[(i, j)] } else { -ku[(i - n, j)] });
        let sy = rhs(ny, &|i, j| if i < n { ny_m[(i, j)] } else { 0.0 });
        let rows = |sol: &Mat, from: usize, len: usize, scale: &dyn Fn(usize) -> f64| {
            let mut r = Mat::zeros(len, sol.cols);
            for i in 0..len {
                for j in 0..sol.cols {
                    r[(i, j)] = sol[(from + i, j)] * scale(i);
                }
            }
            r
        };
        let inv_c = |i: usize| 1.0 / farads[i];
        let one = |_| 1.0;
        let (a, b_u, e) = (
            rows(&sx, n, m, &inv_c),
            rows(&su, n, m, &inv_c),
            rows(&sy, n, m, &inv_c),
        );
        let (vx, vu, vy) = (
            rows(&sx, 0, n, &one),
            rows(&su, 0, n, &one),
            rows(&sy, 0, n, &one),
        );
        let forms = |terms: &[Vec<(Node, f64)>]| {
            let r = terms.len();
            let (mut fx, mut fu, mut fy) = (Mat::zeros(r, m), Mat::zeros(r, nu), Mat::zeros(r, ny));
            for (row, t) in terms.iter().enumerate() {
                for &(node, coef) in t {
                    match node {
                        Node::Free(i) => {
                            for j in 0..m {
                                fx[(row, j)] += coef * vx[(i, j)];
                            }
                            for j in 0..nu {
                                fu[(row, j)] += coef * vu[(i, j)];
                            }
                            for j in 0..ny {
                                fy[(row, j)] += coef * vy[(i, j)];
                            }
                        }
                        Node::Known { input, scale } => fu[(row, input)] += coef * scale,
                        Node::Ground => {}
                    }
                }
            }
            (fx, fu, fy)
        };
        let ports: Vec<Vec<(Node, f64)>> = self
            .ports
            .iter()
            .map(|&(p, q)| vec![(p, 1.0), (q, -1.0)])
            .collect();
        let (cp, dp, fp) = forms(&ports);
        let (co, d_o, fo) = forms(&self.reads);
        let all = [&a, &b_u, &e, &cp, &dp, &fp, &co, &d_o, &fo];
        if all.iter().any(|m| m.a.iter().any(|v| !v.is_finite())) {
            return Err("non-finite continuous block".into());
        }
        Ok(Continuous {
            a,
            bu: b_u,
            e,
            cp,
            dp,
            fp,
            co,
            d_o,
            fo,
            cv: vx,
            dv: vu,
            fv: vy,
            states: pairs
                .iter()
                .map(|&(a, b)| {
                    let name = |n: Node| match n {
                        Node::Free(i) => self.names[i].clone(),
                        Node::Ground => "0".to_string(),
                        Node::Known { input, .. } => self.inputs[input].clone(),
                    };
                    (name(a), name(b))
                })
                .collect(),
        })
    }

    /// Each device output's injections (node, coefficient), by name.
    pub fn out_nodes(&self) -> Vec<Vec<(String, f64)>> {
        let name = |n: Node| -> String {
            match n {
                Node::Free(i) => self.names[i].clone(),
                Node::Ground => "0".into(),
                Node::Known { input, .. } => self.inputs[input].clone(),
            }
        };
        self.outs
            .iter()
            .map(|o| o.iter().map(|&(n, c)| (name(n), c)).collect())
            .collect()
    }

    /// The node voltages for histories `h`, inputs `u` and device currents `y` (for
    /// diagnostics and initial states, never on the audio thread).
    pub fn solve_nodes(&self, c: f64, h: &[f64], u: &[f64], y: &[f64]) -> Result<Vec<f64>, String> {
        self.solve_nodes_each(&vec![c; self.caps.len()], h, u, y)
    }

    /// As [`Lin::solve_nodes`], each capacitor at its own companion factor ([`Lin::reduce_each`]).
    pub fn solve_nodes_each(
        &self,
        cs: &[f64],
        h: &[f64],
        u: &[f64],
        y: &[f64],
    ) -> Result<Vec<f64>, String> {
        // Reads of every node, through the same reduction.
        let mut full = self.clone();
        full.reads = (0..self.names.len())
            .map(|i| vec![(Node::Free(i), 1.0)])
            .collect();
        let r = full.reduce_each(cs)?;
        let mut out = vec![0.0; self.names.len()];
        r.ao.mul_vec(h)
            .iter()
            .zip(r.bo.mul_vec(u))
            .zip(r.ko.mul_vec(y))
            .zip(&mut out)
            .for_each(|(((a, b), k), o)| *o = a + b + k);
        Ok(out)
    }

    /// The number of controls and of device outputs.
    pub fn shape(&self) -> (usize, usize) {
        (self.ports.len(), self.outs.len())
    }
}

/// A block as a continuous-time state space ([`Lin::continuous`]).
#[derive(Debug, Clone)]
pub struct Continuous {
    pub a: Mat,
    pub bu: Mat,
    pub e: Mat,
    pub cp: Mat,
    pub dp: Mat,
    pub fp: Mat,
    pub co: Mat,
    pub d_o: Mat,
    pub fo: Mat,
    pub cv: Mat,
    pub dv: Mat,
    pub fv: Mat,
    /// Each state's capacitor terminals (parallel capacitors are one state).
    pub states: Vec<(String, String)>,
}

/// A block's reduced equations (see the module's notes).
#[derive(Debug, Clone)]
pub struct Reduced {
    pub ap: Mat,
    pub bp: Mat,
    pub k: Mat,
    pub ac: Mat,
    pub bc: Mat,
    pub kc: Mat,
    pub ao: Mat,
    pub bo: Mat,
    pub ko: Mat,
    /// Each capacitor's conductance `c C`.
    pub gcap: Vec<f64>,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A divider with a capacitor and a diode-like port, against its node equations by hand.
    #[test]
    fn reduction_matches_the_node_equations() {
        let mut l = Lin::new(&["in"]);
        l.r("in", "a", 1e3);
        l.r("a", "0", 2e3);
        l.c("C1", "a", "b", 1e-6);
        l.r("b", "0", 3e3);
        let p = l.port("b", "0");
        l.out(&[("b", -1.0)]);
        l.read(&[("a", 1.0)]);
        let c = 2.0 * 48e3;
        let r = l.reduce(c).expect("reduce");
        // By hand: node a: (va - vin)/1k + va/2k + g (va - vb) - h = 0; node b: vb/3k
        // + g (vb - va) + h + y = 0 (y leaves b).
        let g = c * 1e-6;
        let (vin, h, y) = (0.7, 1e-4, 2e-5);
        let m = Mat {
            rows: 2,
            cols: 2,
            a: vec![1e-3 + 0.5e-3 + g, -g, -g, 1.0 / 3e3 + g],
        };
        let x = Lu::new(&m).solve(&[vin * 1e-3 + h, -h - y]);
        let pr = r.ap[(p, 0)] * h + r.bp[(p, 1)] * vin + r.k[(p, 0)] * y;
        assert!((pr - x[1]).abs() < 1e-12, "{pr} {}", x[1]);
        let a = r.ao[(0, 0)] * h + r.bo[(0, 1)] * vin + r.ko[(0, 0)] * y;
        assert!((a - x[0]).abs() < 1e-12);
        let vc = r.ac[(0, 0)] * h + r.bc[(0, 1)] * vin + r.kc[(0, 0)] * y;
        assert!((vc - (x[0] - x[1])).abs() < 1e-12);
        assert_eq!(r.gcap, vec![g]);
    }
}
