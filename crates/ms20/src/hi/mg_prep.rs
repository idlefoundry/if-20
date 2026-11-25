//! The MG's preparation (`hi::mg`): its network in each Schmitt state from the device-level DC
//! solve and its transitions from the device-level transient, both from `ms20-circuit`'s parts
//! (`vco_prep::Net`, the same element equations ngspice evaluates). Offline only.

use super::vco_prep::{Net, Tolerance, Transient};
use crate::calibration::Calibration;
use ms20_circuit::{
    Panel, devices as md,
    part::{Kind, POT_MIN, Part, Section},
};

/// A transition's table spacing, s, and length (points): the first 96 us at 0.5 us, then 4 us
/// to 512 us.
pub const FINE: f64 = 0.5e-6;
pub const FINE_POINTS: usize = 192;
pub const COARSE: f64 = 4e-6;
pub const COARSE_POINTS: usize = 104;
/// The transition starts this long before the static branch's fold, s.
pub const LEAD: f64 = 20e-6;
/// The transition's end, s (where its residual is zero by construction).
pub const T_POST: f64 = FINE * FINE_POINTS as f64 + COARSE * COARSE_POINTS as f64;
/// Points of the branch table before a transition.
pub const BRANCH: usize = 24;
/// The branch table's span before the transition's start, V of the triangle.
pub const BRANCH_SPAN: f64 = 0.3;

/// The branch table's point `k`'s distance before the start, V: quartic in `k`, so that the
/// points crowd towards the start where the Schmitt input's sag bends hardest (the last but
/// one a microvolt away).
pub fn branch_distance(k: usize) -> f64 {
    let u = (BRANCH - 1 - k) as f64 / (BRANCH - 1) as f64;
    BRANCH_SPAN * (u * u) * (u * u)
}

/// The (fractional) branch point at `d` V before the start (inverse of [`branch_distance`]).
pub fn branch_point(d: f64) -> f64 {
    (BRANCH - 1) as f64 * (1.0 - libm::sqrt(libm::sqrt((d / BRANCH_SPAN).clamp(0.0, 1.0))))
}

/// The τ of transition table point `k`.
pub fn tau(k: usize) -> f64 {
    if k <= FINE_POINTS {
        k as f64 * FINE
    } else {
        FINE * FINE_POINTS as f64 + (k - FINE_POINTS) as f64 * COARSE
    }
}
pub const POINTS: usize = FINE_POINTS + COARSE_POINTS + 1;

/// One Schmitt state's data at one panel.
#[derive(Debug, Clone)]
pub struct State {
    /// The ramp: d(tri)/dt = s0 + s1 tri, V/s.
    pub s0: f64,
    pub s1: f64,
    /// The square, its inverse and the pulse output at tri = 0, and their slopes in tri.
    pub levels: [f64; 3],
    pub level_slopes: [f64; 3],
    /// Where the transition starts (tri), V, and the branch table before it: the three
    /// levels at [`branch_distance`] before it.
    pub start: f64,
    pub branch: [[f64; 3]; BRANCH],
    /// After the start: the new ramp's line `start + offset + s_new τ` (s_new the other state's
    /// slope at the line), the triangle's residual from that line and the three levels at each
    /// table τ.
    pub offset: f64,
    pub residual: Vec<f64>,
    pub transition: Vec<[f64; 3]>,
    /// Work: DC solves, transient steps, rejected steps.
    pub work: [u64; 3],
}

/// The MG's parts at a panel and the values the preparation reads.
#[derive(Debug, Clone)]
pub struct Prep {
    parts: Vec<Part>,
    c22: f64,
    r_top: f64,
    r_bot: f64,
    r149: f64,
    card: md::OpAmp,
    /// The transient's tolerances and longest step.
    pub tol: Tolerance,
    pub h_max: f64,
}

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

/// A pot's track and electrical position.
pub fn pot(parts: &[Part], name: &str) -> Result<(f64, f64), String> {
    parts
        .iter()
        .find(|p| p.refdes == name)
        .and_then(|p| match p.kind {
            Kind::Pot { r, pos, .. } => Some((r, pos)),
            _ => None,
        })
        .ok_or_else(|| format!("missing pot {name}"))
}

/// A pot's halves as the netlist writes them: (terminal 3 to wiper, wiper to terminal 1).
pub fn halves(r: f64, pos: f64) -> (f64, f64) {
    let lower = (r * pos).clamp(POT_MIN, r - POT_MIN);
    (r - lower, lower)
}

const NODES: [&str; 6] = [
    "mg_triangle_drive",
    "mg_integration_sum",
    "mg_schmitt_plus",
    "mg_square_drive",
    "mg_inverted_square",
    "mg_pulse",
];

