//! Cost-first VCO reset precursor. This is not a complete oscillator or an accepted HI path.
//!
//! Q2/Q3/Q4/D4 (VCO 2: Q11/Q10/Q9/D7), the half-rail divider, timing capacitor and
//! declared ESR retain their typed values, terminal resistances, Gummel-Poon currents,
//! depletion and transit charges. The sink current is a free boundary input; the converter,
//! cascode, Q1/Q12 buffer and its gate charge, shapers and keyboard are absent. This isolates
//! the regenerative loop before committing the pitch path to a numerical method.
//!
//! Linear nodes are eliminated by the existing HI linear reduction; the existing seven-control
//! Newton block advances its charges with the trapezoidal rule. No shared-kit code is copied.
//! Preparation and the operating point are off the audio thread. Stepping allocates nothing
//! on success and returns an error on any counted cap or non-finite state.

use super::{
    lin::{Lin, Reduced},
    rev1::{Block, Counters, Devices, Linear, Options, solve_dense},
};
use crate::adapt;
use crate::calibration::Calibration;
use ms20_circuit::{
    Panel, circuit, devices as md,
    part::{Kind, Part, Section},
};
use plugin_kit_circuit::dev::{BjtP, DiodeP};

const PORTS: usize = 7;
const DC_CAP: usize = 256;
// A cancelling linear/nonlinear split, not a component or a shunt to ground. With all
// junction currents removed, the reset's linear network has floating islands. These
// conductances join those islands; their exact opposite is included in each device law.
const SPLIT_G: f64 = 1e-4;

/// The typed subset. Everything else is outside this precursor's boundary.
pub fn parts(section: Section, cal: &Calibration) -> Result<Vec<Part>, String> {
    let names: &[&str] = match section {
        Section::Vco1 => &[
            "Q2",
            "Q3",
            "Q4",
            "D4",
            "R17",
            "R16",
            "C2",
            "TIMING_ESR_ASSUMED",
        ],
        Section::Vco2 => &[
            "Q11",
            "Q10",
            "Q9",
            "D7",
            "R57",
            "R58",
            "C11",
            "TIMING_ESR_ASSUMED",
        ],
        _ => return Err("reset precursor requires VCO 1 or VCO 2".into()),
    };
    let all = circuit::section_with(section, &Panel::default(), &cal.trims, cal.build)?;
    names
        .iter()
        .map(|name| {
            all.iter()
                .find(|p| p.refdes == *name)
                .cloned()
                .ok_or_else(|| format!("missing {} {name}", section.id()))
        })
        .collect()
}

#[derive(Debug, Clone)]
struct ResetDevices {
    transistors: [BjtP; 3],
    diode: DiodeP,
    c: f64,
    history: [f64; PORTS],
    previous_history: [f64; PORTS],
    charge: [f64; PORTS],
    dq: [[f64; PORTS]; PORTS],
    junction_limits: [(f64, f64); PORTS],
}

impl Devices<PORTS> for ResetDevices {
    const BLOCKS: &'static [(usize, usize)] = &[(0, 2), (2, 2), (4, 2), (6, 1)];

    fn eval(&mut self, p: &[f64; PORTS], y: &mut [f64; PORTS], f: &mut [[f64; PORTS]; PORTS]) {
        for (k, m) in self.transistors.iter().enumerate() {
            let at = 2 * k;
            let (mut o, mut j) = ([0.0; 4], [0.0; 8]);
            m.eval(&p[at..at + 2], &mut o, &mut j);
            let ibe = self.c * o[2] - self.history[at];
            let ibc = self.c * o[3] - self.history[at + 1];
            y[at] = o[0] - ibc;
            y[at + 1] = o[1] + ibe + ibc;
            f[at][at] = j[0] - self.c * j[6];
            f[at][at + 1] = j[1] - self.c * j[7];
            f[at + 1][at] = j[2] + self.c * (j[4] + j[6]);
            f[at + 1][at + 1] = j[3] + self.c * (j[5] + j[7]);
            y[at] += SPLIT_G * p[at + 1];
            y[at + 1] -= SPLIT_G * (p[at] + p[at + 1]);
            f[at][at + 1] += SPLIT_G;
            f[at + 1][at] -= SPLIT_G;
            f[at + 1][at + 1] -= SPLIT_G;
            self.charge[at] = o[2];
            self.charge[at + 1] = o[3];
            self.dq[at][at] = j[4];
            self.dq[at][at + 1] = j[5];
            self.dq[at + 1][at] = j[6];
            self.dq[at + 1][at + 1] = j[7];
        }
        let (mut o, mut j) = ([0.0; 2], [0.0; 2]);
        self.diode.eval(&p[6..], &mut o, &mut j);
        y[6] = o[0] + self.c * o[1] - self.history[6] - SPLIT_G * p[6];
        f[6][6] = j[0] + self.c * j[1] - SPLIT_G;
        self.charge[6] = o[1];
        self.dq[6][6] = j[1];
    }

