//! A VCO's exponential converter (VCO 1: the range ladder, IC3 with its null, the matched pair Q6,
//! D5, R28, VR1's pitch trim and the small reference; VCO 2 the same with IC7, Q7 and PITCH's R55)
//! with its cascode (Q5 or Q8 and R15 or R59), solved at DC as the lab's netlist has it: the
//! current the cascode draws from the ramp at given CV, `exp_control` and ramp voltages.
//!
//! The network is the section's parts reached from the converter's sum node without crossing a
//! rail, ground, the CV input, `exp_control` or the ramp (held). Devices, terminal resistances,
//! junction limiting and the op-amps' DC macromodels as `vco_prep::Net` evaluates them.

use super::vco_prep::Net;
use crate::calibration::Calibration;
use ms20_circuit::{
    Panel, circuit,
    part::{Kind, Part, Section},
};
use std::sync::{Arc, Mutex, OnceLock};

/// The converter's parts: those reached from `{id}_sum`, not through a held node.
pub fn parts(section: Section, panel: &Panel, cal: &Calibration) -> Result<Vec<Part>, String> {
    let id = match section {
        Section::Vco1 | Section::Vco2 => section.id(),
        _ => return Err("a converter is VCO 1's or VCO 2's".into()),
    };
    let all = circuit::section_with(section, panel, &cal.trims, cal.build)?;
    let held: Vec<String> = ["0", "vp", "vn", "raw", "exp_control"]
        .iter()
        .map(|s| s.to_string())
        .chain([format!("{id}_cv"), format!("{id}_ramp")])
        .collect();
    let mut seen = vec![format!("{id}_sum")];
    let mut chosen = vec![false; all.len()];
    loop {
        let mut grew = false;
        for (k, p) in all.iter().enumerate() {
            if chosen[k] || matches!(p.kind, Kind::Boundary { .. }) {
                continue;
            }
            if p.nodes.iter().any(|n| seen.contains(n)) {
                chosen[k] = true;
                grew = true;
                for n in &p.nodes {
                    if !held.contains(n) && !seen.contains(n) {
                        seen.push(n.clone());
                    }
                }
            }
        }
        if !grew {
            break;
        }
    }
    Ok(all
        .into_iter()
        .zip(chosen)
        .filter_map(|(p, c)| c.then_some(p))
        .collect())
}

/// The converter at one panel and calibration.
#[derive(Debug, Clone)]
pub struct Converter {
    net: Net,
    cv: usize,
    exp: usize,
    ramp: usize,
    drain: usize,
    drain_r: f64,
    last: Vec<f64>,
}

impl Converter {
    pub fn new(section: Section, panel: &Panel, cal: &Calibration) -> Result<Self, String> {
        let parts = parts(section, panel, cal)?;
        let id = section.id();
        let drain_r = parts
            .iter()
            .find(|p| {
                matches!(p.kind, Kind::R(_))
                    && p.nodes.contains(&format!("{id}_ramp"))
                    && p.nodes.contains(&format!("{id}_sink_drain"))
            })
            .and_then(|p| match p.kind {
                Kind::R(r) => Some(r),
                _ => None,
            })
            .ok_or("missing the cascode's drain resistor")?;
        let mut net = Net::of_parts(section, &parts)?;
        let idx = |name: &str| {
            net.index(name)
                .ok_or_else(|| format!("missing node {name}"))
        };
        let (cv, exp, ramp, drain) = (
            idx(&format!("{id}_cv"))?,
            idx("exp_control")?,
            idx(&format!("{id}_ramp"))?,
            idx(&format!("{id}_sink_drain"))?,
        );
        for (name, v) in [
            (format!("{id}_cv"), 0.0),
            ("exp_control".into(), 0.0),
            (format!("{id}_ramp"), 10.5),
        ] {
            net.fix(&name, v)?;
        }
        let last = vec![f64::NAN; net.nodes()];
        Ok(Self {
            net,
            cv,
            exp,
            ramp,
            drain,
            drain_r,
            last,
        })
    }

