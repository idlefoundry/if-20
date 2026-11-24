//! The VCO cores' prepared reset map (D116): a fine offline solve of each core's reset devices,
//! never run while playing.
//!
//! The network is `vco_reset::parts` as `w/rt-vco-hi` read it (VCO 1: Q2, Q3, Q4, D4, R16, R17,
//! C2 and the declared ESR; VCO 2: Q11, Q10, Q9, D7, R57, R58, C11 and its ESR), each device with
//! its terminal resistances, Gummel-Poon currents, depletion and transit charges, as ngspice
//! evaluates them (plugin-kit's device equations), and an ideal current drawn from the ramp.
//! It is solved by node voltages with Newton's method, SPICE's junction limiting, and the
//! variable-step second-order Gear rule the reference runs (`method=gear maxord=2`), its step
//! set by the local truncation error, a failed step retried at a quarter of its length.
//!
//! At each current the core runs from rest until its cycle repeats; the steady cycle gives the
//! map's entry ([`Cycle`]). The real-time core ([`super::vco_core`]) reads only the entries.

use super::vco_reset;
use crate::adapt;
use crate::calibration::Calibration;
use ms20_circuit::{
    circuit, devices as md,
    part::{Kind, Section},
};
use plugin_kit_circuit::dev::{BjtP, DiodeP, JfetP};

/// Newton iterations a step before it is retried shorter.
const NEWTON_CAP: usize = 60;
/// The shortest step, s; a step failing there is a counted cap and the solve's error.
const H_MIN: f64 = 1e-15;

#[derive(Debug, Clone, Copy)]
enum Element {
    R {
        a: usize,
        b: usize,
        g: f64,
    },
    C {
        a: usize,
        b: usize,
        c: f64,
    },
    Q {
        p: BjtP,
        is: f64,
        c: usize,
        b: usize,
        e: usize,
        sign: f64,
    },
    D {
        p: DiodeP,
        is: f64,
        vte: f64,
        a: usize,
        k: usize,
    },
    J {
        p: JfetP,
        is: f64,
        d: usize,
        g: usize,
        s: usize,
    },
    A(Amp),
    /// A key contact, closed (0.1 ohm, the netlist's switch's Ron) or open (its Roff, 1e15 ohm).
    S {
        a: usize,
        b: usize,
        closed: bool,
        k: usize,
    },
}

/// An op-amp as the lab's macromodel writes it (`ms20_lab::models::opamp`, the TR-808's dominant
/// pole): `imax tanh(gm (eff - n) / imax)` into an internal node `x` with `Rx = a0 / gm` and
/// `Cx = gm / (2 pi gbw)` to ground (ordinary elements beside this one), softplus clamps
/// `0.01 (sp(x - vp + vsat_pos) - sp(vn + vsat_neg - x))` out of `x`, an ideal follower of `x`
/// through `rout` to the output, and signed bias currents from each input to V-. `eff` is `p`, or
/// for the `*_NULL` subcircuits `p + coupling (null1 - null5)`.
#[derive(Debug, Clone, Copy)]
struct Amp {
    p: usize,
    n: usize,
    out: usize,
    null1: usize,
    null5: usize,
    vp: usize,
    vn: usize,
    x: usize,
    gm: f64,
    a0: f64,
    imax: f64,
    vsat_pos: f64,
    vsat_neg: f64,
    g_out: f64,
    ib: f64,
    coupling: f64,
}

/// The macromodel's softplus and its slope (`ms20_lab::models::softplus`, k = 0.01).
fn softplus(z: f64) -> (f64, f64) {
    const K: f64 = 0.01;
    let e = libm::exp(-z.abs() / K);
    let v = z.max(0.0) + K * libm::log1p(e);
    let d = if z >= 0.0 {
        1.0 / (1.0 + e)
    } else {
        e / (1.0 + e)
    };
    (v, d)
}

/// Where a core's network ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Boundary {
    /// The reset devices, the timing capacitor and its ESR, the current drawn from the ramp
    /// (`vco_reset::parts`, as `w/rt-vco-hi` read it).
    Reset,
    /// As `Reset`, with the ramp's buffer (VCO 1's Q1 and R14, VCO 2's Q12 and R60) and the
    /// cascode (R15 and Q5, R59 and Q8), the current drawn at the cascode's source where the
    /// converter's collector connects. The buffer's AC-coupled load (C1 or C12 onwards) is left
    /// out: it moves the buffer's current, not the ramp's charge.
    Core,
    /// As `Core`, with the buffer's AC-coupled load (VCO 2's: C12, R61 and IC6.a's inverting
    /// input's bias current). VCO 1's (C1, R13, the comparator and the diode triangle shaper) is
    /// not built yet.
    Loaded,
}

/// The buffer's coupling capacitor, the saw node's resistor and its comparator, by section.
fn load_parts(section: Section) -> Result<([&'static str; 2], &'static str), String> {
    match section {
        Section::Vco2 => Ok((["C12", "R61"], "IC6.a")),
        _ => Err(format!("{}'s loaded core is not built", section.id())),
    }
}

/// The parts at [`Boundary::Loaded`], and the comparator's input bias current into the saw node.
pub fn loaded_parts(
    section: Section,
    cal: &Calibration,
) -> Result<(Vec<ms20_circuit::part::Part>, f64), String> {
    let all = circuit::section_with(
        section,
        &ms20_circuit::Panel::default(),
        &cal.trims,
        cal.build,
    )?;
    let mut parts = core_parts(section, cal)?;
    let (names, comparator) = load_parts(section)?;
    for name in names {
        parts.push(
            all.iter()
                .find(|p| p.refdes == name)
                .cloned()
                .ok_or_else(|| format!("missing {} {name}", section.id()))?,
        );
    }
    let ib = match all.iter().find(|p| p.refdes == comparator).map(|p| &p.kind) {
        Some(Kind::OpAmp(model)) => {
            md::OPAMPS
                .iter()
                .find(|m| m.name == *model)
                .ok_or_else(|| format!("missing op-amp card {model}"))?
                .ib
        }
        _ => return Err(format!("missing {comparator}")),
    };
    Ok((parts, ib))
}

/// The buffer's and the cascode's parts, by section: (buffer JFET, its source resistor to ground,
/// the cascode's drain resistor, the cascode JFET).
fn core_extra(section: Section) -> Result<[&'static str; 4], String> {
    match section {
        Section::Vco1 => Ok(["Q1", "R14", "R15", "Q5"]),
        Section::Vco2 => Ok(["Q12", "R60", "R59", "Q8"]),
        _ => Err("a core is VCO 1's or VCO 2's".into()),
    }
}

/// The parts at [`Boundary::Core`].
pub fn core_parts(
    section: Section,
    cal: &Calibration,
) -> Result<Vec<ms20_circuit::part::Part>, String> {
    let all = circuit::section_with(
        section,
        &ms20_circuit::Panel::default(),
        &cal.trims,
        cal.build,
    )?;
    let mut parts = vco_reset::parts(section, cal)?;
    for name in core_extra(section)? {
        parts.push(
            all.iter()
                .find(|p| p.refdes == name)
                .cloned()
                .ok_or_else(|| format!("missing {} {name}", section.id()))?,
        );
    }
    Ok(parts)
}

/// Tolerances of the offline solve (its convergence study varies them).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tolerance {
    /// Local truncation error per step, absolute (V) and relative.
    pub abs: f64,
    pub rel: f64,
    /// The longest step as a share of the cycle's expected period.
    pub max_share: f64,
}

impl Tolerance {
    pub const DEFAULT: Self = Self {
        abs: 1e-6,
        rel: 1e-6,
        max_share: 1.0 / 4000.0,
    };
}

/// The offline network: node voltages, the fixed rails among them.
#[derive(Debug, Clone)]
pub struct Net {
    names: Vec<String>,
    fixed: Vec<Option<f64>>,
    elements: Vec<Element>,
    ramp: usize,
    /// Charges' count (each element's in order).
    charges: usize,
    /// The ramp's capacitor, F (the period's scale), and its free terminal (held at the start).
    timing_c: f64,
    hold: usize,
    /// Where the ideal current is drawn.
    sink: usize,
    /// Fixed currents leaving nodes (an amplifier's input bias where the amplifier is not in
    /// the network), A.
    injections: Vec<(usize, f64)>,
    /// Key contacts by part, and their element.
    switches: Vec<(String, usize)>,
    /// The network's boundary and section.
    boundary: Boundary,
    section: Section,
    /// The circuit the network was read from (none for a network of given parts).
    cal: Option<Calibration>,
}

/// One accepted step's state, kept for the integration rule and the measures.
#[derive(Debug, Clone)]
struct Point {
    t: f64,
    x: Vec<f64>,
    q: Vec<f64>,
}

/// Steps and failures of a solve.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Stats {
    pub steps: u64,
    pub rejected: u64,
    pub newton: u64,
    /// Steps that failed at the shortest step: required to be zero.
    pub capped: u64,
}

