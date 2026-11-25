//! The modulation generator (MG: FREQUENCY, WAVEFORM) in real time
//! (`docs/realtime/eg1-mg-hi.md`).
//!
//! The circuit (`ms20_circuit::circuit::mg`): IC14 integrates the current that the Schmitt
//! trigger's square (IC15.a, through R147, VR25 and R154) drives through one JFET (Q17 or Q18,
//! switched by IC15.b's inverse and the square through 10 Mohm) and one side of VR26 into C22;
//! the triangle feeds back to IC15.a through R149 against R150. Between switchings every node
//! but the triangle stands still, so the triangle ramps at `s0 + s1 tri` (`s1` from the
//! integrator's finite gain and the Schmitt input's load), exactly integrated each sample.
//! Each switching is an event, timed within the sample where the ramp reaches the transition's
//! start (20 us before the static branch's fold); from there the triangle, square, inverse and
//! pulse follow the prepared transition (512 us, after which the new ramp holds).
//!
//! Prepared once a process ([`Grid`]), offline, from the device-level solves of `mg_prep` (the
//! JFETs' and both op-amp macromodels' equations with their charges, the diodes, every
//! resistor) at FREQUENCY's eleven marks (the build's law) and 21 WAVEFORM positions, denser
//! towards the sawtooth ends. A panel between grid points interpolates bilinearly: the ramp's
//! slope as the rate chain's and VR26's exact resistances with a small prepared correction
//! (`vx`, the gate currents' and the JFET's share, as a voltage), the rest directly, the
//! transitions' residuals scaled by the two slopes.

use super::mg_prep::{self, BRANCH, BRANCH_SPAN, POINTS, Prep, T_POST};
use crate::calibration::Calibration;
use ms20_circuit::{Panel, devices as md, part::Section};
use std::sync::{Arc, Mutex};

/// WAVEFORM's grid (electrical fractions).
pub const SHAPES: [f64; 21] = [
    0.0, 0.005, 0.01, 0.02, 0.035, 0.05, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 0.95, 0.965,
    0.98, 0.99, 0.995, 1.0,
];

/// One state's data at one grid point.
#[derive(Debug, Clone)]
struct Node {
    vx: f64,
    s1: f64,
    levels: [f64; 3],
    level_slopes: [f64; 3],
    start: f64,
    branch: [[f64; 3]; BRANCH],
    /// The transition's offset and residual over the two slopes' magnitudes.
    offset_n: f64,
    residual_n: Vec<f64>,
    transition: Vec<[f64; 3]>,
}

/// The rate chain's and VR26's values the slope's form reads.
#[derive(Debug, Clone, Copy)]
struct Chain {
    r147: f64,
    r25: f64,
    r148: f64,
    r154: f64,
    r26: f64,
    /// C22 with the integrator's finite gain, F.
    c: f64,
    /// The on JFET's resistance with its gate forward, ohm.
    ron: f64,
}

impl Chain {
    /// The wiper's open-circuit share of the square and its source resistance at `rate`.
    fn rate(&self, rate: f64) -> (f64, f64) {
        let (upper, lower) = mg_prep::halves(self.r25, rate);
        let share = (lower + self.r148) / (self.r147 + self.r25 + self.r148);
        let rth = (self.r147 + upper) * (lower + self.r148) / (self.r147 + self.r25 + self.r148);
        (share, rth)
    }

    /// The path's resistance in state `high` (Q18 and VR26's lower side) or low (Q17, upper).
    fn path(&self, shape: f64, high: bool) -> f64 {
        let (upper, lower) = mg_prep::halves(self.r26, shape);
        if high { lower } else { upper }
    }

    /// The straight-line slope: the square `q` through the chain and the path, V/s.
    fn line(&self, rate: f64, shape: f64, high: bool, q: f64) -> (f64, f64) {
        let (share, rth) = self.rate(rate);
        let voc = q * share;
        let r = rth + self.r154 + self.ron + self.path(shape, high);
        (-voc / (self.c * r), voc)
    }
}

