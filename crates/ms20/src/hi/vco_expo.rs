//! A VCO's exponential converter (VCO 1: the range ladder, IC3 with its null, the matched pair Q6,
//! D5, R28, VR1's pitch trim and the small reference; VCO 2 the same with IC7, Q7 and PITCH's R55)
//! with its cascode (Q5 or Q8 and R15 or R59), solved at DC as the lab's netlist has it: the
//! current the cascode draws from the ramp at given CV, `exp_control` and ramp voltages.
//!
//! The network is the section's parts reached from the converter's sum node without crossing a
//! rail, ground, the CV input, `exp_control` or the ramp (held). Devices, terminal resistances,
//! junction limiting and the op-amps' DC macromodels as `vco_prep::Net` evaluates them.

use super::vco_prep::Net;
use ms20_circuit::{
    Panel, Trims,
    circuit::{self, Build},
    part::{Kind, Part, Section},
};

/// The converter's parts: those reached from `{id}_sum`, not through a held node.
pub fn parts(
    section: Section,
    panel: &Panel,
    trims: &Trims,
    build: Build,
) -> Result<Vec<Part>, String> {
    let id = match section {
        Section::Vco1 | Section::Vco2 => section.id(),
        _ => return Err("a converter is VCO 1's or VCO 2's".into()),
    };
    let all = circuit::section_with(section, panel, trims, build)?;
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

/// The converter at one panel and trims.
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
    pub fn new(
        section: Section,
        panel: &Panel,
        trims: &Trims,
        build: Build,
    ) -> Result<Self, String> {
        let parts = parts(section, panel, trims, build)?;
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