    /// The current the cascode draws from the ramp, A, at the CV, `exp_control` and ramp
    /// voltages; the last solution is the next start.
    pub fn current(&mut self, cv: f64, exp: f64, ramp: f64) -> Result<f64, String> {
        if ![cv, exp, ramp].iter().all(|v| v.is_finite()) {
            return Err("non-finite converter input".into());
        }
        let mut net = self.net.clone();
        for (k, v) in [(self.cv, cv), (self.exp, exp), (self.ramp, ramp)] {
            let name = net.name(k).to_string();
            net.fix(&name, v)?;
        }
        let x = net.dc(&self.last)?;
        let i = (x[self.ramp] - x[self.drain]) / self.drain_r;
        self.last = x;
        Ok(i)
    }

    /// The last solution's voltage at `name`.
    pub fn voltage(&self, name: &str) -> Option<f64> {
        self.net.index(name).map(|k| self.last[k])
    }
}

/// The converter's grid: the CV, V, and `exp_control` (the pair's base difference), V.
pub const CV_GRID: (f64, f64, usize) = (0.25, 0.25, 42);
pub const EXP_GRID: (f64, f64, usize) = (-0.28, 0.005, 113);

/// The converter in real time: its current as the input current's exact linear law in the CV
/// (the ladder into the summing node, the small reference, at the offline solve's summing-node
/// voltage) times `exp(g)`, `g` tabulated over [`CV_GRID`] by [`EXP_GRID`] from the offline DC
/// solve and interpolated bicubically (Catmull-Rom). PITCH and the pitch trim reach the pair's
/// other base through a fixed divider: they enter as a shift of `exp_control` ([`Table::shift`]),
/// so moving them rebuilds nothing.
#[derive(Debug, Clone)]
pub struct Table {
    /// The linear law: (cv - v0) / r; the summing node's voltage.
    v0: f64,
    r: f64,
    v_sum: f64,
    g: Vec<f64>,
    /// The pitch control's open-circuit voltage at the table's panel, V.
    pitch0: f64,
}

/// The pitch control's open-circuit voltage (the pair's second base without its current): the
/// trim's and PITCH's divider alone, solved as a linear network.
pub fn pitch_control(section: Section, panel: &Panel, cal: &Calibration) -> Result<f64, String> {
    let id = section.id();
    let node = format!("{id}_pitch_control");
    let all = parts(section, panel, cal)?;
    // The divider's parts: those reached from the pitch control through resistors and tracks.
    let mut seen = vec![node.clone()];
    let mut chosen: Vec<Part> = Vec::new();
    loop {
        let mut grew = false;
        for p in &all {
            let resistive = matches!(p.kind, Kind::R(_) | Kind::Trim { .. } | Kind::Pot { .. });
            if resistive
                && !chosen.iter().any(|c| c.refdes == p.refdes)
                && p.nodes.iter().any(|n| seen.contains(n))
            {
                chosen.push(p.clone());
                grew = true;
                for n in &p.nodes {
                    if !["0", "vp", "vn"].contains(&n.as_str()) && !seen.contains(n) {
                        seen.push(n.clone());
                    }
                }
            }
        }
        if !grew {
            break;
        }
    }
    let net = Net::of_parts(section, &chosen)?;
    let x = net.dc(&[])?;
    net.index(&node)
        .map(|k| x[k])
        .ok_or_else(|| format!("missing {node}"))
}

type TableCache = Mutex<Vec<((Section, usize, Calibration), Arc<Table>)>>;

/// Cached Catmull-Rom cubic coefficients `[c0, c1, c2, c3]` in `ty` for [`Table::current_cached`]
/// when `(cv, ky)` is steady.
#[derive(Debug, Clone, Copy)]
pub(crate) struct CurrentCache {
    cv: f64,
    ky: usize,
    coeffs: [f64; 4],
    in_scale: f64,
    ln_in_scale: f64,
    table_ptr: usize,
}

impl Default for CurrentCache {
    fn default() -> Self {
        Self {
            cv: f64::NAN,
            ky: usize::MAX,
            coeffs: [0.0; 4],
            in_scale: 0.0,
            ln_in_scale: f64::NEG_INFINITY,
            table_ptr: 0,
        }
    }
}