/// The prepared grid: FREQUENCY's marks by WAVEFORM's [`SHAPES`], each with both states.
#[derive(Debug)]
pub struct Grid {
    rates: Vec<f64>,
    nodes: Vec<[Node; 2]>,
    chain: Chain,
    /// The squares' nominal levels in the slope's form (high, low), V.
    q: [f64; 2],
    /// Preparation time, s, and threads.
    pub seconds: f64,
    pub threads: usize,
}

type Shared = Mutex<Vec<(Vec<u64>, Arc<Grid>)>>;
static GRIDS: Shared = Mutex::new(Vec::new());

impl Grid {
    fn cache_key(cal: &Calibration) -> Result<(Vec<f64>, Vec<u64>), String> {
        let rates = Self::rates(cal)?;
        let mut key: Vec<u64> = rates.iter().map(|r| r.to_bits()).collect();
        let parts = cal.parts(&[Section::ModulationGenerator], &Panel::default())?;
        key.extend(format!("{parts:?}").bytes().map(u64::from));
        Ok((rates, key))
    }

    /// Installs a precomputed grid into the process-wide cache for `cal`.
    pub(super) fn install_shared(cal: &Calibration, g: Arc<Grid>) -> Result<(), String> {
        let (_, key) = Self::cache_key(cal)?;
        let mut grids = GRIDS.lock().map_err(|_| "MG grids poisoned")?;
        if let Some(entry) = grids.iter_mut().find(|(k, _)| *k == key) {
            entry.1 = g;
        } else {
            grids.push((key, g));
        }
        Ok(())
    }

    pub(super) fn encode(&self, out: &mut Vec<u8>) {
        use super::precomputed as pc;
        pc::put_f64_slice(out, &self.rates);
        pc::put_u32(out, self.nodes.len() as u32);
        for pair in &self.nodes {
            for n in pair {
                pc::put_f64(out, n.vx);
                pc::put_f64(out, n.s1);
                for v in n.levels {
                    pc::put_f64(out, v);
                }
                for v in n.level_slopes {
                    pc::put_f64(out, v);
                }
                pc::put_f64(out, n.start);
                for row in n.branch {
                    for v in row {
                        pc::put_f64(out, v);
                    }
                }
                pc::put_f64(out, n.offset_n);
                pc::put_f64_slice(out, &n.residual_n);
                pc::put_u32(out, n.transition.len() as u32);
                for row in &n.transition {
                    for v in *row {
                        pc::put_f64(out, v);
                    }
                }
            }
        }
        let c = self.chain;
        for v in [
            c.r147, c.r25, c.r148, c.r154, c.r26, c.c, c.ron, self.q[0], self.q[1],
        ] {
            pc::put_f64(out, v);
        }
    }

    pub(super) fn decode(cur: &mut &[u8]) -> Result<Self, String> {
        use super::precomputed as pc;
        let rates = pc::get_f64_vec(cur)?;
        let n_pairs = pc::get_u32(cur)? as usize;
        let mut nodes = Vec::with_capacity(n_pairs);
        for _ in 0..n_pairs {
            let mut pair = Vec::with_capacity(2);
            for _ in 0..2 {
                let vx = pc::get_f64(cur)?;
                let s1 = pc::get_f64(cur)?;
                let levels = [pc::get_f64(cur)?, pc::get_f64(cur)?, pc::get_f64(cur)?];
                let level_slopes = [pc::get_f64(cur)?, pc::get_f64(cur)?, pc::get_f64(cur)?];
                let start = pc::get_f64(cur)?;
                let mut branch = [[0.0; 3]; BRANCH];
                for row in &mut branch {
                    *row = [pc::get_f64(cur)?, pc::get_f64(cur)?, pc::get_f64(cur)?];
                }
                let offset_n = pc::get_f64(cur)?;
                let residual_n = pc::get_f64_vec(cur)?;
                let tlen = pc::get_u32(cur)? as usize;
                let mut transition = Vec::with_capacity(tlen);
                for _ in 0..tlen {
                    transition.push([pc::get_f64(cur)?, pc::get_f64(cur)?, pc::get_f64(cur)?]);
                }
                pair.push(Node {
                    vx,
                    s1,
                    levels,
                    level_slopes,
                    start,
                    branch,
                    offset_n,
                    residual_n,
                    transition,
                });
            }
            let arr: [Node; 2] = pair.try_into().map_err(|_| "mg pair")?;
            nodes.push(arr);
        }
        let chain = Chain {
            r147: pc::get_f64(cur)?,
            r25: pc::get_f64(cur)?,
            r148: pc::get_f64(cur)?,
            r154: pc::get_f64(cur)?,
            r26: pc::get_f64(cur)?,
            c: pc::get_f64(cur)?,
            ron: pc::get_f64(cur)?,
        };
        let q = [pc::get_f64(cur)?, pc::get_f64(cur)?];
        Ok(Self {
            rates,
            nodes,
            chain,
            q,
            seconds: 0.0,
            threads: 0,
        })
    }