impl Net {
    /// The reset network of `section`'s core in `cal`, as `vco_reset::parts` reads it.
    pub fn new(section: Section, cal: &Calibration) -> Result<Self, String> {
        let mut net = Self::with_parts(section, &vco_reset::parts(section, cal)?)?;
        net.cal = Some(*cal);
        net.timed()
    }

    /// A core's network has its timing capacitor.
    fn timed(self) -> Result<Self, String> {
        if self.ramp == 0 {
            Err("missing ramp node".into())
        } else if self.timing_c > 0.0 {
            Ok(self)
        } else {
            Err("missing timing capacitor".into())
        }
    }

    /// The network at `boundary` ([`Boundary`]).
    pub fn at(section: Section, cal: &Calibration, boundary: Boundary) -> Result<Self, String> {
        match boundary {
            Boundary::Reset => Self::new(section, cal),
            Boundary::Core => {
                let mut net = Self::build(section, &core_parts(section, cal)?, true)?;
                (net.boundary, net.cal) = (Boundary::Core, Some(*cal));
                net.timed()
            }
            Boundary::Loaded => {
                let (parts, ib) = loaded_parts(section, cal)?;
                let mut net = Self::build(section, &parts, true)?;
                (net.boundary, net.cal) = (Boundary::Loaded, Some(*cal));
                // The comparator's inverting input: its bias current leaves the saw node towards
                // V-, as the macromodel's (negative: it enters the node).
                net.inject(&format!("{}_saw", section.id()), ib)?;
                net.timed()
            }
        }
    }

    pub fn boundary(&self) -> Boundary {
        self.boundary
    }

    /// The circuit the network was read from; a network of given parts has none.
    pub fn calibration(&self) -> Result<Calibration, String> {
        self.cal
            .ok_or_else(|| "a network of given parts has no calibration".into())
    }

    /// The network of `parts` (a core's subtotal), its ramp node `section`'s.
    pub fn with_parts(
        section: Section,
        parts: &[ms20_circuit::part::Part],
    ) -> Result<Self, String> {
        Self::build(section, parts, true)?.timed()
    }

    /// As [`Net::new`] with every transistor's and diode's junction and transit charges
    /// removed (a diagnostic, compared with ngspice's same change).
    pub fn without_device_charges(section: Section, cal: &Calibration) -> Result<Self, String> {
        Self::build(section, &vco_reset::parts(section, cal)?, false)?.timed()
    }

    fn build(
        section: Section,
        parts: &[ms20_circuit::part::Part],
        charges: bool,
    ) -> Result<Self, String> {
        let mut net = Net {
            names: vec!["0".into()],
            fixed: vec![Some(0.0)],
            elements: Vec::new(),
            ramp: 0,
            charges: 0,
            timing_c: 0.0,
            hold: 0,
            sink: 0,
            injections: Vec::new(),
            switches: Vec::new(),
            boundary: Boundary::Reset,
            section,
            cal: None,
        };
        for (rail, volts) in circuit::RAILS {
            net.names.push(rail.to_string());
            net.fixed.push(Some(volts));
        }
        // A core's timing capacitor; other sections' networks have none (`timed` checks).
        let timing = match section {
            Section::Vco1 => "C2",
            Section::Vco2 => "C11",
            _ => "",
        };
        for p in parts {
            let n: Vec<usize> = p.nodes.iter().map(|s| net.node(s)).collect();
            match p.kind {
                Kind::R(r) | Kind::Link(r) => net.r(n[0], n[1], r)?,
                Kind::Trim { r, pos } | Kind::Pot { r, pos, .. } => {
                    // As the lab's netlist writes a track: (terminal 3, wiper), (wiper, terminal 1).
                    let lower = (r * pos)
                        .clamp(ms20_circuit::part::POT_MIN, r - ms20_circuit::part::POT_MIN);
                    net.r(n[0], n[1], r - lower)?;
                    net.r(n[1], n[2], lower)?;
                }
                Kind::Rheostat { r, pos, .. } => {
                    net.r(n[0], n[1], (r * pos).max(ms20_circuit::part::POT_MIN))?
                }
                // A closed key contact (the caller passes only the pressed key's), as the netlist's
                // switch is closed: 0.1 ohm between its first two terminals.
                Kind::KeyContact => {
                    let k = net.switches.len();
                    net.switches.push((p.refdes.clone(), net.elements.len()));
                    net.elements.push(Element::S {
                        a: n[0],
                        b: n[1],
                        closed: true,
                        k,
                    });
                }
                Kind::Boundary { .. } => {}
                Kind::OpAmp(model) => {
                    let o = md::OPAMPS
                        .iter()
                        .copied()
                        .find(|m| m.name == model)
                        .ok_or_else(|| format!("missing op-amp card {model}"))?;
                    // Terminals p, n, out, vp, vn; no null ports (the effective input is p).
                    net.amp(
                        &p.refdes,
                        o,
                        [n[0], n[1], n[2], n[3], n[4], n[0], n[0]],
                        0.0,
                    )?;
                }
                Kind::Subcircuit { model, .. } => {
                    let null = md::NULL_PORTS
                        .iter()
                        .copied()
                        .find(|m| m.name == model)
                        .ok_or_else(|| format!("unsupported subcircuit {model} ({})", p.refdes))?;
                    // Terminals p, n, out, vp, vn, null1, null5; the null legs to a reference
                    // `reference_above_vn` above V-.
                    let reference = net.node(&format!("{}:reference", p.refdes));
                    let vn_volts = net.fixed[n[4]].ok_or("an op-amp's V- must be a rail")?;
                    net.fixed[reference] = Some(vn_volts + null.reference_above_vn);
                    net.r(n[5], reference, null.rleg)?;
                    net.r(n[6], reference, null.rleg)?;
                    net.amp(
                        &p.refdes,
                        null.opamp,
                        [n[0], n[1], n[2], n[3], n[4], n[5], n[6]],
                        null.coupling,
                    )?;
                }
                Kind::C(c) | Kind::Ce(c) => {
                    if p.refdes == timing {
                        net.timing_c = c;
                        net.hold = if net.fixed[n[0]].is_none() {
                            n[0]
                        } else {
                            n[1]
                        };
                    }
                    net.elements.push(Element::C {
                        a: n[0],
                        b: n[1],
                        c,
                    });
                    net.charges += 1;
                }
                Kind::Q(name) => {
                    let m = md::BJTS
                        .iter()
                        .copied()
                        .find(|m| m.name == name)
                        .ok_or_else(|| format!("missing transistor card {name}"))?;
                    let mut inner = [n[0], n[1], n[2]];
                    for (k, r) in [m.rc, m.rb, m.re].into_iter().enumerate() {
                        if r > 0.0 {
                            inner[k] = net.node(&format!("{}:{k}", p.refdes));
                            net.r(n[k], inner[k], r)?;
                        }
                    }
                    // ngspice's GMIN from the substrate (ground, the decks give no fourth
                    // node) to the internal collector of a vertical NPN or the internal base
                    // of a lateral PNP, its defaults (bjtsetup.c, bjtload.c's `gdsub`); the
                    // kit's transistor has none. On the reset's floating nodes these 8 to 15
                    // pA set the slow decay that places the threshold.
                    let to = if m.pnp { inner[1] } else { inner[0] };
                    net.r(to, 0, 1.0 / plugin_kit_circuit::dev::GMIN)?;
                    let mut card = adapt::bjt(m);
                    if !charges {
                        (card.cje, card.cjc, card.tf, card.tr) = (0.0, 0.0, 0.0, 0.0);
                    }
                    net.elements.push(Element::Q {
                        p: BjtP::new(&card),
                        is: m.is,
                        c: inner[0],
                        b: inner[1],
                        e: inner[2],
                        sign: if m.pnp { -1.0 } else { 1.0 },
                    });
                    net.charges += 2;
                }
                Kind::D(name) => {
                    let m = md::DIODES
                        .iter()
                        .copied()
                        .find(|m| m.name == name)
                        .ok_or_else(|| format!("missing diode card {name}"))?;
                    let mut a = n[0];
                    if m.rs > 0.0 {
                        a = net.node(&format!("{}:anode", p.refdes));
                        net.r(n[0], a, m.rs)?;
                    }
                    net.elements.push(Element::D {
                        p: {
                            let mut card = adapt::diode(m);
                            if !charges {
                                (card.cjo, card.tt) = (0.0, 0.0);
                            }
                            DiodeP::new(&card, adapt::RELTOL)
                        },
                        is: m.is,
                        vte: m.n * plugin_kit_circuit::dev::vt(),
                        a,
                        k: n[1],
                    });
                    net.charges += 1;
                }
                Kind::J(name) => {
                    let m = md::JFETS
                        .iter()
                        .copied()
                        .find(|m| m.name == name)
                        .ok_or_else(|| format!("missing JFET card {name}"))?;
                    let (mut d, g, mut s) = (n[0], n[1], n[2]);
                    if let Some(o) = m.ohmic() {
                        if o.rd > 0.0 {
                            d = net.node(&format!("{}:drain", p.refdes));
                            net.r(n[0], d, o.rd)?;
                        }
                        if o.rs > 0.0 {
                            s = net.node(&format!("{}:source", p.refdes));
                            net.r(n[2], s, o.rs)?;
                        }
                    }
                    net.elements.push(Element::J {
                        p: JfetP::new(&adapt::jfet(m)),
                        is: m.is,
                        d,
                        g,
                        s,
                    });
                    net.charges += 2;
                }
                _ => return Err(format!("unexpected core part {}", p.refdes)),
            }
        }
        // A node no element touches (a key contact's control terminals) is held at 0 V.
        let mut touched = vec![false; net.names.len()];
        for el in &net.elements {
            let ns: Vec<usize> = match *el {
                Element::R { a, b, .. } | Element::C { a, b, .. } => vec![a, b],
                Element::Q { c, b, e, .. } => vec![c, b, e],
                Element::D { a, k, .. } => vec![a, k],
                Element::J { d, g, s, .. } => vec![d, g, s],
                Element::A(a) => vec![a.p, a.n, a.out, a.null1, a.null5, a.x],
                Element::S { a, b, .. } => vec![a, b],
            };
            for k in ns {
                touched[k] = true;
            }
        }
        for (k, t) in touched.iter().enumerate() {
            if !t && net.fixed[k].is_none() {
                net.fixed[k] = Some(0.0);
            }
        }
        // A sub-network without the ramp (a converter's ladder or divider) leaves it at ground;
        // a core's network has it (`timed`).
        net.ramp = net
            .names
            .iter()
            .position(|s| *s == format!("{}_ramp", section.id()))
            .unwrap_or(0);
        // The current is drawn where the converter connects: the cascode's source when the
        // cascode is in the network, the ramp otherwise.
        let source = format!("{}_sink_source", section.id());
        net.sink = net
            .names
            .iter()
            .position(|s| *s == source)
            .unwrap_or(net.ramp);
        Ok(net)
    }