impl Table {
    /// Builds the table at `panel`'s scale in `cal` (a few hundred DC solves, off the audio
    /// thread).
    pub fn new(section: Section, panel: &Panel, cal: &Calibration) -> Result<Self, String> {
        let mut c = Converter::new(section, panel, cal)?;
        let id = section.id();
        let ps = parts(section, panel, cal)?;
        // The ladder's resistance from the CV to the sum (its range contact shorts the rest), by a
        // DC solve of the ladder alone with the CV at 1 V and the sum at 0.
        let (cv_node, sum_node) = (format!("{id}_cv"), format!("{id}_sum"));
        let in_ladder =
            |n: &String| *n == cv_node || *n == sum_node || n.starts_with(&format!("{id}_ladder"));
        let ladder_parts: Vec<Part> = ps
            .iter()
            .filter(|p| {
                matches!(p.kind, Kind::R(_) | Kind::Link(_)) && p.nodes.iter().all(in_ladder)
            })
            .cloned()
            .collect();
        let first = ladder_parts
            .iter()
            .find(|p| p.nodes.contains(&cv_node))
            .ok_or("no ladder from the CV")?;
        let (first_r, first_far) = match first.kind {
            Kind::R(v) | Kind::Link(v) => (
                v,
                first
                    .nodes
                    .iter()
                    .find(|n| **n != cv_node)
                    .cloned()
                    .ok_or("ladder")?,
            ),
            _ => return Err("ladder".into()),
        };
        let mut lnet = Net::of_parts(section, &ladder_parts)?;
        lnet.fix(&cv_node, 1.0)?;
        lnet.fix(&sum_node, 0.0)?;
        let lx = lnet.dc(&[])?;
        let far = lnet.index(&first_far).ok_or("ladder node")?;
        let ladder = first_r / (1.0 - lx[far]);
        // The linear law's zero: the summing node's voltage, less what the small reference adds
        // and the op-amp's input bias takes, through the ladder.
        c.current(4.0, 0.0, 10.5)?;
        let v_sum = c.voltage(&sum_node).ok_or("missing sum")?;
        let reference = format!("{id}_small_reference");
        let v_ref = c.voltage(&reference).ok_or("missing the small reference")?;
        let r_ref = ps
            .iter()
            .find_map(|p| match p.kind {
                Kind::R(v) if p.nodes.contains(&reference) && p.nodes.contains(&sum_node) => {
                    Some(v)
                }
                _ => None,
            })
            .ok_or("missing the small reference's resistor")?;
        let ib = ms20_circuit::devices::TL081_NULL.opamp.ib;
        let v0 = v_sum - ladder * ((v_ref - v_sum) / r_ref - ib);
        let mut g = vec![0.0; CV_GRID.2 * EXP_GRID.2];
        for j in 0..EXP_GRID.2 {
            let exp = EXP_GRID.0 + j as f64 * EXP_GRID.1;
            for k in 0..CV_GRID.2 {
                let cv = CV_GRID.0 + k as f64 * CV_GRID.1;
                let i = c.current(cv, exp, 10.5)?;
                let lin = (cv - v0) / ladder;
                if !(i > 0.0 && lin > 0.0) {
                    return Err(format!("no converter current at {cv} V, {exp} V"));
                }
                g[j * CV_GRID.2 + k] = libm::log(i / lin);
            }
        }
        Ok(Self {
            v0,
            r: ladder,
            v_sum,
            g,
            pitch0: pitch_control(section, panel, cal)?,
        })
    }