    /// The grid for `cal` (shared within the process).
    pub fn shared(cal: &Calibration) -> Result<Arc<Grid>, String> {
        let (rates, key) = Self::cache_key(cal)?;
        let mut grids = GRIDS.lock().map_err(|_| "MG grids poisoned")?;
        if let Some((_, g)) = grids.iter().find(|(k, _)| *k == key) {
            return Ok(g.clone());
        }
        let g = Arc::new(Self::prepare(cal, rates)?);
        grids.push((key, g.clone()));
        Ok(g)
    }

    /// FREQUENCY's marks 0 to 10 as electrical fractions on `cal`'s law.
    pub fn rates(cal: &Calibration) -> Result<Vec<f64>, String> {
        (0..=10)
            .map(|m| {
                let p = Panel {
                    mg_rate: m as f64,
                    ..Panel::default()
                };
                cal.panel(&p).map(|e| e.mg_rate)
            })
            .collect()
    }

    fn prepare(cal: &Calibration, rates: Vec<f64>) -> Result<Self, String> {
        let t0 = std::time::Instant::now();
        let panels: Vec<(usize, Panel)> = rates
            .iter()
            .flat_map(|&r| SHAPES.iter().map(move |&s| (r, s)))
            .enumerate()
            .map(|(k, (r, s))| {
                let mut p = Panel::default();
                (p.mg_rate, p.mg_shape) = (r, s);
                (k, p)
            })
            .collect();
        let threads = std::thread::available_parallelism()
            .map_or(1, |n| n.get())
            .clamp(1, 8);
        let next = Mutex::new(0usize);
        type Slot = Option<Result<[mg_prep::State; 2], String>>;
        let results: Mutex<Vec<Slot>> = Mutex::new(vec![None; panels.len()]);
        std::thread::scope(|s| {
            for _ in 0..threads {
                s.spawn(|| {
                    loop {
                        let k = {
                            let mut n = next.lock().expect("queue");
                            let k = *n;
                            *n += 1;
                            k
                        };
                        let Some((i, p)) = panels.get(k) else { break };
                        let r = Prep::new(p, cal).and_then(|prep| prep.pair());
                        results.lock().expect("results")[*i] = Some(r);
                    }
                });
            }
        });
        let parts = cal.parts(&[Section::ModulationGenerator], &Panel::default())?;
        let value = |name: &str| -> Result<f64, String> {
            parts
                .iter()
                .find(|p| p.refdes == name)
                .and_then(|p| match p.kind {
                    ms20_circuit::part::Kind::R(v) | ms20_circuit::part::Kind::C(v) => Some(v),
                    _ => None,
                })
                .ok_or_else(|| format!("missing {name}"))
        };
        let card = md::J2SK30AO;
        let ohmic = card.ohmic().map_or(0.0, |o| o.rd + o.rs);
        let chain = Chain {
            r147: value("R147")?,
            r25: mg_prep::pot(&parts, "VR25")?.0,
            r148: value("R148")?,
            r154: value("R154")?,
            r26: mg_prep::pot(&parts, "VR26")?.0,
            c: value("C22")? * (1.0 + 1.0 / md::OATL081.a0),
            // Its channel in the linear region with the gate forward by half a volt.
            ron: 1.0 / (2.0 * card.beta * (0.5 - card.vto)) + ohmic,
        };
        let states: Vec<[mg_prep::State; 2]> = results
            .into_inner()
            .map_err(|_| "MG results poisoned")?
            .into_iter()
            .map(|r| r.unwrap_or_else(|| Err("an MG grid point was not prepared".into())))
            .collect::<Result<_, _>>()?;
        // The squares' nominal levels: the middle grid point's.
        let mid = &states[5 * SHAPES.len() + 10];
        let q = [mid[0].levels[0], mid[1].levels[0]];
        let mut nodes = Vec::with_capacity(states.len());
        for (k, pair) in states.into_iter().enumerate() {
            let (r, s) = (rates[k / SHAPES.len()], SHAPES[k % SHAPES.len()]);
            let slopes = [pair[0].s0, pair[1].s0];
            let node = |st: &mg_prep::State, i: usize| -> Node {
                let high = i == 0;
                let (lin, voc) = chain.line(r, s, high, q[i]);
                let scale = slopes[0].abs() + slopes[1].abs();
                Node {
                    vx: voc * (st.s0 / lin - 1.0),
                    s1: st.s1,
                    levels: st.levels,
                    level_slopes: st.level_slopes,
                    start: st.start,
                    branch: st.branch,
                    offset_n: st.offset / scale,
                    residual_n: st.residual.iter().map(|v| v / scale).collect(),
                    transition: st.transition.clone(),
                }
            };
            nodes.push([node(&pair[0], 0), node(&pair[1], 1)]);
        }
        Ok(Self {
            rates,
            nodes,
            chain,
            q,
            seconds: t0.elapsed().as_secs_f64(),
            threads,
        })
    }