    fn node(&mut self, name: &str) -> usize {
        if let Some(i) = self.names.iter().position(|s| s == name) {
            return i;
        }
        self.names.push(name.to_string());
        self.fixed.push(None);
        self.names.len() - 1
    }

    fn r(&mut self, a: usize, b: usize, r: f64) -> Result<(), String> {
        if !(r.is_finite() && r > 0.0) {
            return Err("invalid resistance".into());
        }
        self.elements.push(Element::R { a, b, g: 1.0 / r });
        Ok(())
    }

    pub fn timing_capacitance(&self) -> f64 {
        self.timing_c
    }

    pub fn nodes(&self) -> usize {
        self.names.len()
    }

    /// Static currents leaving each node (`f`), their Jacobian, the charges and their
    /// gradients (as dense rows), at node voltages `x`, each junction's control limited
    /// against `old` (SPICE's pnjlim); returns whether any was limited.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn eval(
        &self,
        x: &[f64],
        old: &mut [f64],
        first: bool,
        sink: f64,
        f: &mut [f64],
        jac: &mut [Vec<f64>],
        q: &mut [f64],
        dq: &mut [Vec<f64>],
    ) -> bool {
        f.iter_mut().for_each(|v| *v = 0.0);
        jac.iter_mut()
            .for_each(|r| r.iter_mut().for_each(|v| *v = 0.0));
        dq.iter_mut()
            .for_each(|r| r.iter_mut().for_each(|v| *v = 0.0));
        let vt = plugin_kit_circuit::dev::vt();
        let mut limited = false;
        let mut lim = |k: usize, v: f64, vtn: f64, is: f64| -> f64 {
            if first {
                old[k] = v;
                return v;
            }
            let crit = vtn * libm::log(vtn / (std::f64::consts::SQRT_2 * is));
            let (l, yes) = plugin_kit_circuit::run::pnjlim(v, old[k], vtn, crit);
            limited |= yes;
            old[k] = l;
            l
        };
        let (mut ci, mut li) = (0usize, 0usize);
        for el in &self.elements {
            match *el {
                Element::R { a, b, g } => {
                    let i = g * (x[a] - x[b]);
                    f[a] += i;
                    f[b] -= i;
                    jac[a][a] += g;
                    jac[a][b] -= g;
                    jac[b][a] -= g;
                    jac[b][b] += g;
                }
                Element::C { a, b, c } => {
                    q[ci] = c * (x[a] - x[b]);
                    dq[ci][a] += c;
                    dq[ci][b] -= c;
                    ci += 1;
                }
                Element::Q {
                    p,
                    is,
                    c,
                    b,
                    e,
                    sign,
                } => {
                    let raw = [sign * (x[b] - x[e]), sign * (x[b] - x[c])];
                    let v = [lim(li, raw[0], vt, is), lim(li + 1, raw[1], vt, is)];
                    li += 2;
                    let (mut o, mut j) = ([0.0; 4], [0.0; 8]);
                    p.eval(&v, &mut o, &mut j);
                    // Linearised about the limited controls, as SPICE stamps them.
                    let ic = o[0] + j[0] * (raw[0] - v[0]) + j[1] * (raw[1] - v[1]);
                    let ib = o[1] + j[2] * (raw[0] - v[0]) + j[3] * (raw[1] - v[1]);
                    f[c] += sign * ic;
                    f[b] += sign * ib;
                    f[e] -= sign * (ic + ib);
                    // d(control)/d(node) = sign * (+1 at b, -1 at e or c).
                    for (row, gbe, gbc) in [
                        (c, j[0], j[1]),
                        (b, j[2], j[3]),
                        (e, -(j[0] + j[2]), -(j[1] + j[3])),
                    ] {
                        jac[row][b] += gbe + gbc;
                        jac[row][e] -= gbe;
                        jac[row][c] -= gbc;
                    }
                    // Charges qbe (b to e) and qbc (b to c), in node polarity.
                    q[ci] = sign * o[2];
                    q[ci + 1] = sign * o[3];
                    for (k, (dve, dvc)) in [(j[4], j[5]), (j[6], j[7])].into_iter().enumerate() {
                        dq[ci + k][b] += dve + dvc;
                        dq[ci + k][e] -= dve;
                        dq[ci + k][c] -= dvc;
                    }
                    ci += 2;
                }
                Element::D { p, is, vte, a, k } => {
                    let raw = x[a] - x[k];
                    let v = lim(li, raw, vte, is);
                    li += 1;
                    let (mut o, mut j) = ([0.0; 2], [0.0; 2]);
                    p.eval(&[v], &mut o, &mut j);
                    let i = o[0] + j[0] * (raw - v);
                    f[a] += i;
                    f[k] -= i;
                    jac[a][a] += j[0];
                    jac[a][k] -= j[0];
                    jac[k][a] -= j[0];
                    jac[k][k] += j[0];
                    q[ci] = o[1];
                    dq[ci][a] += j[1];
                    dq[ci][k] -= j[1];
                    ci += 1;
                }
                Element::J { p, is, d, g, s } => {
                    // The gate junctions limited as jfetload.c limits them (pnjlim), and the
                    // currents linearised about the limited controls.
                    let raw = [x[g] - x[s], x[g] - x[d]];
                    let v = [lim(li, raw[0], vt, is), lim(li + 1, raw[1], vt, is)];
                    li += 2;
                    let (mut o, mut j) = ([0.0; 5], [0.0; 10]);
                    p.eval(&v, &mut o, &mut j);
                    for (k, row) in [(0usize, 0usize), (1, 2), (2, 4)] {
                        o[k] += j[row] * (raw[0] - v[0]) + j[row + 1] * (raw[1] - v[1]);
                    }
                    // id d to s, igs g to s, igd g to d.
                    for (val, gs, gd, from, to) in [
                        (o[0], j[0], j[1], d, s),
                        (o[1], j[2], j[3], g, s),
                        (o[2], j[4], j[5], g, d),
                    ] {
                        f[from] += val;
                        f[to] -= val;
                        for (row, sgn) in [(from, 1.0), (to, -1.0)] {
                            jac[row][g] += sgn * (gs + gd);
                            jac[row][s] -= sgn * gs;
                            jac[row][d] -= sgn * gd;
                        }
                    }
                    q[ci] = o[3];
                    dq[ci][g] += j[6];
                    dq[ci][s] -= j[6];
                    q[ci + 1] = o[4];
                    dq[ci + 1][g] += j[9];
                    dq[ci + 1][d] -= j[9];
                    ci += 2;
                }
                Element::A(a) => {
                    // Bias currents leave each input towards V- (Ibp p vn, Ibn n vn).
                    f[a.p] += a.ib;
                    f[a.n] += a.ib;
                    f[a.vn] -= 2.0 * a.ib;
                    let vd = x[a.p] + a.coupling * (x[a.null1] - x[a.null5]) - x[a.n];
                    if LINEAR.with(|l| l.get()) {
                        // The DC gain alone: out = a0 vd through rout.
                        let a0 = a.a0;
                        f[a.out] += a.g_out * (x[a.out] - a0 * vd);
                        jac[a.out][a.out] += a.g_out;
                        let k = a.g_out * a0;
                        jac[a.out][a.p] -= k;
                        jac[a.out][a.n] += k;
                        jac[a.out][a.null1] -= k * a.coupling;
                        jac[a.out][a.null5] += k * a.coupling;
                        continue;
                    }
                    // The input stage's current into x.
                    let th = libm::tanh(a.gm * vd / a.imax);
                    let g = a.gm * (1.0 - th * th);
                    f[a.x] -= a.imax * th;
                    jac[a.x][a.p] -= g;
                    jac[a.x][a.n] += g;
                    jac[a.x][a.null1] -= g * a.coupling;
                    jac[a.x][a.null5] += g * a.coupling;
                    // The clamps out of x.
                    let (h, dh) = softplus(x[a.x] - x[a.vp] + a.vsat_pos);
                    let (l, dl) = softplus(x[a.vn] + a.vsat_neg - x[a.x]);
                    f[a.x] += 0.01 * (h - l);
                    jac[a.x][a.x] += 0.01 * (dh + dl);
                    jac[a.x][a.vp] -= 0.01 * dh;
                    jac[a.x][a.vn] -= 0.01 * dl;
                    // The follower of x through rout.
                    f[a.out] += a.g_out * (x[a.out] - x[a.x]);
                    jac[a.out][a.out] += a.g_out;
                    jac[a.out][a.x] -= a.g_out;
                }
                Element::S { a, b, closed, k } => {
                    // A transient's own states while it steps (`Transient::set_switch`).
                    let closed = SWITCHES
                        .with(|s| s.borrow().get(k).copied())
                        .unwrap_or(closed);
                    let g = if closed { 1.0 / 0.1 } else { 1e-15 };
                    let i = g * (x[a] - x[b]);
                    f[a] += i;
                    f[b] -= i;
                    jac[a][a] += g;
                    jac[a][b] -= g;
                    jac[b][a] -= g;
                    jac[b][b] += g;
                }
            }
        }
        f[self.sink] += sink;
        for &(k, i) in &self.injections {
            f[k] += i;
        }
        limited
    }

    /// The incidence of charge `k`: the node its current leaves and the node it enters.
    pub(crate) fn charge_nodes(&self) -> Vec<(usize, usize)> {
        let mut v = Vec::with_capacity(self.charges);
        for el in &self.elements {
            match *el {
                Element::R { .. } => {}
                Element::C { a, b, .. } => v.push((a, b)),
                Element::Q { c, b, e, .. } => {
                    v.push((b, e));
                    v.push((b, c));
                }
                Element::D { a, k, .. } => v.push((a, k)),
                Element::J { d, g, s, .. } => {
                    v.push((g, s));
                    v.push((g, d));
                }
                Element::A(_) | Element::S { .. } => {}
            }
        }
        v
    }

    /// An op-amp's elements (`Amp`'s): its internal node with `Rx` and `Cx`, then the amplifier.
    /// `t`: p, n, out, vp, vn, null1, null5.
    fn amp(
        &mut self,
        refdes: &str,
        o: &md::OpAmp,
        t: [usize; 7],
        coupling: f64,
    ) -> Result<(), String> {
        let gm = 1e-3;
        let cx = gm / (2.0 * std::f64::consts::PI * o.gbw);
        let x = self.node(&format!("{refdes}:x"));
        self.r(x, 0, o.a0 / gm)?;
        self.elements.push(Element::C { a: x, b: 0, c: cx });
        self.charges += 1;
        self.elements.push(Element::A(Amp {
            p: t[0],
            n: t[1],
            out: t[2],
            vp: t[3],
            vn: t[4],
            null1: t[5],
            null5: t[6],
            x,
            gm,
            a0: o.a0,
            imax: o.sr * cx * (1.0 + o.rout / o.sr_load),
            vsat_pos: o.vsat_pos,
            vsat_neg: o.vsat_neg,
            g_out: 1.0 / o.rout,
            ib: o.ib,
            coupling,
        }));
        Ok(())
    }

    /// Opens or closes key contact `refdes`.
    pub fn set_switch(&mut self, refdes: &str, closed: bool) -> Result<(), String> {
        let k = self
            .switches
            .iter()
            .find(|(r, _)| r == refdes)
            .map(|(_, k)| *k)
            .ok_or_else(|| format!("no key contact {refdes}"))?;
        if let Element::S { closed: c, .. } = &mut self.elements[k] {
            *c = closed;
        }
        Ok(())
    }

    /// Adds a resistor between nodes `a` and `b` (made if new), ohm.
    pub fn add_r(&mut self, a: &str, b: &str, ohms: f64) -> Result<(), String> {
        let (a, b) = (self.node(a), self.node(b));
        self.r(a, b, ohms)
    }

    /// Draws `amps` from node `name` (an input bias whose amplifier is outside the network).
    pub fn inject(&mut self, name: &str, amps: f64) -> Result<(), String> {
        let k = self.index(name).ok_or_else(|| format!("no node {name}"))?;
        self.injections.push((k, amps));
        Ok(())
    }

    /// Holds node `name` at `volts` (a boundary input).
    pub fn fix(&mut self, name: &str, volts: f64) -> Result<(), String> {
        let k = self
            .names
            .iter()
            .position(|s| s == name)
            .ok_or_else(|| format!("no node {name}"))?;
        self.fixed[k] = Some(volts);
        Ok(())
    }

    /// The operating point (capacitors open, no current drawn), by Newton's method with SPICE's
    /// junction limiting from `guess` (node voltages, NaN where unknown). Returns the node
    /// voltages; an iteration cap is an error.
    pub fn dc(&self, guess: &[f64]) -> Result<Vec<f64>, String> {
        // First with the op-amps at their linear DC gain, then the full macromodel from there,
        // each amplifier's internal node starting at its output.
        let has_amps = self.elements.iter().any(|e| matches!(e, Element::A(_)));
        let direct = if has_amps {
            LINEAR.with(|l| l.set(true));
            let first = self.dc_stage(guess, 1.0);
            LINEAR.with(|l| l.set(false));
            first.and_then(|mut x| {
                for e in &self.elements {
                    if let Element::A(a) = e {
                        x[a.x] = x[a.out];
                    }
                }
                self.dc_stage(&x, 1.0)
            })
        } else {
            self.dc_stage(guess, 1.0)
        };
        if direct.is_ok() {
            return direct;
        }
        // Source stepping, as SPICE falls back: every held voltage from 5 % to full in steps,
        // each solve from the last (saturated comparators stay continuous in the scale).
        let mut x: Vec<f64> = vec![0.0; self.nodes()];
        let mut scale: f64 = 0.0;
        let mut step: f64 = 0.05;
        while scale < 1.0 {
            let next = (scale + step).min(1.0);
            match self.dc_stage(&x, next) {
                Ok(y) => {
                    x = y;
                    scale = next;
                    step = (step * 1.5).min(0.2);
                }
                Err(e) => {
                    step *= 0.25;
                    if step < 1e-4 {
                        return Err(format!(
                            "operating point by source stepping stopped at {scale}: {e}"
                        ));
                    }
                }
            }
        }
        Ok(x)
    }

    /// The operating point by Newton from `guess` alone (no linear start, no source stepping):
    /// a continuation along one branch of a network with several (a Schmitt trigger's).
    pub fn dc_continue(&self, guess: &[f64]) -> Result<Vec<f64>, String> {
        self.dc_stage(guess, 1.0)
    }

    /// As [`Net::dc_continue`] with at most `cap` Newton iterations (a probe near a fold, where
    /// a failure is an answer).
    pub fn dc_try(&self, guess: &[f64], cap: usize) -> Result<Vec<f64>, String> {
        self.dc_stage_capped(guess, 1.0, cap)
    }

    fn dc_stage(&self, guess: &[f64], scale: f64) -> Result<Vec<f64>, String> {
        self.dc_stage_capped(guess, scale, 3000)
    }

    fn dc_stage_capped(&self, guess: &[f64], scale: f64, cap: usize) -> Result<Vec<f64>, String> {
        let n = self.nodes();
        let mut x: Vec<f64> = (0..n)
            .map(|i| {
                self.fixed[i].map(|v| v * scale).unwrap_or(
                    if guess.get(i).is_some_and(|v| v.is_finite()) {
                        guess[i]
                    } else {
                        0.0
                    },
                )
            })
            .collect();
        let mut limits = vec![0.0; self.junctions()];
        let (mut f, mut jac) = (vec![0.0; n], vec![vec![0.0; n]; n]);
        let (mut q, mut dq) = (vec![0.0; self.charges], vec![vec![0.0; n]; self.charges]);
        let mut first = true;
        for _ in 0..cap {
            let lim = self.eval(
                &x,
                &mut limits,
                first,
                0.0,
                &mut f,
                &mut jac,
                &mut q,
                &mut dq,
            );
            first = false;
            let mut a = jac.clone();
            let mut b: Vec<f64> = f.iter().map(|v| -v).collect();
            for i in 0..n {
                if self.fixed[i].is_some() {
                    a[i].iter_mut().for_each(|v| *v = 0.0);
                    a[i][i] = 1.0;
                    b[i] = 0.0;
                }
            }
            if !solve(&mut a, &mut b) {
                let col = SINGULAR.with(|c| c.get());
                return Err(format!(
                    "singular operating point at {}",
                    self.names.get(col).map_or("?", |s| s.as_str())
                ));
            }
            let big = b.iter().map(|v| v.abs()).fold(0.0, f64::max);
            if !big.is_finite() {
                return Err("non-finite operating point".into());
            }
            for (xi, d) in x.iter_mut().zip(&b) {
                *xi += d;
            }
            if big < 1e-11 && !lim {
                return Ok(x);
            }
        }
        Err(format!("operating point capped at {cap} iterations"))
    }

    /// Sets held node `k`'s voltage (an input that moves between steps; `k` must be held).
    pub fn set_held(&mut self, k: usize, volts: f64) {
        debug_assert!(self.fixed[k].is_some());
        self.fixed[k] = Some(volts);
    }

    /// A held node's voltage (a rail, ground or a fixed input), if node `k` is held.
    pub fn held(&self, k: usize) -> Option<f64> {
        self.fixed.get(k).copied().flatten()
    }

    /// A node's name.
    pub fn name(&self, k: usize) -> &str {
        &self.names[k]
    }

    /// A node's index.
    pub fn index(&self, name: &str) -> Option<usize> {
        self.names.iter().position(|s| s == name)
    }

    /// The network of `parts`, its ramp node `section`'s (made public for the converter).
    pub fn of_parts(section: Section, parts: &[ms20_circuit::part::Part]) -> Result<Self, String> {
        Self::build(section, parts, true)
    }

    pub(crate) fn junctions(&self) -> usize {
        self.elements
            .iter()
            .map(|e| match e {
                Element::Q { .. } | Element::J { .. } => 2,
                Element::D { .. } => 1,
                _ => 0,
            })
            .sum()
    }
}