impl Prep {
    pub fn new(panel: &Panel, cal: &Calibration) -> Result<Self, String> {
        let parts = cal.parts(&[Section::ModulationGenerator], panel)?;
        let (r26, shape) = pot(&parts, "VR26")?;
        let (r_top, r_bot) = halves(r26, shape);
        Ok(Self {
            c22: value(&parts, "C22")?,
            r149: value(&parts, "R149")?,
            r_top,
            r_bot,
            card: md::OATL081,
            parts,
            tol: Tolerance {
                abs: 1e-7,
                rel: 1e-6,
                max_share: 1.0,
            },
            h_max: 2e-6,
        })
    }

    fn reduced(&self) -> Result<Net, String> {
        let parts: Vec<Part> = self
            .parts
            .iter()
            .filter(|p| p.refdes != "IC14" && p.refdes != "C22")
            .cloned()
            .collect();
        Net::of_parts(Section::ModulationGenerator, &parts)
    }

    fn hold(&self, net: &mut Net, tri: f64) -> Result<(), String> {
        net.fix("mg_triangle_drive", tri)?;
        net.fix("mg_integration_sum", -tri / self.card.a0)
    }

    /// The integrator's slope at a reduced solution `x`.
    fn slope(&self, net: &Net, x: &[f64]) -> f64 {
        let k = |n: &str| net.index(n).expect("node");
        let sum = x[k("mg_integration_sum")];
        let i_in = (x[k("mg_shape_top")] - sum) / self.r_top
            + (x[k("mg_shape_bottom")] - sum) / self.r_bot
            - self.card.ib;
        -i_in / (self.c22 * (1.0 + 1.0 / self.card.a0))
    }

    fn levels(net: &Net, x: &[f64]) -> [f64; 3] {
        let k = |n: &str| net.index(n).expect("node");
        [
            x[k("mg_square_drive")],
            x[k("mg_inverted_square")],
            x[k("mg_pulse")],
        ]
    }