    fn commit(&mut self, dp: &[f64; PORTS]) {
        self.previous_history = self.history;
        for (i, h) in self.history.iter_mut().enumerate() {
            let q = self.charge[i] - self.dq[i].iter().zip(dp).map(|(a, b)| a * b).sum::<f64>();
            *h = 2.0 * self.c * q - *h;
        }
    }

    fn limit(&self, old: &[f64; PORTS], new: &mut [f64; PORTS]) -> bool {
        let mut limited = false;
        for i in 0..PORTS {
            let (vt, crit) = self.junction_limits[i];
            let (v, yes) = plugin_kit_circuit::run::pnjlim(new[i], old[i], vt, crit);
            new[i] = v;
            limited |= yes;
        }
        limited
    }

    fn rest(&mut self, p: &[f64; PORTS]) {
        self.eval(p, &mut [0.0; PORTS], &mut [[0.0; PORTS]; PORTS]);
        self.history = self.charge.map(|q| self.c * q);
        self.previous_history = self.history;
    }

    fn recompanion(&mut self, c: f64) {
        for i in 0..PORTS {
            let q = (self.history[i] + self.previous_history[i]) / (2.0 * self.c);
            let current = (self.history[i] - self.previous_history[i]) / 2.0;
            self.history[i] = c * q + current;
            self.previous_history[i] = c * q - current;
        }
        self.c = c;
    }

    fn linear(&mut self, p: &[f64; PORTS]) -> Linear<PORTS> {
        let c = self.c;
        self.c = 0.0;
        let mut f = [[0.0; PORTS]; PORTS];
        self.eval(p, &mut [0.0; PORTS], &mut f);
        self.c = c;
        let mut gh = [[0.0; PORTS]; PORTS];
        for at in [0, 2, 4] {
            gh[at][at + 1] = 1.0;
            gh[at + 1][at] = -1.0;
            gh[at + 1][at + 1] = -1.0;
        }
        gh[6][6] = -1.0;
        (f, self.dq, gh)
    }
}

/// The seven-control reset loop, one timing-capacitor state and seven junction charges.
#[derive(Debug, Clone)]
pub struct Reset {
    block: Block<1, PORTS, 2, 1>,
    devices: ResetDevices,
    counters: Counters,
    rate: f64,
    initial_ramp: f64,
    dc_iterations: usize,
    coarse: Reduced,
    fine: Reduced,
    windowed: bool,
    is_fine: bool,
    fine_steps: u64,
    failed: bool,
}