thread_local! {
    /// The key contacts' states of the transient stepping on this thread (empty: the network's).
    static SWITCHES: std::cell::RefCell<Vec<bool>> = const { std::cell::RefCell::new(Vec::new()) };
    /// While set on a thread, its op-amps are their linear DC gain (an operating point's start).
    static LINEAR: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The column at which the last singular solve stopped.
    static SINGULAR: std::cell::Cell<usize> = const { std::cell::Cell::new(usize::MAX) };
}

/// Solve `a x = b` in place (partial pivoting); `b` becomes `x`. Returns false if singular.
pub(crate) fn solve(a: &mut [Vec<f64>], b: &mut [f64]) -> bool {
    let n = b.len();
    for col in 0..n {
        let piv = (col..n)
            .max_by(|&i, &j| a[i][col].abs().total_cmp(&a[j][col].abs()))
            .unwrap_or(col);
        if a[piv][col].abs() < 1e-300 {
            SINGULAR.with(|c| c.set(col));
            return false;
        }
        a.swap(col, piv);
        b.swap(col, piv);
        let (top, rest) = a.split_at_mut(col + 1);
        let pivot = &top[col];
        for (k, r) in rest.iter_mut().enumerate() {
            let m = r[col] / pivot[col];
            if m != 0.0 {
                for (x, p) in r[col..].iter_mut().zip(&pivot[col..]) {
                    *x -= m * p;
                }
                b[col + 1 + k] -= m * b[col];
            }
        }
    }
    for col in (0..n).rev() {
        let mut s = b[col];
        for k in col + 1..n {
            s -= a[col][k] * b[k];
        }
        b[col] = s / a[col][col];
    }
    true
}