    /// The four grid points around (`rate`, `shape`) with their bilinear weights.
    fn corners(&self, rate: f64, shape: f64) -> [(usize, f64); 4] {
        let find = |axis: &[f64], x: f64| {
            let i = axis.partition_point(|a| *a <= x).clamp(1, axis.len() - 1);
            let f = ((x - axis[i - 1]) / (axis[i] - axis[i - 1])).clamp(0.0, 1.0);
            (i - 1, f)
        };
        let (ir, fr) = find(&self.rates, rate);
        let (is, fs) = find(&SHAPES, shape);
        let n = SHAPES.len();
        [
            (ir * n + is, (1.0 - fr) * (1.0 - fs)),
            (ir * n + is + 1, (1.0 - fr) * fs),
            ((ir + 1) * n + is, fr * (1.0 - fs)),
            ((ir + 1) * n + is + 1, fr * fs),
        ]
    }
}

/// One sample's outputs, each node with nothing connected: the triangle (IC14's output, and
/// `mg_triangle` behind R144), the square (IC15.a), its inverse (IC15.b) and the pulse
/// (`mg_pulse`), V.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Output {
    pub triangle: f64,
    pub square: f64,
    pub inverted: f64,
    pub pulse: f64,
}

/// Work and caps (required zero).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counters {
    pub events: u64,
    pub capped: u64,
}

/// One state's values at the present panel.
#[derive(Debug, Clone, Copy, Default)]
struct Here {
    s0: f64,
    s1: f64,
    /// `expm1(s1 h) / s1` for a whole sample.
    phi: f64,
    start: f64,
    levels: [f64; 3],
    level_slopes: [f64; 3],
    offset: f64,
    scale: f64,
}

#[derive(Debug, Clone)]
pub struct Mg {
    grid: Arc<Grid>,
    h: f64,
    corners: [(usize, f64); 4],
    here: [Here; 2],
    /// State: the square high (the triangle falling), the ramp's line, and the time since the
    /// last transition started (beyond `T_POST`: none).
    high: bool,
    line: f64,
    tau: f64,
    /// The state the present transition left.
    from: usize,
    pub time: f64,
    pub counters: Counters,
    pub events: Option<Vec<(f64, bool)>>,
}