    fn shared_cache() -> &'static TableCache {
        static TABLES: OnceLock<TableCache> = OnceLock::new();
        TABLES.get_or_init(|| Mutex::new(Vec::new()))
    }

    /// Installs a precomputed exponential-converter table into the process-wide cache.
    pub(super) fn install_shared(
        section: Section,
        range: usize,
        cal: &Calibration,
        t: Arc<Self>,
    ) -> Result<(), String> {
        let mut tables = Self::shared_cache()
            .lock()
            .map_err(|_| "expo tables poisoned")?;
        let key = (section, range, *cal);
        if let Some(entry) = tables.iter_mut().find(|(k, _)| *k == key) {
            entry.1 = t;
        } else {
            tables.push((key, t));
        }
        Ok(())
    }

    pub(super) fn encode(&self, out: &mut Vec<u8>) {
        use super::precomputed as pc;
        pc::put_f64(out, self.v0);
        pc::put_f64(out, self.r);
        pc::put_f64(out, self.v_sum);
        pc::put_f64(out, self.pitch0);
        pc::put_f64_slice(out, &self.g);
    }

    pub(super) fn decode(cur: &mut &[u8]) -> Result<Self, String> {
        use super::precomputed as pc;
        Ok(Self {
            v0: pc::get_f64(cur)?,
            r: pc::get_f64(cur)?,
            v_sum: pc::get_f64(cur)?,
            pitch0: pc::get_f64(cur)?,
            g: pc::get_f64_vec(cur)?,
        })
    }

    /// Shared cached table for `section` at `range` (1, 2, 4 or 8) and `cal`.
    pub fn shared(section: Section, range: usize, cal: &Calibration) -> Result<Arc<Self>, String> {
        if ![1, 2, 4, 8].contains(&range) {
            return Err(format!("invalid VCO range {range}"));
        }
        let mut tables = Self::shared_cache()
            .lock()
            .map_err(|_| "expo tables poisoned")?;
        let key = (section, range, *cal);
        if let Some((_, t)) = tables.iter().find(|(k, _)| *k == key) {
            return Ok(t.clone());
        }
        let mut panel = Panel::default();
        match section {
            Section::Vco1 => panel.range_one = range,
            Section::Vco2 => panel.range_two = range,
            _ => return Err("a converter is VCO 1's or VCO 2's".into()),
        }
        let t = Arc::new(Self::new(section, &panel, cal)?);
        tables.push((key, t.clone()));
        Ok(t)
    }

    /// The pitch control's open-circuit voltage when the table was built, V.
    pub fn pitch0(&self) -> f64 {
        self.pitch0
    }

    /// The ladder's load on the CV, `(cv - v_sum) / r`: (v_sum, r).
    pub fn ladder(&self) -> (f64, f64) {
        (self.v_sum, self.r)
    }

    /// The converter's input current (its first transistor's collector current) at `cv`, A.
    pub fn input(&self, cv: f64) -> f64 {
        (cv.max(CV_GRID.0) - self.v0) / self.r
    }

    /// The `exp_control` shift that PITCH and the trims at `panel` make against the table's.
    pub fn shift(&self, section: Section, panel: &Panel, cal: &Calibration) -> Result<f64, String> {
        Ok(self.pitch0 - pitch_control(section, panel, cal)?)
    }

    /// Like [`Table::current`], caching the four `cv`-interpolated rows for `(cv, ky)` so held
    /// notes under live MG/EG modulation evaluate a single 1D Catmull-Rom instead of five, and
    /// returning `(current, ln(current))` so `CoreMap::at_ln` skips a redundant `ln()`.
    #[inline]
    pub(crate) fn current_cached(&self, cv: f64, exp: f64, cache: &mut CurrentCache) -> (f64, f64) {
        let fy = ((exp - EXP_GRID.0) / EXP_GRID.1).clamp(0.0, (EXP_GRID.2 - 1) as f64);
        let ky = (fy as usize).min(EXP_GRID.2 - 2);
        let ty = fy - ky as f64;
        let ptr = self.g.as_ptr() as usize;
        if cache.cv != cv || cache.ky != ky || cache.table_ptr != ptr {
            let fx = ((cv - CV_GRID.0) / CV_GRID.1).clamp(0.0, (CV_GRID.2 - 1) as f64);
            let kx = (fx as usize).min(CV_GRID.2 - 2);
            let tx = fx - kx as f64;
            let [a, b, c, d] = if kx >= 1 && kx + 2 < CV_GRID.2 && ky >= 1 && ky + 2 < EXP_GRID.2 {
                let stride = CV_GRID.2;
                let base = (ky - 1) * stride + (kx - 1);
                let tbl = &self.g;
                [
                    super::vco_core::catmull_rom(
                        tbl[base],
                        tbl[base + 1],
                        tbl[base + 2],
                        tbl[base + 3],
                        tx,
                    ),
                    super::vco_core::catmull_rom(
                        tbl[base + stride],
                        tbl[base + stride + 1],
                        tbl[base + stride + 2],
                        tbl[base + stride + 3],
                        tx,
                    ),
                    super::vco_core::catmull_rom(
                        tbl[base + 2 * stride],
                        tbl[base + 2 * stride + 1],
                        tbl[base + 2 * stride + 2],
                        tbl[base + 2 * stride + 3],
                        tx,
                    ),
                    super::vco_core::catmull_rom(
                        tbl[base + 3 * stride],
                        tbl[base + 3 * stride + 1],
                        tbl[base + 3 * stride + 2],
                        tbl[base + 3 * stride + 3],
                        tx,
                    ),
                ]
            } else {
                let at = |x: isize, y: isize| {
                    let x = (kx as isize + x).clamp(0, CV_GRID.2 as isize - 1) as usize;
                    let y = (ky as isize + y).clamp(0, EXP_GRID.2 as isize - 1) as usize;
                    self.g[y * CV_GRID.2 + x]
                };
                let row = |y: isize| {
                    super::vco_core::catmull_rom(at(-1, y), at(0, y), at(1, y), at(2, y), tx)
                };
                [row(-1), row(0), row(1), row(2)]
            };
            cache.coeffs = [
                b,
                0.5 * (c - a),
                0.5 * (2.0 * a - 5.0 * b + 4.0 * c - d),
                0.5 * (3.0 * (b - c) + d - a),
            ];
            cache.cv = cv;
            cache.ky = ky;
            let in_scale = (cv.max(CV_GRID.0) - self.v0) / self.r;
            cache.in_scale = in_scale;
            cache.ln_in_scale = in_scale.ln();
            cache.table_ptr = ptr;
        }
        let c = cache.coeffs;
        let g = super::rev1::fma(
            ty,
            super::rev1::fma(ty, super::rev1::fma(ty, c[3], c[2]), c[1]),
            c[0],
        );
        (cache.in_scale * g.exp(), cache.ln_in_scale + g)
    }

    /// The current, A, at `cv` and an effective `exp` (`exp_control` plus [`Table::shift`]);
    /// held at the grid's edges.
    #[inline]
    pub fn current(&self, cv: f64, exp: f64) -> f64 {
        let fx = ((cv - CV_GRID.0) / CV_GRID.1).clamp(0.0, (CV_GRID.2 - 1) as f64);
        let fy = ((exp - EXP_GRID.0) / EXP_GRID.1).clamp(0.0, (EXP_GRID.2 - 1) as f64);
        let (kx, ky) = (
            (fx as usize).min(CV_GRID.2 - 2),
            (fy as usize).min(EXP_GRID.2 - 2),
        );
        let (tx, ty) = (fx - kx as f64, fy - ky as f64);
        let g = if kx >= 1 && kx + 2 < CV_GRID.2 && ky >= 1 && ky + 2 < EXP_GRID.2 {
            let stride = CV_GRID.2;
            let base = (ky - 1) * stride + (kx - 1);
            let tbl = &self.g;
            let r0 = super::vco_core::catmull_rom(
                tbl[base],
                tbl[base + 1],
                tbl[base + 2],
                tbl[base + 3],
                tx,
            );
            let b1 = base + stride;
            let r1 = super::vco_core::catmull_rom(
                tbl[b1],
                tbl[b1 + 1],
                tbl[b1 + 2],
                tbl[b1 + 3],
                tx,
            );
            let b2 = b1 + stride;
            let r2 = super::vco_core::catmull_rom(
                tbl[b2],
                tbl[b2 + 1],
                tbl[b2 + 2],
                tbl[b2 + 3],
                tx,
            );
            let b3 = b2 + stride;
            let r3 = super::vco_core::catmull_rom(
                tbl[b3],
                tbl[b3 + 1],
                tbl[b3 + 2],
                tbl[b3 + 3],
                tx,
            );
            super::vco_core::catmull_rom(r0, r1, r2, r3, ty)
        } else {
            let at = |x: isize, y: isize| {
                let x = (kx as isize + x).clamp(0, CV_GRID.2 as isize - 1) as usize;
                let y = (ky as isize + y).clamp(0, EXP_GRID.2 as isize - 1) as usize;
                self.g[y * CV_GRID.2 + x]
            };
            let row =
                |y: isize| super::vco_core::catmull_rom(at(-1, y), at(0, y), at(1, y), at(2, y), tx);
            super::vco_core::catmull_rom(row(-1), row(0), row(1), row(2), ty)
        };
        (cv.max(CV_GRID.0) - self.v0) / self.r * g.exp()
    }
}