impl Reset {
    pub fn new(section: Section, cal: &Calibration, rate: f64, sink: f64) -> Result<Self, String> {
        if !rate.is_finite() || !(48_000.0..=10_000_000.0).contains(&rate) {
            return Err("reset rate must be within 48 kHz to 10 MHz".into());
        }
        check_sink(sink)?;
        let typed = parts(section, cal)?;
        let mut l = Lin::new(&["sink"]);
        for (rail, volts) in circuit::RAILS {
            l.fixed(rail, volts);
        }
        let mut transistors = Vec::new();
        let mut diode = None;
        let mut junction_limits = Vec::new();
        let vt = plugin_kit_circuit::dev::vt();
        let critical =
            |vt: f64, is: f64| (vt, vt * libm::log(vt / (std::f64::consts::SQRT_2 * is)));
        for p in &typed {
            let n = &p.nodes;
            match p.kind {
                Kind::R(r) => l.r(&n[0], &n[1], r),
                Kind::C(c) => l.c(&p.refdes, &n[0], &n[1], c),
                Kind::Q(name) => {
                    let m = md::BJTS
                        .iter()
                        .copied()
                        .find(|m| m.name == name)
                        .ok_or_else(|| format!("missing transistor card {name}"))?;
                    let mut node = n.clone();
                    for (k, r) in [m.rc, m.rb, m.re].into_iter().enumerate() {
                        if r > 0.0 {
                            node[k] = format!("{}:{}:{k}", section.id(), p.refdes);
                            l.r(&n[k], &node[k], r);
                        }
                    }
                    let [c, b, e] = [&node[0], &node[1], &node[2]];
                    let sign = if m.pnp { -1.0 } else { 1.0 };
                    l.r(b, e, 1.0 / SPLIT_G);
                    l.r(b, c, 1.0 / SPLIT_G);
                    if m.pnp {
                        l.port(e, b);
                        l.port(c, b);
                    } else {
                        l.port(b, e);
                        l.port(b, c);
                    }
                    l.out(&[(c, -sign), (e, sign)]);
                    l.out(&[(b, -sign), (e, sign)]);
                    transistors.push(BjtP::new(&adapt::bjt(m)));
                    junction_limits.extend([critical(vt, m.is); 2]);
                }
                Kind::D(name) => {
                    let m = md::DIODES
                        .iter()
                        .copied()
                        .find(|m| m.name == name)
                        .ok_or_else(|| format!("missing diode card {name}"))?;
                    let anode = format!("{}:{}:anode", section.id(), p.refdes);
                    l.r(&n[0], &anode, m.rs);
                    l.r(&anode, &n[1], 1.0 / SPLIT_G);
                    l.port(&anode, &n[1]);
                    l.out(&[(&anode, -1.0), (&n[1], 1.0)]);
                    diode = Some(DiodeP::new(&adapt::diode(m), adapt::RELTOL));
                    junction_limits.push(critical(vt * m.n, m.is));
                }
                _ => return Err(format!("unexpected reset part {}", p.refdes)),
            }
        }
        let ramp = format!("{}_ramp", section.id());
        l.inj(&ramp, l.input("sink"), -1.0);
        l.read(&[(&ramp, 1.0)]);
        let mut devices = ResetDevices {
            transistors: transistors
                .try_into()
                .map_err(|_| "reset needs three transistors")?,
            diode: diode.ok_or("reset needs one diode")?,
            c: 0.0,
            history: [0.0; PORTS],
            previous_history: [0.0; PORTS],
            charge: [0.0; PORTS],
            dq: [[0.0; PORTS]; PORTS],
            junction_limits: junction_limits
                .try_into()
                .map_err(|_| "reset junction limits")?,
        };
        let dc = l.reduce(0.0)?;
        let mut p = [0.6, 0.0, 0.6, -6.0, 0.6, -6.0, 0.6];
        let u = [1.0, sink];
        let mut dc_iterations = 0;
        for iteration in 1..=DC_CAP {
            dc_iterations = iteration;
            let (mut y, mut f) = ([0.0; PORTS], [[0.0; PORTS]; PORTS]);
            devices.eval(&p, &mut y, &mut f);
            let mut residual = [0.0; PORTS];
            let mut jac = [[0.0; PORTS]; PORTS];
            for i in 0..PORTS {
                residual[i] = p[i] - dc.bp[(i, 0)] - dc.bp[(i, 1)] * sink;
                for j in 0..PORTS {
                    residual[i] -= dc.k[(i, j)] * y[j];
                    jac[i][j] = f64::from(i == j);
                    for (k, row) in f.iter().enumerate() {
                        jac[i][j] -= dc.k[(i, k)] * row[j];
                    }
                }
            }
            solve_dense(&mut jac, &mut residual);
            if residual.iter().any(|v| !v.is_finite()) {
                return Err("non-finite reset operating point".into());
            }
            let largest = residual.iter().map(|v| v.abs()).fold(0.0, f64::max);
            let scale = 1.0 / largest.max(1.0);
            for (p, d) in p.iter_mut().zip(residual) {
                *p -= scale * d;
            }
            if largest < 1e-11 {
                break;
            }
            if iteration == DC_CAP {
                return Err("reset operating point capped at 256 iterations".into());
            }
        }
        let mut y = [0.0; PORTS];
        devices.eval(&p, &mut y, &mut [[0.0; PORTS]; PORTS]);
        let nodes = l.solve_nodes(0.0, &[0.0], &u, &y)?;
        let voltage = |n: &str| -> Result<f64, String> {
            if n == "0" {
                return Ok(0.0);
            }
            if let Some((_, v)) = circuit::RAILS.iter().find(|(name, _)| *name == n) {
                return Ok(*v);
            }
            l.names
                .iter()
                .position(|name| name == n)
                .map(|i| nodes[i])
                .ok_or_else(|| format!("missing reset node {n}"))
        };
        let c = 2.0 * rate;
        let r = l.reduce(c)?;
        let mut block = Block::new(&r).with(Options {
            limit: 0.5,
            period: false,
            ..Options::DEFAULT
        });
        let mut history = [0.0; 1];
        for (i, (a, b)) in l.cap_nodes.iter().enumerate() {
            history[i] = r.gcap[i] * (voltage(a)? - voltage(b)?);
        }
        block.initialise_at_rest(history, p);
        devices.c = c;
        devices.rest(&p);
        let fine = l.reduce(c * 512.0)?;
        Ok(Self {
            block,
            devices,
            counters: Counters::default(),
            rate,
            initial_ramp: voltage(&ramp)?,
            dc_iterations,
            coarse: r,
            fine,
            windowed: false,
            is_fine: false,
            fine_steps: 0,
            failed: false,
        })
    }