/// The source resistance behind `mg_triangle` (R144; IC14's output is the integrator's), ohm.
pub const TRIANGLE_SOURCE: f64 = 1000.0;

impl Mg {
    /// The MG at the electrical `panel` in `cal` at `rate` Hz, at the middle of a rising ramp.
    pub fn new(panel: &Panel, cal: &Calibration, rate: f64) -> Result<Self, String> {
        if !rate.is_finite() || rate < 1000.0 {
            return Err("invalid rate".into());
        }
        let grid = Grid::shared(cal)?;
        let mut m = Self {
            grid,
            h: 1.0 / rate,
            corners: [(0, 0.0); 4],
            here: [Here::default(); 2],
            high: false,
            line: 0.0,
            tau: f64::INFINITY,
            from: 0,
            time: 0.0,
            counters: Counters::default(),
            events: None,
        };
        m.set_panel(panel)?;
        Ok(m)
    }

    /// The prepared grid (its preparation time and threads).
    pub fn grid(&self) -> &Grid {
        &self.grid
    }

    /// Records the transitions' starts (time, the new state high) from now on.
    pub fn record_events(&mut self) {
        self.events = Some(Vec::new());
    }

    /// Applies an electrical panel's FREQUENCY and WAVEFORM (no allocation).
    pub fn set_panel(&mut self, panel: &Panel) -> Result<(), String> {
        let (rate, shape) = (panel.mg_rate, panel.mg_shape);
        if !rate.is_finite()
            || !shape.is_finite()
            || !(0.0..=1.0).contains(&rate)
            || !(0.0..=1.0).contains(&shape)
        {
            return Err("an MG control outside 0 to 1".into());
        }
        let g = &self.grid;
        self.corners = g.corners(rate, shape);
        let c = self.corners;
        let mix = |f: &dyn Fn(&Node) -> f64, i: usize| -> f64 {
            c.iter().map(|&(k, w)| w * f(&g.nodes[k][i])).sum()
        };
        let mut s0 = [0.0; 2];
        for (i, s) in s0.iter_mut().enumerate() {
            let (lin, voc) = g.chain.line(rate, shape, i == 0, g.q[i]);
            let vx = mix(&|n| n.vx, i);
            *s = lin * (1.0 + vx / voc);
        }
        let scale = s0[0].abs() + s0[1].abs();
        for (i, &s0) in s0.iter().enumerate() {
            let s1 = mix(&|n| n.s1, i);
            self.here[i] = Here {
                s0,
                s1,
                phi: if (s1 * self.h).abs() > 1e-12 {
                    libm::expm1(s1 * self.h) / s1
                } else {
                    self.h
                },
                start: mix(&|n| n.start, i),
                levels: std::array::from_fn(|j| mix(&|n| n.levels[j], i)),
                level_slopes: std::array::from_fn(|j| mix(&|n| n.level_slopes[j], i)),
                offset: mix(&|n| n.offset_n, i) * scale,
                scale,
            };
        }
        Ok(())
    }

    /// The ramp's line after `t` s from `line` in state `i`.
    #[inline]
    fn ramp(&self, i: usize, line: f64, t: f64) -> f64 {
        let h = &self.here[i];
        let phi = if t == self.h {
            h.phi
        } else if (h.s1 * t).abs() > 1e-12 {
            libm::expm1(h.s1 * t) / h.s1
        } else {
            t
        };
        line + (h.s0 + h.s1 * line) * phi
    }

    /// When the line in state `i` reaches `to` from `line`, if it does within `t` s.
    fn reach(&self, i: usize, line: f64, to: f64, t: f64) -> Option<f64> {
        let h = &self.here[i];
        let rate = h.s0 + h.s1 * line;
        let d = to - line;
        if d * rate <= 0.0 {
            // Already there or past it (after a panel change).
            return Some(0.0);
        }
        let x = h.s1 * d / rate;
        let at = if x.abs() > 1e-12 {
            if x <= -1.0 {
                return None;
            }
            libm::log1p(x) / h.s1
        } else {
            d / rate
        };
        (at <= t).then_some(at.max(0.0))
    }