    /// The state whose square is high (`high`, the triangle falling) or low.
    pub fn state(&self, high: bool) -> Result<State, String> {
        let mut net = self.reduced()?;
        let mut work = [0u64; 3];
        for n in NODES {
            net.index(n).ok_or_else(|| format!("missing {n}"))?;
        }
        let kq = net.index("mg_square_drive").expect("node");
        let ksp = net.index("mg_schmitt_plus").expect("node");
        // Unique beyond the hysteresis: the square high at +3.2 V, low at -3.2 V.
        let first = if high { 3.2 } else { -3.2 };
        self.hold(&mut net, first)?;
        let mut x = net.dc(&[])?;
        work[0] += 1;
        if (x[kq] > 0.0) != high {
            return Err("the MG's state did not follow its triangle".into());
        }
        let dir = if high { -1.0 } else { 1.0 };
        let solves = std::cell::Cell::new(0u64);
        let at = |net: &mut Net, x: &mut Vec<f64>, tri: f64| -> Result<(), String> {
            self.hold(net, tri)?;
            *x = net.dc_continue(x)?;
            solves.set(solves.get() + 1);
            if (x[kq] > 0.0) != high {
                return Err("the MG left its branch".into());
            }
            Ok(())
        };
        // The ramp from two points either side of the middle.
        let mut xs = Vec::new();
        for tri in [1.0 * -dir, 0.0, 1.0 * dir] {
            // Continue towards each point along the branch.
            let mut t = if xs.is_empty() { first } else { -dir };
            while (t - tri).abs() > 1e-12 {
                t = if (tri - t).abs() > 0.5 {
                    t + 0.5 * (tri - t).signum()
                } else {
                    tri
                };
                at(&mut net, &mut x, t)?;
            }
            xs.push(x.clone());
        }
        let (sa, sb) = (self.slope(&net, &xs[0]), self.slope(&net, &xs[2]));
        let (ta, tb) = (-dir, dir);
        let s1 = (sb - sa) / (tb - ta);
        let s0 = self.slope(&net, &xs[1]);
        let (la, lb, lm) = (
            Self::levels(&net, &xs[0]),
            Self::levels(&net, &xs[2]),
            Self::levels(&net, &xs[1]),
        );
        let level_slopes = std::array::from_fn(|i| (lb[i] - la[i]) / (tb - ta));
        // March along the branch to its fold (where the Schmitt trigger snaps): continued to
        // 30 mV short of the Schmitt input's straight-line zero, then by steps that halve where
        // the solve fails or leaves the branch, down to a microvolt.
        let (sp1, sp2) = (xs[1][ksp], xs[2][ksp]);
        let predicted = -sp1 / ((sp2 - sp1) * dir);
        let near = predicted - dir * 0.03;
        let mut tri = dir;
        x = xs[2].clone();
        while (near - tri) * dir > 1e-12 {
            let next = if (near - tri).abs() > 0.5 {
                tri + 0.5 * dir
            } else {
                near
            };
            at(&mut net, &mut x, next)?;
            tri = next;
        }
        let mut step = 0.01;
        let mut good = x.clone();
        while step > 1e-6 {
            let next = tri + dir * step;
            self.hold(&mut net, next)?;
            solves.set(solves.get() + 1);
            // Close to the fold a converging continuation takes a few iterations; 40 without
            // convergence count as past it.
            match net.dc_try(&good, 40) {
                Ok(y) if (y[kq] > 0.0) == high => {
                    tri = next;
                    good = y;
                }
                _ => step *= 0.5,
            }
            if solves.get() > 600 {
                return Err("the MG's march to its fold did not end".into());
            }
        }
        let fold = tri;
        // The transition starts LEAD before the fold at the ramp's slope there.
        let s_fold = self.slope(&net, &good);
        let start = fold - dir * (s_fold.abs() * LEAD).max(1e-6);
        work[0] += solves.get();
        self.hold(&mut net, start)?;
        let xs_start = net.dc_continue(&good)?;
        work[0] += 1;
        let _ = ksp;
        // The branch table, marched back from the start.
        let mut branch = [[0.0; 3]; BRANCH];
        let mut y = xs_start.clone();
        for k in (0..BRANCH).rev() {
            let t = start - dir * branch_distance(k);
            self.hold(&mut net, t)?;
            y = net.dc_continue(&y)?;
            work[0] += 1;
            branch[k] = Self::levels(&net, &y);
        }
        // The transient from the start, on the full network.
        let full = Net::of_parts(Section::ModulationGenerator, &self.parts)?;
        let mut x0 = vec![0.0; full.nodes()];
        for (k, x) in x0.iter_mut().enumerate() {
            if let Some(j) = net.index(full.name(k)) {
                *x = xs_start[j];
            } else if full.name(k) != "IC14:x" {
                return Err(format!("unmapped node {}", full.name(k)));
            }
        }
        let k = |n: &str| net.index(n).expect("node");
        let s_start = self.slope(&net, &xs_start);
        let i_in = -s_start * self.c22 * (1.0 + 1.0 / self.card.a0);
        let i_out =
            -i_in + (xs_start[k("mg_triangle_drive")] - xs_start[k("mg_schmitt_plus")]) / self.r149;
        let kx = full.index("IC14:x").ok_or("no IC14:x")?;
        x0[kx] = start + self.card.rout * i_out;
        let mut tr = Transient::start(&full, x0, self.tol, self.h_max)?;
        let names = [
            "mg_triangle_drive",
            "mg_square_drive",
            "mg_inverted_square",
            "mg_pulse",
        ];
        let ks: Vec<usize> = names
            .iter()
            .map(|n| full.index(n).ok_or(format!("missing {n}")))
            .collect::<Result<_, _>>()?;
        let mut rec: Vec<(f64, [f64; 4])> = Vec::new();
        tr.step_until(T_POST, |t| {
            rec.push((t.time(), std::array::from_fn(|i| t.at(ks[i]))))
        })?;
        work[1] = tr.stats.steps;
        work[2] = tr.stats.rejected;
        if tr.stats.capped > 0 {
            return Err("the MG's transient capped".into());
        }
        let first_point = (
            0.0,
            [
                start,
                xs_start[k("mg_square_drive")],
                xs_start[k("mg_inverted_square")],
                xs_start[k("mg_pulse")],
            ],
        );
        rec.insert(0, first_point);
        let at_t = |t: f64| -> [f64; 4] {
            let i = rec.partition_point(|r| r.0 <= t).clamp(1, rec.len() - 1);
            let (a, b) = (&rec[i - 1], &rec[i]);
            let f = ((t - a.0) / (b.0 - a.0)).clamp(0.0, 1.0);
            std::array::from_fn(|j| a.1[j] + f * (b.1[j] - a.1[j]))
        };
        // The new state's slope at the end, from the other state's DC ramp (its own call).
        let end = at_t(T_POST);
        Ok(State {
            s0,
            s1,
            levels: lm,
            level_slopes,
            start,
            branch,
            // Filled by `pair` once the other state's ramp is known.
            offset: end[0] - start,
            residual: (0..POINTS).map(|i| at_t(tau(i))[0]).collect(),
            transition: (0..POINTS)
                .map(|i| {
                    let v = at_t(tau(i));
                    [v[1], v[2], v[3]]
                })
                .collect(),
            work,
        })
    }