/// The transient solver over a [`Net`] at a constant ramp current.
#[derive(Debug)]
pub struct Transient<'a> {
    net: &'a Net,
    sink: f64,
    tol: Tolerance,
    h_max: f64,
    hist: Vec<Point>,
    h: f64,
    limits: Vec<f64>,
    pub stats: Stats,
    /// No step goes past this time (`step_until`).
    until: f64,
    /// The key contacts' states (by ordinal), empty for the network's own.
    switches: Vec<bool>,
    /// The held voltages rise from zero over this time, s (0: held from the start).
    ramp: f64,
    /// Accepted steps still to be taken as fresh starts after a discontinuity.
    fresh: usize,
    /// Steps of `h_max` throughout, truncation error unchecked (an audio-rate solve's grid).
    fixed: bool,
    // Scratch.
    f: Vec<f64>,
    jac: Vec<Vec<f64>>,
    q: Vec<f64>,
    dq: Vec<Vec<f64>>,
    cn: Vec<(usize, usize)>,
}

impl<'a> Transient<'a> {
    /// Starts at rest with the timing capacitor's free terminal held at `ramp0` V (an operating
    /// point with that node fixed, the capacitors open and the current drawn), then released, so
    /// that the first step starts from a consistent state.
    pub fn new(net: &'a Net, sink: f64, ramp0: f64, tol: Tolerance) -> Result<Self, String> {
        if !(sink.is_finite() && sink > 0.0 && sink <= 2e-3) {
            return Err("core current must be finite, positive and at most 2 mA".into());
        }
        let n = net.nodes();
        let mut t = Transient {
            net,
            sink,
            tol,
            h_max: tol.max_share * net.timing_c * 6.0 / sink,
            hist: Vec::new(),
            h: 0.0,
            limits: vec![0.0; net.junctions()],
            stats: Stats::default(),
            until: f64::INFINITY,
            switches: Vec::new(),
            ramp: 0.0,
            fresh: 0,
            fixed: false,
            f: vec![0.0; n],
            jac: vec![vec![0.0; n]; n],
            q: vec![0.0; net.charges],
            dq: vec![vec![0.0; n]; net.charges],
            cn: net.charge_nodes(),
        };
        let mut x: Vec<f64> = net.fixed.iter().map(|v| v.unwrap_or(0.0)).collect();
        // Junction-friendly start (as ngspice's MODEINITJCT): free nodes near the ramp's held
        // value or the divider, then Newton with limiting, the ramp fixed.
        for (i, v) in x.iter_mut().enumerate() {
            if net.fixed[i].is_none() {
                *v = 7.5;
            }
        }
        x[net.hold] = ramp0;
        let mut first = true;
        let mut converged = false;
        for _ in 0..400 {
            let lim = net.eval(
                &x,
                &mut t.limits,
                first,
                sink,
                &mut t.f,
                &mut t.jac,
                &mut t.q,
                &mut t.dq,
            );
            first = false;
            let mut a = t.jac.clone();
            let mut b: Vec<f64> = t.f.iter().map(|v| -v).collect();
            for i in 0..n {
                if net.fixed[i].is_some() || i == net.hold {
                    a[i].iter_mut().for_each(|v| *v = 0.0);
                    a[i][i] = 1.0;
                    b[i] = 0.0;
                }
            }
            if !solve(&mut a, &mut b) {
                return Err("singular core operating point".into());
            }
            let big = b.iter().map(|v| v.abs()).fold(0.0, f64::max);
            for (xi, d) in x.iter_mut().zip(&b) {
                *xi += d;
            }
            if !big.is_finite() {
                return Err("non-finite core operating point".into());
            }
            if big < 1e-12 && !lim {
                converged = true;
                break;
            }
        }
        if !converged {
            return Err("core operating point capped".into());
        }
        let mut old = t.limits.clone();
        net.eval(
            &x, &mut old, true, sink, &mut t.f, &mut t.jac, &mut t.q, &mut t.dq,
        );
        t.limits = old;
        t.hist.push(Point {
            t: 0.0,
            x,
            q: t.q.clone(),
        });
        t.h = t.h_max * 1e-6;
        Ok(t)
    }

    /// Starts from the node voltages `x0` (no operating point), at rest as far as the charges'
    /// history goes. A few very short backward-Euler steps then settle what `x0` leaves
    /// unbalanced (nodes without charge settle at once, the others through their own charges),
    /// each taken as a fresh start so that the predictor never extrapolates across them.
    pub fn from_state(
        net: &'a Net,
        sink: f64,
        x0: Vec<f64>,
        tol: Tolerance,
    ) -> Result<Self, String> {
        if !(sink.is_finite() && sink > 0.0 && sink <= 2e-3) {
            return Err("core current must be finite, positive and at most 2 mA".into());
        }
        let n = net.nodes();
        if x0.len() != n || x0.iter().any(|v| !v.is_finite()) {
            return Err("invalid core start".into());
        }
        let mut t = Transient {
            net,
            sink,
            tol,
            h_max: tol.max_share * net.timing_c * 6.0 / sink,
            hist: Vec::new(),
            h: 0.0,
            limits: vec![0.0; net.junctions()],
            stats: Stats::default(),
            until: f64::INFINITY,
            switches: Vec::new(),
            ramp: 0.0,
            fresh: 0,
            fixed: false,
            f: vec![0.0; n],
            jac: vec![vec![0.0; n]; n],
            q: vec![0.0; net.charges],
            dq: vec![vec![0.0; n]; net.charges],
            cn: net.charge_nodes(),
        };
        let mut x = x0;
        for (v, fixed) in x.iter_mut().zip(&net.fixed) {
            if let Some(f) = fixed {
                *v = *f;
            }
        }
        let mut old = t.limits.clone();
        net.eval(
            &x, &mut old, true, sink, &mut t.f, &mut t.jac, &mut t.q, &mut t.dq,
        );
        t.limits = old;
        t.hist.push(Point {
            t: 0.0,
            x,
            q: t.q.clone(),
        });
        for k in 0..8 {
            t.h = 1e-12 * f64::from(1u32 << k);
            t.step()?;
            let last = t.hist.pop().ok_or("no state")?;
            t.hist.clear();
            t.hist.push(last);
        }
        t.h = 1e-10;
        Ok(t)
    }