    /// A transition table's value at τ, bilinear across the corners: `f` picks the value.
    fn table(&self, i: usize, tau: f64, f: impl Fn(&Node, usize) -> f64) -> f64 {
        let x = if tau < mg_prep::FINE * mg_prep::FINE_POINTS as f64 {
            tau / mg_prep::FINE
        } else {
            mg_prep::FINE_POINTS as f64
                + (tau - mg_prep::FINE * mg_prep::FINE_POINTS as f64) / mg_prep::COARSE
        };
        let k = (x as usize).min(POINTS - 2);
        let fr = (x - k as f64).clamp(0.0, 1.0);
        self.corners
            .iter()
            .map(|&(n, w)| {
                let node = &self.grid.nodes[n][i];
                w * (f(node, k) * (1.0 - fr) + f(node, k + 1) * fr)
            })
            .sum()
    }

    /// One sample.
    pub fn step(&mut self) -> Output {
        let h = self.h;
        self.advance(h)
    }

    /// Advances `t` s (at most a millisecond) and returns the outputs at the end.
    pub fn advance(&mut self, t: f64) -> Output {
        let t = t.clamp(0.0, 1e-3);
        let mut left = t;
        // At most a few transitions within a step (two at the fastest sawtooth's 0.5 ms edge).
        for _ in 0..4 {
            let i = if self.high { 0 } else { 1 };
            // A transition starts where the ramp reaches its start; none while one is young
            // (the prepared transition carries the switch itself).
            let ready = self.tau >= 0.5 * T_POST;
            let at = if ready {
                self.reach(i, self.line, self.here[i].start, left)
            } else {
                None
            };
            match at {
                Some(at) => {
                    let start = self.here[i].start;
                    let offset = self.here[i].offset;
                    self.high = !self.high;
                    self.counters.events += 1;
                    let now = self.time + (t - left) + at;
                    if let Some(e) = self.events.as_mut() {
                        e.push((now, self.high));
                    }
                    // The transition's data belong to the state it leaves.
                    self.line = start + offset;
                    self.tau = 0.0;
                    self.from = i;
                    left -= at;
                }
                None => break,
            }
        }
        let i = if self.high { 0 } else { 1 };
        self.line = self.ramp(i, self.line, left);
        self.tau += left;
        self.time += t;
        self.output()
    }

    /// The outputs now.
    pub fn output(&self) -> Output {
        let i = if self.high { 0 } else { 1 };
        if self.tau < T_POST {
            let from = self.from;
            let scale = self.here[from].scale;
            let tri = self.line + scale * self.table(from, self.tau, |n, k| n.residual_n[k]);
            let lv: [f64; 3] =
                std::array::from_fn(|j| self.table(from, self.tau, |n, k| n.transition[k][j]));
            return Output {
                triangle: tri,
                square: lv[0],
                inverted: lv[1],
                pulse: lv[2],
            };
        }
        let here = &self.here[i];
        // Within the branch table's span of the start, its levels; else the straight line.
        let dir = if self.high { -1.0 } else { 1.0 };
        let before = (here.start - self.line) * dir;
        let lv: [f64; 3] = if (0.0..BRANCH_SPAN).contains(&before) {
            let x = mg_prep::branch_point(before);
            let k = (x as usize).min(BRANCH - 2);
            let fr = x - k as f64;
            std::array::from_fn(|j| {
                self.corners
                    .iter()
                    .map(|&(n, w)| {
                        let b = &self.grid.nodes[n][i].branch;
                        w * (b[k][j] * (1.0 - fr) + b[k + 1][j] * fr)
                    })
                    .sum()
            })
        } else {
            std::array::from_fn(|j| here.levels[j] + here.level_slopes[j] * self.line)
        };
        Output {
            triangle: self.line,
            square: lv[0],
            inverted: lv[1],
            pulse: lv[2],
        }
    }
}