    /// Advance by `1 / rate` seconds. A sink is positive out of the ramp, as in the circuit.
    pub fn step(&mut self, sink: f64) -> Result<f64, String> {
        check_sink(sink)?;
        if self.failed {
            return Err("reset model was rejected by an earlier failed step".into());
        }
        let fine = self.windowed && (self.block.p1[2] > 0.0 || self.block.p1[4] > 0.4);
        if fine != self.is_fine {
            self.block
                .retarget(if fine { &self.fine } else { &self.coarse });
            self.devices
                .recompanion(2.0 * self.rate * if fine { 512.0 } else { 1.0 });
            self.is_fine = fine;
        }
        let mut out = 0.0;
        for _ in 0..if fine { 512 } else { 1 } {
            out = self.native_step(sink)?;
            self.fine_steps += u64::from(fine);
        }
        Ok(out)
    }

    fn native_step(&mut self, sink: f64) -> Result<f64, String> {
        let before = self.counters.capped;
        let out = self
            .block
            .step(&mut self.devices, &[1.0, sink], &mut self.counters)[0];
        if self.counters.capped != before {
            self.failed = true;
            return Err(format!(
                "reset Newton cap at native step {}, ramp {out}, controls {:?}",
                self.counters.steps, self.block.p1
            ));
        }
        if !out.is_finite()
            || self
                .block
                .p1
                .iter()
                .chain(&self.block.h)
                .any(|v| !v.is_finite())
        {
            self.failed = true;
            return Err("non-finite reset state".into());
        }
        Ok(out)
    }

    pub fn counters(&self) -> Counters {
        self.counters
    }
    pub fn initial_ramp(&self) -> f64 {
        self.initial_ramp
    }
    pub fn dc_iterations(&self) -> usize {
        self.dc_iterations
    }
    pub fn rate(&self) -> f64 {
        self.rate
    }
    /// Resolve the regenerative transition in a prepared 512-times-finer window. This
    /// conservative guard starts before Q3 conducts or Q4 turns on; it is not an event map.
    /// The charge and capacitor voltage/current histories are preserved at both changes.
    pub fn with_event_windows(mut self) -> Self {
        self.windowed = true;
        self
    }
    pub fn fine_steps(&self) -> u64 {
        self.fine_steps
    }
}

fn check_sink(sink: f64) -> Result<(), String> {
    if sink.is_finite() && (0.0..=1e-3).contains(&sink) {
        Ok(())
    } else {
        Err("reset sink must be finite and within 0 to 1 mA".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reset_device_jacobians_include_junction_charge_and_both_polarities() {
        let m = Reset::new(
            Section::Vco1,
            &Calibration::REFERENCE_2026_11_06,
            192_000.0,
            20e-6,
        )
        .expect("prepare reset");
        let mut d = m.devices;
        for p in [
            [0.6, 0.0, 0.65, -6.0, 0.65, -6.0, 0.6],
            [0.5, 0.0, 0.7, 0.5, 0.7, 0.5, 0.7],
        ] {
            let (mut y, mut j) = ([0.0; PORTS], [[0.0; PORTS]; PORTS]);
            d.eval(&p, &mut y, &mut j);
            for k in 0..PORTS {
                let (mut a, mut b) = (p, p);
                a[k] += 1e-6;
                b[k] -= 1e-6;
                let (mut ya, mut yb) = ([0.0; PORTS], [0.0; PORTS]);
                d.eval(&a, &mut ya, &mut [[0.0; PORTS]; PORTS]);
                d.eval(&b, &mut yb, &mut [[0.0; PORTS]; PORTS]);
                for i in 0..PORTS {
                    let finite = (ya[i] - yb[i]) / 2e-6;
                    let scale = j[i].iter().map(|v| v.abs()).fold(1e-12, f64::max);
                    assert!((finite - j[i][k]).abs() / scale < 2e-6);
                }
            }
        }
    }

    #[test]
    fn reset_inputs_fail_closed() {
        for bad in [f64::NAN, f64::INFINITY, -1.0, 1e-2] {
            assert!(Reset::new(Section::Vco1, &Calibration::DRAWING, 192_000.0, bad).is_err());
        }
        for bad in [f64::NAN, f64::INFINITY, 0.0, 1e9] {
            assert!(Reset::new(Section::Vco2, &Calibration::DRAWING, bad, 20e-6).is_err());
        }
        assert!(parts(Section::Keyboard, &Calibration::DRAWING).is_err());
        let mut m =
            Reset::new(Section::Vco1, &Calibration::DRAWING, 192_000.0, 20e-6).expect("reset");
        assert!(m.step(f64::NAN).is_err());
    }
}