    pub fn time(&self) -> f64 {
        self.hist.last().map_or(0.0, |p| p.t)
    }

    /// Starts any network at the node voltages `x0` (an operating point), the longest step
    /// `h_max`, no current drawn.
    pub fn start(net: &'a Net, x0: Vec<f64>, tol: Tolerance, h_max: f64) -> Result<Self, String> {
        let n = net.nodes();
        if x0.len() != n || x0.iter().any(|v| !v.is_finite()) || h_max.is_nan() || h_max <= 0.0 {
            return Err("invalid start".into());
        }
        let mut t = Transient {
            net,
            sink: 0.0,
            tol,
            h_max,
            hist: Vec::new(),
            h: h_max * 1e-6,
            limits: vec![0.0; net.junctions()],
            stats: Stats::default(),
            until: f64::INFINITY,
            switches: Vec::new(),
            ramp: 0.0,
            fresh: 0,
            fixed: false,
            f: vec![0.0; n],
            jac: vec![vec![0.0; n]; n],
            q: vec![0.0; net.charges],
            dq: vec![vec![0.0; n]; net.charges],
            cn: net.charge_nodes(),
        };
        let mut old = t.limits.clone();
        net.eval(
            &x0, &mut old, true, 0.0, &mut t.f, &mut t.jac, &mut t.q, &mut t.dq,
        );
        t.limits = old;
        t.hist.push(Point {
            t: 0.0,
            x: x0,
            q: t.q.clone(),
        });
        Ok(t)
    }

    /// Steps to exactly `t_end` (each accepted step's ramp-node values passed to `each`).
    pub fn step_until(&mut self, t_end: f64, mut each: impl FnMut(&Self)) -> Result<(), String> {
        self.until = t_end;
        while self.time() < t_end - 1e-15 {
            self.step()?;
            each(self);
        }
        self.until = f64::INFINITY;
        Ok(())
    }

    /// Starts at zero with every held voltage rising linearly to its value over `ramp` seconds
    /// (a pseudo-transient start, for networks whose operating point has folds).
    pub fn powered_up(net: &'a Net, tol: Tolerance, h_max: f64, ramp: f64) -> Result<Self, String> {
        let mut t = Self::start(net, vec![0.0; net.nodes()], tol, h_max)?;
        t.ramp = ramp;
        Ok(t)
    }

    /// Forgets the integration history (after a switch's discontinuity) and starts again with a
    /// short step.
    pub fn restart(&mut self) {
        if let Some(last) = self.hist.pop() {
            self.hist.clear();
            self.hist.push(last);
        }
        if self.fixed {
            // On an audio-rate grid: one backward-Euler step of the full length.
            self.h = self.h_max;
            return;
        }
        self.h = 1e-12;
        // The steps across the discontinuity are taken alone, each a fresh start, so that
        // neither the rule nor the predictor reaches back across it.
        self.fresh = 4;
    }

    /// From now on, steps of exactly `h` with the truncation error unchecked (what a fixed-rate
    /// solve would take); a step whose Newton iteration fails is still retried shorter, and
    /// counted as rejected.
    pub fn fixed_step(&mut self, h: f64) {
        self.fixed = true;
        self.h_max = h;
        self.h = h;
        self.fresh = 0;
        self.tol.abs = f64::INFINITY;
        self.tol.rel = 0.0;
    }

    /// The network being solved (to switch its contacts between steps).
    pub fn net(&self) -> &Net {
        self.net
    }

    /// A node's voltage now, by index.
    pub fn at(&self, k: usize) -> f64 {
        self.hist.last().map_or(f64::NAN, |p| p.x[k])
    }
    pub fn ramp(&self) -> f64 {
        self.hist.last().map_or(0.0, |p| p.x[self.net.ramp])
    }
    pub fn voltage(&self, name: &str) -> Option<f64> {
        let i = self.net.names.iter().position(|s| s == name)?;
        self.hist.last().map(|p| p.x[i])
    }

    /// One accepted step (retrying shorter as needed). Returns (t0, v0, t1, v1) of the ramp.
    pub fn step(&mut self) -> Result<(f64, f64, f64, f64), String> {
        SWITCHES.with(|s| s.replace(self.switches.clone()));
        let r = self.step_inner();
        SWITCHES.with(|s| s.borrow_mut().clear());
        r
    }

    /// Opens or closes key contact `refdes` from the next step (and restarts the history).
    pub fn set_switch(&mut self, refdes: &str, closed: bool) -> Result<(), String> {
        let ordinal = self
            .net
            .switches
            .iter()
            .position(|(r, _)| r == refdes)
            .ok_or_else(|| format!("no key contact {refdes}"))?;
        if self.switches.is_empty() {
            self.switches = self
                .net
                .switches
                .iter()
                .map(|&(_, e)| matches!(self.net.elements[e], Element::S { closed: true, .. }))
                .collect();
        }
        self.switches[ordinal] = closed;
        self.restart();
        Ok(())
    }

    fn step_inner(&mut self) -> Result<(f64, f64, f64, f64), String> {
        let net = self.net;
        let n = net.nodes();
        loop {
            let h = self
                .h
                .min(self.h_max)
                .min(self.until - self.time())
                .max(H_MIN);
            let last = self.hist.last().ok_or("no state")?.clone();
            let order2 = self.hist.len() >= 2;
            // Gear coefficients: dq/dt = a0 q + a1 q1 + a2 q2.
            let (a0, a1, a2) = if order2 {
                let h1 = last.t - self.hist[self.hist.len() - 2].t;
                let r = h / h1;
                (
                    (1.0 + 2.0 * r) / ((1.0 + r) * h),
                    -(1.0 + r) / h,
                    r * r / ((1.0 + r) * h),
                )
            } else {
                (1.0 / h, -1.0 / h, 0.0)
            };
            let q2 = if order2 {
                self.hist[self.hist.len() - 2].q.clone()
            } else {
                vec![0.0; net.charges]
            };
            // Predictor: through the last three points (or two, or one).
            let mut pred = self.predict(last.t + h);
            let ramp = if self.ramp > 0.0 {
                ((last.t + h) / self.ramp).min(1.0)
            } else {
                1.0
            };
            for (v, fixed) in pred.iter_mut().zip(&net.fixed) {
                if let Some(f) = fixed {
                    *v = *f * ramp;
                }
            }
            let mut x = pred.clone();
            let mut lims = self.limits.clone();
            let mut first = false;
            let mut ok = false;
            for _ in 0..NEWTON_CAP {
                self.stats.newton += 1;
                let lim = net.eval(
                    &x,
                    &mut lims,
                    first,
                    self.sink,
                    &mut self.f,
                    &mut self.jac,
                    &mut self.q,
                    &mut self.dq,
                );
                first = false;
                let mut a = self.jac.clone();
                let mut b: Vec<f64> = self.f.clone();
                for (k, &(p, m)) in self.cn.iter().enumerate() {
                    let i = a0 * self.q[k] + a1 * last.q[k] + a2 * q2[k];
                    b[p] += i;
                    b[m] -= i;
                    for (col, d) in self.dq[k].iter().enumerate() {
                        let g = a0 * d;
                        if g != 0.0 {
                            a[p][col] += g;
                            a[m][col] -= g;
                        }
                    }
                }
                b.iter_mut().for_each(|v| *v = -*v);
                for i in 0..n {
                    if net.fixed[i].is_some() {
                        a[i].iter_mut().for_each(|v| *v = 0.0);
                        a[i][i] = 1.0;
                        b[i] = 0.0;
                    }
                }
                if !solve(&mut a, &mut b) {
                    break;
                }
                let mut small = true;
                for (xi, d) in x.iter_mut().zip(&b) {
                    if !d.is_finite() {
                        small = false;
                    }
                    if d.abs() > 1e-9 + 1e-9 * xi.abs() {
                        small = false;
                    }
                    *xi += d;
                }
                if x.iter().any(|v| !v.is_finite()) {
                    break;
                }
                if small && !lim {
                    ok = true;
                    break;
                }
            }
            if ok {
                // Charges at the solution (the limiting is inactive there).
                let mut l2 = lims.clone();
                net.eval(
                    &x,
                    &mut l2,
                    false,
                    self.sink,
                    &mut self.f,
                    &mut self.jac,
                    &mut self.q,
                    &mut self.dq,
                );
                // Every free node's current balance at the solution.
                let mut worst: f64 = 0.0;
                let mut r = self.f.clone();
                let mut size = vec![0.0; n];
                for (k, &(p, m)) in self.cn.iter().enumerate() {
                    let i = a0 * self.q[k] + a1 * last.q[k] + a2 * q2[k];
                    let s = (a0 * self.q[k]).abs() + (a1 * last.q[k]).abs() + (a2 * q2[k]).abs();
                    r[p] += i;
                    r[m] -= i;
                    size[p] += s;
                    size[m] += s;
                }
                for i in 0..n {
                    if net.fixed[i].is_none() {
                        worst = worst.max(r[i].abs() / (1.0 + 1e3 * size[i]));
                    }
                }
                if worst > 1e-9 {
                    return Err(format!(
                        "core step left {worst:e} A unbalanced at t {}",
                        last.t + h
                    ));
                }
                // Local truncation error, from the corrector's distance to the predictor.
                let err = if self.hist.len() >= 3 {
                    let mut e: f64 = 0.0;
                    for i in 0..n {
                        let scale = self.tol.abs + self.tol.rel * x[i].abs();
                        let ei = (x[i] - pred[i]).abs() / scale;
                        e = e.max(ei);
                    }
                    e / 3.0
                } else {
                    0.0
                };
                if err <= 1.0 {
                    let v0 = last.x[net.ramp];
                    self.hist.push(Point {
                        t: last.t + h,
                        x,
                        q: self.q.clone(),
                    });
                    if self.hist.len() > 3 {
                        self.hist.remove(0);
                    }
                    self.limits = lims;
                    self.stats.steps += 1;
                    if self.fresh > 0 {
                        self.fresh -= 1;
                        let p = self.hist.pop().ok_or("no state")?;
                        self.hist.clear();
                        self.hist.push(p);
                        self.h = h * 4.0;
                        let p = self.hist.last().ok_or("no state")?;
                        return Ok((last.t, last.x[net.ramp], p.t, p.x[net.ramp]));
                    }
                    let grow = if err > 0.0 {
                        (0.9 * err.powf(-1.0 / 3.0)).clamp(0.3, 2.0)
                    } else {
                        2.0
                    };
                    self.h = (h * grow).min(self.h_max);
                    let p = self.hist.last().ok_or("no state")?;
                    return Ok((last.t, v0, p.t, p.x[net.ramp]));
                }
                self.stats.rejected += 1;
                self.h = h * (0.9 * err.powf(-1.0 / 3.0)).clamp(0.1, 0.5);
            } else {
                self.stats.rejected += 1;
                self.h = h * 0.25;
            }
            if self.h < H_MIN {
                self.stats.capped += 1;
                return Err(format!(
                    "core solve failed at its shortest step, t {}",
                    self.time()
                ));
            }
        }
    }