    /// Both states, each transition's line and residual taken against the other's ramp.
    pub fn pair(&self) -> Result<[State; 2], String> {
        let mut high = self.state(true)?;
        let mut low = self.state(false)?;
        let (hs, ls) = ((high.s0, high.s1), (low.s0, low.s1));
        for (s, other) in [(&mut high, ls), (&mut low, hs)] {
            // The transient's triangle at τ (absolute), stored in `residual` for now.
            let tri_end = *s.residual.last().expect("points");
            let slope_end = other.0 + other.1 * tri_end;
            // The line through the end: start + offset + s τ, s the new ramp's slope there.
            let line0 = tri_end - slope_end * T_POST;
            s.offset = line0 - s.start;
            for (i, r) in s.residual.iter_mut().enumerate() {
                *r -= line0 + slope_end * tau(i);
            }
        }
        Ok([high, low])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The full network's analytic Jacobians (the static currents' and the charges', every
    /// element the MG's preparation solves: both JFETs, the three op-amp macromodels, D14, LED1
    /// and the resistors) against central differences, at each state's ramp and near its
    /// switch, each node also moved off its solution so the junctions visit other regions.
    #[test]
    fn the_networks_jacobians_match_central_differences() {
        let cal = Calibration::REFERENCE_2026_11_23;
        for (rate, shape) in [(1.0, 0.5), (0.0, 0.0), (0.5, 1.0)] {
            let mut p = Panel::default();
            (p.mg_rate, p.mg_shape) = (rate, shape);
            let prep = Prep::new(&p, &cal).expect("prep");
            let full = Net::of_parts(Section::ModulationGenerator, &prep.parts).expect("net");
            let mut reduced = prep.reduced().expect("reduced");
            let n = full.nodes();
            let m = full.charge_nodes().len();
            let mut worst = 0.0f64;
            for (start, tri) in [(3.2, 0.5), (3.2, -2.6), (-3.2, -0.5), (-3.2, 2.6)] {
                prep.hold(&mut reduced, start).expect("hold");
                let mut y = reduced.dc(&[]).expect("dc");
                prep.hold(&mut reduced, tri).expect("hold");
                y = reduced.dc_continue(&y).expect("continue");
                for shift in [0.0, 0.05, -0.3] {
                    let mut x: Vec<f64> = (0..n)
                        .map(|k| {
                            let v = reduced.index(full.name(k)).map_or(tri, |j| y[j]);
                            // A deterministic spread of offsets off the solution.
                            v + shift * (((k * 7919) % 13) as f64 / 13.0 - 0.5)
                        })
                        .collect();
                    for (k, xk) in x.iter_mut().enumerate() {
                        if let Some(v) = full.held(k) {
                            *xk = v;
                        }
                    }
                    let eval = |x: &[f64]| {
                        let mut old = vec![0.0; full.junctions()];
                        let (mut f, mut jac) = (vec![0.0; n], vec![vec![0.0; n]; n]);
                        let (mut q, mut dq) = (vec![0.0; m], vec![vec![0.0; n]; m]);
                        full.eval(x, &mut old, true, 0.0, &mut f, &mut jac, &mut q, &mut dq);
                        (f, jac, q, dq)
                    };
                    let (_, jac, _, dq) = eval(&x);
                    for c in 0..n {
                        if full.held(c).is_some() {
                            continue;
                        }
                        let h = 1e-6 * (1.0 + x[c].abs());
                        let (mut xp, mut xm) = (x.clone(), x.clone());
                        xp[c] += h;
                        xm[c] -= h;
                        let (fp, _, qp, _) = eval(&xp);
                        let (fm, _, qm, _) = eval(&xm);
                        for r in 0..n {
                            let fd = (fp[r] - fm[r]) / (2.0 * h);
                            let scale = jac[r].iter().fold(1e-9f64, |a, v| a.max(v.abs()));
                            worst = worst.max((jac[r][c] - fd).abs() / scale);
                        }
                        for r in 0..m {
                            let fd = (qp[r] - qm[r]) / (2.0 * h);
                            let scale = dq[r].iter().fold(1e-18f64, |a, v| a.max(v.abs()));
                            worst = worst.max((dq[r][c] - fd).abs() / scale);
                        }
                    }
                }
            }
            eprintln!("rate {rate} shape {shape}: worst {worst:e}");
            assert!(
                worst.is_finite() && worst < 1e-5,
                "rate {rate} shape {shape}: {worst}"
            );
        }
    }
}