    fn predict(&self, t: f64) -> Vec<f64> {
        let p = &self.hist;
        match p.len() {
            0 => Vec::new(),
            1 => p[0].x.clone(),
            2 => {
                let r = (t - p[1].t) / (p[1].t - p[0].t);
                p[1].x
                    .iter()
                    .zip(&p[0].x)
                    .map(|(a, b)| a + r * (a - b))
                    .collect()
            }
            _ => {
                let (t0, t1, t2) = (p[0].t, p[1].t, p[2].t);
                let l0 = (t - t1) * (t - t2) / ((t0 - t1) * (t0 - t2));
                let l1 = (t - t0) * (t - t2) / ((t1 - t0) * (t1 - t2));
                let l2 = (t - t0) * (t - t1) / ((t2 - t0) * (t2 - t1));
                (0..p[0].x.len())
                    .map(|i| l0 * p[0].x[i] + l1 * p[1].x[i] + l2 * p[2].x[i])
                    .collect()
            }
        }
    }
}

/// The steady cycle at one current: what the real-time core needs, and what is checked
/// against ngspice.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cycle {
    pub current: f64,
    /// The period, s.
    pub period: f64,
    /// The ramp's lowest and highest voltages, V, and the reset's duration ([`RISE`]), s.
    pub bottom: f64,
    pub top: f64,
    pub rise: f64,
    /// The ramp's fall between the two reference levels, V/s (`slope`), and the effective
    /// capacitance it gives, `current / slope`, F.
    pub slope: f64,
    pub capacitance: f64,
    /// The ideal sawtooth with the same period, slope and low-frequency content: it falls at
    /// `slope` to `threshold` and jumps to `threshold + slope * period` at once; the jump's
    /// instant is placed so the two waveforms' areas over the reset agree.
    pub threshold: f64,
    /// The event as the circuit makes it: from the ideal jump's instant to the ramp's return
    /// to its linear fall (`EVENT_OUT`), s, and the ramp's voltage there.
    pub event: f64,
    pub end: f64,
    /// The real ramp less the falling line it leaves at the ideal jump, V, at [`SHAPE`] even
    /// instants from [`SHAPE_PRE`] before the jump to [`SHAPE_POST`] after it (the reset's own
    /// waveform, for the shapers).
    pub shape: [f64; SHAPE],
    /// Cycles run and the last two periods' relative difference.
    pub cycles: usize,
    pub settled: f64,
    pub stats: Stats,
}

/// The levels between which the ramp is taken as linear, V: above the threshold where Q3
/// begins to conduct, below the top where the reset ends (VCO 1 and VCO 2 share them; the
/// cores' rails and dividers are the same).
pub const EVENT_IN: f64 = 7.80;
/// Points of a cycle's reset waveform ([`Cycle::shape`]) and its span before and after the ideal
/// jump, s (the reset rises in 1 to 2 us about the jump; 3 us after it the ramp is within 2 mV of
/// its line).
pub const SHAPE: usize = 41;
pub const SHAPE_PRE: f64 = 2e-6;
pub const SHAPE_POST: f64 = 3e-6;
pub const EVENT_OUT: f64 = 13.30;
/// The level whose crossings give the period, V.
pub const MID: f64 = 10.5;
/// The reset's duration is the time the ramp takes to rise from the first level to the
/// second (10 % and 90 % of its 6 V swing), V.
pub const RISE: (f64, f64) = (8.1, 12.9);

/// The start of a [`Boundary::Core`] network at `current`: the reset network's steady cycle where
/// its ramp falls through 12.5 V, every node it shares taken from there; the buffer's source
/// where its JFET's square law carries the source resistor's current, the cascode's source where
/// its square law carries `current` (its gate on ground), its drain the drain resistor's drop
/// below the ramp; each JFET's internal nodes at their terminals'.
pub fn core_start(net: &Net, current: f64, tol: Tolerance) -> Result<Vec<f64>, String> {
    let reset = Net::new(net.section, &net.calibration()?)?;
    let mut tr = Transient::new(&reset, current, 12.5, tol)?;
    let limit = 64.0 * reset.timing_c * 8.0 / current + 1e-3;
    let mut crossings = 0;
    // The ramp's time average over the last cycle (for a loaded core's coupling capacitor).
    let (mut area, mut span) = (0.0, 0.0);
    while tr.time() < limit {
        let (t0, v0, t1, v1) = tr.step()?;
        if crossings == 2 {
            area += 0.5 * (v0 + v1) * (t1 - t0);
            span += t1 - t0;
        }
        if v0 > 12.5 && v1 <= 12.5 {
            crossings += 1;
            if crossings == 3 {
                break;
            }
        }
    }
    if crossings < 3 {
        return Err("the reset network did not settle for the core's start".into());
    }
    let state = &tr.hist.last().ok_or("no state")?.x;
    let mut x: Vec<f64> = net.fixed.iter().map(|v| v.unwrap_or(f64::NAN)).collect();
    for (i, name) in net.names.iter().enumerate() {
        if let Some(j) = reset.names.iter().position(|r| r == name) {
            x[i] = state[j];
        }
    }
    let id = net.section.id();
    let parts = core_parts(net.section, &net.calibration()?)?;
    let [buffer, source_r, drain_r, cascode] = core_extra(net.section)?;
    let part = |name: &str| {
        parts
            .iter()
            .find(|p| p.refdes == name)
            .ok_or_else(|| format!("missing {name}"))
    };
    let ohms = |name: &str| match part(name)?.kind {
        Kind::R(r) => Ok(r),
        _ => Err(format!("{name} is not a resistor")),
    };
    let card = |name: &str| -> Result<&md::Jfet, String> {
        match part(name)?.kind {
            Kind::J(model) => md::JFETS
                .iter()
                .copied()
                .find(|m| m.name == model)
                .ok_or_else(|| format!("missing JFET card {model}")),
            _ => Err(format!("{name} is not a JFET")),
        }
    };
    let node = |name: &str| {
        net.names
            .iter()
            .position(|n| n == name)
            .ok_or_else(|| format!("missing node {name}"))
    };
    let ramp = x[net.ramp];
    // The buffer: beta R u^2 + u = V - VTO, u = V - VTO - source.
    let (b, rs) = (card(buffer)?, ohms(source_r)?);
    let br = b.beta * rs;
    let follow = |v: f64| {
        let u = (-1.0 + (1.0 + 4.0 * br * (v - b.vto)).sqrt()) / (2.0 * br);
        v - b.vto - u
    };
    let out = follow(ramp);
    x[node(&format!("{id}_buffer"))?] = out;
    if net.boundary == Boundary::Loaded {
        // The coupling capacitor at its periodic steady state: no mean current, so the saw
        // node's mean is the comparator's bias current through its resistor, and the capacitor
        // holds the buffer's mean less that.
        let (_, comparator) = load_parts(net.section)?;
        let (loaded, ib) = loaded_parts(net.section, &net.calibration()?)?;
        let [_, resistor] = load_parts(net.section)?.0;
        let r = match loaded
            .iter()
            .find(|p| p.refdes == resistor)
            .map(|p| &p.kind)
        {
            Some(Kind::R(r)) => *r,
            _ => return Err(format!("missing {resistor} ({comparator}'s input)")),
        };
        if span <= 0.0 {
            return Err("no cycle for the coupling capacitor's start".into());
        }
        let saw_mean = -ib * r;
        x[node(&format!("{id}_saw"))?] = out - (follow(area / span) - saw_mean);
    }
    // The cascode, its gate on ground.
    let c = card(cascode)?;
    let source = -(c.vto + (current / c.beta).sqrt());
    let drain = ramp - ohms(drain_r)? * current;
    x[node(&format!("{id}_sink_source"))?] = source;
    x[node(&format!("{id}_sink_drain"))?] = drain;
    for (inner, outer) in [
        (format!("{buffer}:source"), out),
        (format!("{buffer}:drain"), circuit::RAILS[2].1),
        (format!("{cascode}:source"), source),
        (format!("{cascode}:drain"), drain),
    ] {
        if let Ok(k) = node(&inner) {
            x[k] = outer;
        }
    }
    if let Some(k) = x.iter().position(|v| !v.is_finite()) {
        return Err(format!("no start for node {}", net.names[k]));
    }
    Ok(x)
}

/// Runs the core at `current` until two successive periods agree within `settle` (relative),
/// at most `max_cycles`, and measures its steady cycle. A [`Boundary::Core`] network starts from
/// [`core_start`], the reset network from its operating point with the ramp held at 12.5 V.
pub fn cycle(
    net: &Net,
    current: f64,
    tol: Tolerance,
    settle: f64,
    max_cycles: usize,
) -> Result<Cycle, String> {
    let mut tr = match net.boundary {
        Boundary::Reset => Transient::new(net, current, 12.5, tol)?,
        Boundary::Core | Boundary::Loaded => {
            Transient::from_state(net, current, core_start(net, current, tol)?, tol)?
        }
    };
    let cross =
        |t0: f64, v0: f64, t1: f64, v1: f64, level: f64| t0 + (t1 - t0) * (v0 - level) / (v0 - v1);
    let mut mids: Vec<f64> = Vec::new();
    let mut ins: Vec<f64> = Vec::new();
    let mut outs: Vec<f64> = Vec::new();
    // Ramp extremes and the area over [in, out] of the current reset.
    let (mut lo, mut lo_t, mut hi, mut hi_t) = (f64::INFINITY, 0.0, f64::NEG_INFINITY, 0.0);
    let mut area = 0.0;
    let mut in_event = false;
    let mut last = None;
    // The ramp through the event being made and through the last complete one.
    let mut samples: Vec<(f64, f64)> = Vec::new();
    let mut last_samples: Vec<(f64, f64)> = Vec::new();
    let limit = 4.0 * max_cycles as f64 * net.timing_c * 8.0 / current + 1e-3;
    while tr.time() < limit {
        let (t0, v0, t1, v1) = tr.step()?;
        if v0 > MID && v1 <= MID {
            mids.push(cross(t0, v0, t1, v1, MID));
        }
        if v0 > EVENT_IN && v1 <= EVENT_IN && !in_event {
            let t = cross(t0, v0, t1, v1, EVENT_IN);
            ins.push(t);
            if let Some(c) = settled_cycle(
                &mids,
                &ins,
                &outs,
                last,
                &last_samples,
                current,
                settle,
                max_cycles,
                &tr,
            )? {
                return Ok(c);
            }
            in_event = true;
            samples.clear();
            samples.push((t, EVENT_IN));
            samples.push((t1, v1));
            area = 0.5 * (EVENT_IN + v1) * (t1 - t);
            lo = v1;
            hi = v1;
            continue;
        }
        if in_event {
            samples.push((t1, v1));
            lo = lo.min(v1);
            hi = hi.max(v1);
            if v0 < RISE.0 && v1 >= RISE.0 {
                lo_t = cross(t0, v0, t1, v1, RISE.0);
            }
            if v0 < RISE.1 && v1 >= RISE.1 {
                hi_t = cross(t0, v0, t1, v1, RISE.1);
            }
            // Out once the ramp has risen past `EVENT_OUT` and falls through it again.
            if hi > EVENT_OUT && v0 > EVENT_OUT && v1 <= EVENT_OUT {
                let t = cross(t0, v0, t1, v1, EVENT_OUT);
                area += 0.5 * (v0 + EVENT_OUT) * (t - t0);
                outs.push(t);
                in_event = false;
                last = Some((lo, lo_t, hi, hi_t, area));
                // The step past EVENT_OUT is replaced by the crossing itself.
                samples.pop();
                samples.push((t, EVENT_OUT));
                std::mem::swap(&mut samples, &mut last_samples);
            } else {
                area += 0.5 * (v0 + v1) * (t1 - t0);
            }
        }
    }
    Err(format!("core did not settle at {current} A"))
}

#[allow(clippy::too_many_arguments)]
fn settled_cycle(
    mids: &[f64],
    ins: &[f64],
    outs: &[f64],
    last: Option<(f64, f64, f64, f64, f64)>,
    samples: &[(f64, f64)],
    current: f64,
    settle: f64,
    max_cycles: usize,
    tr: &Transient,
) -> Result<Option<Cycle>, String> {
    let k = mids.len();
    if k < 4 || outs.len() < 2 || ins.len() < 3 {
        return Ok(None);
    }
    let p1 = mids[k - 1] - mids[k - 2];
    let p0 = mids[k - 2] - mids[k - 3];
    let settled = (p1 / p0 - 1.0).abs();
    if settled > settle && k <= max_cycles {
        return Ok(None);
    }
    // The last complete reset: in at ins[-2], out at outs[-1]; the fall after it from
    // EVENT_OUT to EVENT_IN ends at ins[-1].
    let (t_in, t_out, t_next) = (ins[ins.len() - 2], outs[outs.len() - 1], ins[ins.len() - 1]);
    if !(t_in < t_out && t_out < t_next) {
        return Err("core events out of order".into());
    }
    let (lo, lo_t, hi, hi_t, area) = last.ok_or("no complete reset")?;
    let slope = (EVENT_OUT - EVENT_IN) / (t_next - t_out);
    let period = p1;
    let jump = slope * period;
    // Ideal: before = EVENT_IN - slope (t - t_in); after = before + jump. The area of
    // `before` over [t_in, t_out], then the jump's instant t_s from the areas' balance.
    let d = t_out - t_in;
    let before = EVENT_IN * d - 0.5 * slope * d * d;
    let t_s = t_out - (area - before) / jump;
    let threshold = EVENT_IN - slope * (t_s - t_in);
    // The real ramp through the reset, less the falling line it leaves at `t_s` (so from about
    // zero before the reset to the jump's height after it), from SHAPE_PRE before the ideal jump
    // to SHAPE_POST after it; the line itself before the event's samples begin.
    let event = t_out - t_s;
    let mut shape = [0.0; SHAPE];
    for (j, v) in shape.iter_mut().enumerate() {
        let t = t_s - SHAPE_PRE + (SHAPE_PRE + SHAPE_POST) * j as f64 / (SHAPE - 1) as f64;
        let line = EVENT_IN - slope * (t - t_in);
        let real = if samples.len() < 2 || t < samples[0].0 {
            line
        } else {
            let k = samples
                .partition_point(|p| p.0 < t)
                .clamp(1, samples.len() - 1);
            let ((t0, v0), (t1, v1)) = (samples[k - 1], samples[k]);
            if t1 > t0 {
                v0 + (v1 - v0) * (t - t0) / (t1 - t0)
            } else {
                v1
            }
        };
        *v = real - line;
    }
    Ok(Some(Cycle {
        current,
        period,
        bottom: lo,
        top: hi,
        rise: hi_t - lo_t,
        slope,
        capacitance: current / slope,
        threshold,
        event,
        end: EVENT_OUT,
        shape,
        cycles: k - 1,
        settled,
        stats: tr.stats,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_linear_ramp_falls_at_its_current() {
        let parts: Vec<_> = vco_reset::parts(Section::Vco1, &Calibration::REFERENCE_2026_11_06)
            .expect("parts")
            .into_iter()
            .filter(|p| matches!(p.kind, Kind::R(_) | Kind::C(_)))
            .collect();
        let net = Net::with_parts(Section::Vco1, &parts).expect("net");
        let mut tr = Transient::new(&net, 8e-5, 12.5, Tolerance::DEFAULT).expect("start");
        while tr.time() < 1e-5 {
            let s = tr.step().expect("step");
            assert!(s.3.is_finite());
        }
        let expected = 12.5 - 8e-5 * 10.0 - 8e-5 * tr.time() / 6.2e-9;
        assert!(tr.stats.rejected == 0);
        assert!(
            (tr.ramp() - expected).abs() < 1e-6,
            "{} {}",
            tr.ramp(),
            expected
        );
    }
}
