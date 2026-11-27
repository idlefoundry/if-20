//! FILTER TYPE REV 2 (the KLM-307's LM13600 filters) and either VCA at HI, written from their own
//! equations as the REV 1 model is ([`super::rev1`]): each block's linear network reduced once onto
//! its nonlinear devices' controls ([`super::lin`]), the trapezoidal rule, and Newton's method on
//! those controls alone with their analytic Jacobian.
//!
//! Two blocks, solved in turn each step:
//!
//! - **the high-pass** (IC-1): its two LM13600 sections as the kit's transconductance device on
//!   [`adapt::LM13600_OTA`] (`i_out = full(I_abc) tanh(v_d / 2 VT)`, the input pair's base currents
//!   `I_abc (1 +- tanh) / 2 beta_in`, its output resistance and capacitance), each section's
//!   Darlington buffer (Q12, Q13) linearised at the circuit's operating point, the PEAK amplifier
//!   (IC-2.a, its macromodel's linear part) and its two antiparallel strings of three 1S1555
//!   diodes (one control: identical diodes in series share the string's voltage in thirds, their
//!   series resistance a linear resistor), loaded by the low-pass's input (NODE 2, R19, R21, R22);
//! - **the low-pass and the VCA** (IC-3 with the KLM-307's Q3, Q4 and IC-5, or the early Q19
//!   stage): one block, as the VCA's transistors load LP OUT's divider (R38, R39 or R123, R121).
//!
//! Each filter's bias current comes from its exponential converter (the 2SA798 pair, the servo
//! IC-2.b or IC-4.b, R17 or R36, R18 or R37 and the two sections' bias pins), solved at DC from the
//! transcription's own cards and tabulated against the converter's base voltage (node 5 or 9) once
//! ([`Expo`]); the panel-side cutoff sum into that node (CUTOFF, the trim, the MG and EG depths and
//! the EXT CUTOFF jack's normal) is its exact Thevenin equivalent in closed form ([`ControlSum`]),
//! the base current the reference transistor draws from it included. Moving a control or a cutoff
//! knob costs a few table look-ups and allocates nothing.
//!
//! Prewarping: the trapezoidal rule maps a frequency `w` to `(2 / T) atan(w T / 2)`. A filter's
//! natural frequency is its sections' transconductance over its capacitors (`w0 = alpha full`),
//! so scaling the sections' output currents by `tan(w0 T / 2) / (w0 T / 2)` (as scaling C1 and C2,
//! or C4 and C5, the other way would) maps `w0` to itself at every bias, and under modulation, at
//! no cost. `alpha` is read once from the block's own linearisation.
//!
//! Newton's update is limited device by device ([`Devs::limit`]): each LM13600 section's input
//! difference to [`Options::limit`] (its `tanh` saturates well within it), the PEAK strings and the
//! VCA's junctions by SPICE's `pnjlim` up their exponentials, and the strings back down theirs by
//! the current their tangent predicts (Newton alone creeps down an exponential by about `n VT` an
//! iteration: a drive's edge swings a string by 2.4 V in a step). The guess is dropped for the last
//! solution after [`RETRY`] iterations only where Newton is not closing in.
//!
//! PEAK (VR19, VR22) and VOLUME move in real time by the exact Schur complement of their branches
//! on the pre-reduced blocks ([`PotBasis`]). Building is not for the audio thread; stepping, the
//! controls and the real-time panel allocate nothing.

// The step's loops index several arrays at once, written as their equations read.
#![allow(clippy::needless_range_loop)]

use super::lin::{Lin, Reduced};
use super::rev1::{self, CAP, Controls, Counters, DiodePair, Options, RETRY, Rate, Read, TOL};
use super::up::Up2;
use crate::adapt;
use crate::calibration::{self, Calibration};
use ms20_circuit::Panel;
use ms20_circuit::circuit::{Filters, Vca};
use ms20_circuit::devices as md;
use ms20_circuit::part::{Kind, POT_MIN, Part, Section};
use plugin_kit_circuit::dc::{Init, operating_point_with};
use plugin_kit_circuit::dev::{self, BjtP, DiodeP, OpIn, OtaP};
use plugin_kit_circuit::devices as kd;
use plugin_kit_circuit::la::{Lu, Mat};
use plugin_kit_circuit::net::Net;
use plugin_kit_circuit::over::Half;
use std::collections::HashMap;
use std::f64::consts::{PI, TAU};
use std::sync::{Arc, Mutex, OnceLock};

/// The sections the model is built from.
const SECTIONS: [Section; 3] = [Section::HighPass, Section::LowPass, Section::VcaOutput];

/// The circuit the REV 2 constructors without one build: [`calibration::DEFAULT`] with FILTER TYPE
/// REV 2 (the KLM-307's filters and VCA on 2026-11-23).
pub const DEFAULT: Calibration = calibration::DEFAULT.with_filters(Filters::Klm307);

/// The highest natural frequency a filter is prewarped at, Hz (as [`rev1::PREWARP_MAX`]).
pub const PREWARP_MAX: f64 = 20_000.0;

/// The model needs FILTER TYPE REV 2 (`Filters::Klm307`); it models either VCA.
fn check_calibration(cal: &Calibration) -> Result<(), String> {
    if cal.build.filters != Filters::Klm307 {
        return Err("the REV 2 HI model needs FILTER TYPE REV 2 (Filters::Klm307)".into());
    }
    Ok(())
}

fn check(c: &Controls) -> Result<(), String> {
    if [c.eg2_vcf, c.to_vcf, c.eg2_vca]
        .iter()
        .all(|v| v.is_finite())
    {
        Ok(())
    } else {
        Err("the filters' controls must be finite".into())
    }
}

// --- The cards, as the kit reads them ----------------------------------------------------------

fn kd_bjt(m: &md::Bjt) -> kd::Bjt {
    kd::Bjt {
        name: m.name,
        pnp: m.pnp,
        is: m.is,
        bf: m.bf,
        br: m.br,
        vaf: m.vaf,
        ikf: m.ikf,
        rb: m.rb,
        re: m.re,
        rc: m.rc,
        cje: m.cje,
        vje: m.vje,
        mje: m.mje,
        cjc: m.cjc,
        vjc: m.vjc,
        mjc: m.mjc,
        tf: m.tf,
        tr: m.tr,
        bv_eb: m.bv_eb,
    }
}

fn kd_diode(d: &md::Diode) -> kd::Diode {
    kd::Diode {
        name: d.name,
        is: d.is,
        n: d.n,
        rs: d.rs,
        cjo: d.cjo,
        tt: d.tt,
        bv: d.bv,
        ibv: d.ibv,
    }
}

fn kd_opamp(o: &md::OpAmp) -> kd::OpAmp {
    kd::OpAmp {
        name: o.name,
        a0: o.a0,
        gbw: o.gbw,
        sr: o.sr,
        vsat_pos: o.vsat_pos,
        vsat_neg: o.vsat_neg,
        rout: o.rout,
        ib: o.ib,
        sr_load: o.sr_load,
        clamp_g: adapt::OPAMP_CLAMP_G,
        clamp_knee: adapt::OPAMP_CLAMP_KNEE,
    }
}

fn bjt_card(name: &str) -> Result<&'static md::Bjt, String> {
    md::BJTS
        .iter()
        .chain(md::KLM307_BJTS)
        .copied()
        .find(|m| m.name == name)
        .ok_or_else(|| format!("no transistor card {name}"))
}

fn diode_card(name: &str) -> Result<&'static md::Diode, String> {
    md::DIODES
        .iter()
        .chain(md::KLM307_DIODES)
        .copied()
        .find(|m| m.name == name)
        .ok_or_else(|| format!("no diode card {name}"))
}

fn opamp_card(name: &str) -> Result<&'static md::OpAmp, String> {
    md::OPAMPS
        .iter()
        .copied()
        .find(|m| m.name == name)
        .ok_or_else(|| format!("no op-amp card {name}"))
}

// --- The transcription's parts -----------------------------------------------------------------

/// The parts of the three sections.
struct Parts<'a> {
    all: &'a [Part],
}

impl<'a> Parts<'a> {
    /// The part `name` (`R13`, or `ic1b.Q12` inside a package, or `IC2.a`, `Q1.A`, `J14.normal`)
    /// of `section`.
    fn get(&self, section: Section, name: &str) -> Result<&'a Part, String> {
        let (instance, refdes) = name.split_once('.').unwrap_or(("", name));
        self.all
            .iter()
            .find(|p| {
                p.section == section
                    && p.refdes.eq_ignore_ascii_case(refdes)
                    && p.instance.eq_ignore_ascii_case(instance)
            })
            .or_else(|| {
                self.all
                    .iter()
                    .find(|p| p.section == section && p.instance.is_empty() && p.refdes == name)
            })
            .ok_or_else(|| format!("no part {name} in {}", section.id()))
    }

    /// A resistor's (or link's) value.
    fn ohms(&self, section: Section, name: &str) -> Result<f64, String> {
        match self.get(section, name)?.kind {
            Kind::R(v) | Kind::Link(v) => Ok(v),
            _ => Err(format!("{name} is not a resistor")),
        }
    }

    /// A pot's or trimmer's (resistance, fraction) and its terminals (3, wiper, 1).
    fn pot(&self, section: Section, name: &str) -> Result<(f64, f64, [String; 3]), String> {
        let p = self.get(section, name)?;
        match p.kind {
            Kind::Pot { r, pos, .. } | Kind::Trim { r, pos } => Ok((
                r,
                pos,
                [p.nodes[0].clone(), p.nodes[1].clone(), p.nodes[2].clone()],
            )),
            _ => Err(format!("{name} is not a pot")),
        }
    }
}

/// The kit's element name for a part (`hp_ic1b_q12`), so internal nodes carry the kit's names.
fn element(p: &Part) -> String {
    let refdes = if p.instance.is_empty() {
        p.refdes.clone()
    } else {
        format!("{}_{}", p.instance, p.refdes)
    };
    let s: String = refdes
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect::<String>()
        .to_lowercase();
    format!("{}_{s}", p.section.id())
}

/// A linear part: resistors, links, capacitors, pots, trimmers and rheostats at their halves,
/// and op-amps as their macromodel's linear part (the input stage's `tanh` at its slope, the
/// clamps left out), as the kit builds them.
fn linear(l: &mut Lin, p: &Part) -> Result<(), String> {
    let n = &p.nodes;
    match p.kind {
        Kind::R(v) | Kind::Link(v) => l.r(&n[0], &n[1], v),
        Kind::C(v) | Kind::Ce(v) => l.c(&element(p), &n[0], &n[1], v),
        Kind::Pot { r, pos, .. } | Kind::Trim { r, pos } => {
            let (up, lo) = adapt::pot_halves(r, pos).map_err(|e| format!("{}: {e}", p.refdes))?;
            l.r(&n[0], &n[1], up);
            l.r(&n[1], &n[2], lo);
        }
        Kind::Rheostat { r, pos, .. } => {
            adapt::pot_halves(r, pos).map_err(|e| format!("{}: {e}", p.refdes))?;
            l.r(&n[0], &n[1], (r * pos).max(POT_MIN));
        }
        Kind::OpAmp(model) => {
            let card = opamp_card(model)?;
            let input = OpIn::new(&kd_opamp(card));
            let x = format!("x_{}#x", element(p));
            let (plus, minus, out) = (&n[0], &n[1], &n[2]);
            l.inj(plus, 0, -card.ib);
            l.inj(minus, 0, -card.ib);
            l.vccs(&x, "0", plus, minus, input.gm);
            l.r(&x, "0", card.a0 / input.gm);
            l.c(
                &format!("{}.Cx", element(p)),
                &x,
                "0",
                input.gm / (TAU * card.gbw),
            );
            l.vccs(out, "0", &x, out, 1.0 / card.rout);
        }
        _ => return Err(format!("{} is not a linear part", p.refdes)),
    }
    Ok(())
}

/// A transistor's series resistances to internal nodes named as the kit names them; returns
/// (collector, base, emitter) as the junctions see them.
fn internal(l: &mut Lin, p: &Part, m: &md::Bjt) -> [String; 3] {
    let el = element(p);
    let mut at = |node: &str, r: f64, tag: &str| {
        if r > 0.0 {
            let i = format!("q_{el}#{tag}");
            l.r(node, &i, r);
            i
        } else {
            node.to_string()
        }
    };
    [
        at(&p.nodes[0], m.rc, "collector"),
        at(&p.nodes[1], m.rb, "base"),
        at(&p.nodes[2], m.re, "emitter"),
    ]
}

/// A transistor whose junctions are Newton's controls: `[vbe, vbc]` (an NPN's sense: a PNP's
/// reversed, as the kit does) and its outputs `[ic, ib]` (with their charges' currents).
fn bjt_port(l: &mut Lin, p: &Part) -> Result<(BjtP, f64), String> {
    let Kind::Q(name) = p.kind else {
        return Err(format!("{} is not a transistor", p.refdes));
    };
    let m = bjt_card(name)?;
    let [c, b, e] = internal(l, p, m);
    let s = if m.pnp { -1.0 } else { 1.0 };
    if m.pnp {
        l.port(&e, &b);
        l.port(&c, &b);
    } else {
        l.port(&b, &e);
        l.port(&b, &c);
    }
    l.out(&[(&c, -s), (&e, s)]);
    l.out(&[(&b, -s), (&e, s)]);
    Ok((BjtP::new(&kd_bjt(m)), vcrit(dev::vt(), m.is)))
}

// --- The operating point -----------------------------------------------------------------------

/// The kit's network of the three sections (each LM13600 section's amplifier as
/// [`adapt::LM13600_OTA`]) with its operating point: the starting state, and the point the
/// Darlington buffers are linearised at.
#[derive(Debug, Clone)]
struct Point {
    net: Net,
    x: Vec<f64>,
    u: Vec<f64>,
    names: HashMap<String, usize>,
}

impl Point {
    fn new(typed: &[Part], controls: Controls, input: f64) -> Result<Point, String> {
        let mut parts = adapt::parts_with(typed, adapt::Lm13600::Ota)?;
        let sources = ["mixed", "eg2_vcf", "to_vcf", "eg2_vca"];
        let inputs: Vec<String> = sources
            .iter()
            .map(|s| adapt::drive(&mut parts, s))
            .collect();
        let names: Vec<&str> = inputs.iter().map(String::as_str).collect();
        let net = Net::build(&parts, &adapt::opts(&names), &adapt::circuit());
        let u = vec![
            1.0,
            input,
            controls.eg2_vcf,
            controls.to_vcf,
            controls.eg2_vca,
        ];
        let op = operating_point_with(&net, &u, Init::Junctions)?;
        if op.x.iter().any(|v| !v.is_finite()) {
            return Err("non-finite operating point".into());
        }
        let names = net
            .names
            .iter()
            .enumerate()
            .map(|(i, n)| (n.clone(), i))
            .collect();
        Ok(Point {
            net,
            x: op.x,
            u,
            names,
        })
    }

    /// A node's voltage (ground, the rails and the sources included).
    fn v(&self, name: &str) -> Result<f64, String> {
        if name == "0" {
            return Ok(0.0);
        }
        if let Some(&(_, v)) = ms20_circuit::circuit::RAILS
            .iter()
            .find(|(n, _)| *n == name)
        {
            return Ok(v);
        }
        if let Some(k) = self.net.input(name) {
            return Ok(self.u[k]);
        }
        self.names
            .get(name)
            .map(|&i| self.x[i])
            .ok_or_else(|| format!("no node {name} at the operating point"))
    }

    fn form(&self, lin: &plugin_kit_circuit::net::Lin) -> Vec<(String, f64)> {
        let mut t: Vec<(String, f64)> = lin
            .x
            .iter()
            .map(|&(i, c)| (self.net.names[i].clone(), c))
            .collect();
        for &(k, c) in &lin.u {
            if k == 0 {
                t.push(("1".into(), c));
            } else {
                t.push((self.net.inputs[k].clone(), c));
            }
        }
        t
    }

    /// The device of `part` (and `role`) linearised at the operating point into `l` (its static
    /// outputs as transconductances and a constant current); returns its charges' Jacobian.
    fn linearise(&self, l: &mut Lin, part: &Part, role: &str) -> Result<LinearDevice, String> {
        let refdes = if part.instance.is_empty() {
            part.refdes.clone()
        } else {
            format!("{}_{}", part.instance, part.refdes)
        };
        let e = self
            .net
            .elems
            .iter()
            .find(|e| {
                e.section == part.section.id()
                    && e.refdes.eq_ignore_ascii_case(&refdes)
                    && e.role.0 == role
            })
            .ok_or_else(|| format!("no element {refdes} in the kit's network"))?;
        let (nv, ns, nq) = e.dev.shape();
        let v0: Vec<f64> = e.ctrl.iter().map(|c| c.eval(&self.x, &self.u)).collect();
        let (mut out, mut jac) = (vec![0.0; ns + nq], vec![0.0; (ns + nq) * nv]);
        e.dev.eval(&v0, &mut out, &mut jac);
        let forms: Vec<Vec<(String, f64)>> = e.ctrl.iter().map(|c| self.form(c)).collect();
        for j in 0..ns {
            for &(node, coef) in &e.inj[j] {
                let to = self.net.names[node].clone();
                let mut constant = out[j];
                for k in 0..nv {
                    constant -= jac[j * nv + k] * v0[k];
                }
                l.inj(&to, 0, coef * constant);
                for k in 0..nv {
                    let g = coef * jac[j * nv + k];
                    for (name, a) in &forms[k] {
                        if name == "1" {
                            l.inj(&to, 0, g * a);
                        } else {
                            l.vccs(&to, "0", name, "0", g * a);
                        }
                    }
                }
            }
        }
        Ok(LinearDevice {
            dcharge: jac[ns * nv..].to_vec(),
            nv,
        })
    }
}

struct LinearDevice {
    dcharge: Vec<f64>,
    nv: usize,
}

// --- The exponential converter -----------------------------------------------------------------

/// Which filter's converter and cutoff sum: its parts by reference.
struct ExpoDef {
    q: &'static str,
    r_base: &'static str,
    r_emitter: &'static str,
    r_ref: &'static str,
    r_sum: &'static str,
    d: &'static str,
    c: &'static str,
    servo: &'static str,
    r_out: &'static str,
    r_abc: &'static str,
    trim: &'static str,
    mg: &'static str,
    cut: &'static str,
    eg: &'static str,
    link: &'static str,
}

const HP_EXPO: ExpoDef = ExpoDef {
    q: "Q1",
    r_base: "R13",
    r_emitter: "R14",
    r_ref: "R16",
    r_sum: "R15",
    d: "D7",
    c: "C3",
    servo: "IC2.b",
    r_out: "R17",
    r_abc: "R18",
    trim: "VR7",
    mg: "VR18",
    cut: "VR20",
    eg: "VR17",
    link: "J14.normal",
};

const LP_EXPO: ExpoDef = ExpoDef {
    q: "Q2",
    r_base: "R32",
    r_emitter: "R33",
    r_ref: "R35",
    r_sum: "R34",
    d: "D14",
    c: "C6",
    servo: "IC4.b",
    r_out: "R36",
    r_abc: "R37",
    trim: "VR8",
    mg: "VR23",
    cut: "VR21",
    eg: "VR24",
    link: "J21.normal",
};

/// The panel-side cutoff sum into the converter's base (node 5 or 9) as its exact Thevenin
/// equivalent: CUTOFF (VR20, VR21) between the rails through RCUT_SUM, the trim (VR7, VR8)
/// through RFCA_SUM, the MG depth (VR18, VR23) from TO VCF through RMG_SUM, the EG depth (VR17,
/// VR24) from EG2 through the jack's normal and REG_SUM, and R15 (R34) to ground.
#[derive(Debug, Clone, Copy)]
pub struct ControlSum {
    g_ground: f64,
    g_trim: f64,
    i_trim: f64,
    r_cut: f64,
    r_cut_sum: f64,
    r_eg: f64,
    r_eg_link: f64,
    r_eg_sum: f64,
    r_mg: f64,
    r_mg_sum: f64,
    vp: f64,
    vn: f64,
}

/// A cutoff sum at a panel: `v = v0 + k_eg eg2_vcf + k_mg to_vcf` behind `r` ohm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Thevenin {
    pub r: f64,
    pub v0: f64,
    pub k_eg: f64,
    pub k_mg: f64,
}

impl ControlSum {
    fn from_parts(parts: &Parts, section: Section, e: &ExpoDef) -> Result<ControlSum, String> {
        let rail = |n: &str| -> Result<f64, String> {
            ms20_circuit::circuit::RAILS
                .iter()
                .find(|(r, _)| *r == n)
                .map(|&(_, v)| v)
                .ok_or_else(|| format!("{n} is not a rail"))
        };
        let (r_trim, trim_pos, tn) = parts.pot(section, e.trim)?;
        let (vp, vn) = (rail(&tn[0])?, rail(&tn[2])?);
        let (r_cut, _, cn) = parts.pot(section, e.cut)?;
        if rail(&cn[0])? != vp || rail(&cn[2])? != vn {
            return Err("CUTOFF is not between the trim's rails".into());
        }
        let (r_mg, _, mn) = parts.pot(section, e.mg)?;
        let (r_eg, _, en) = parts.pot(section, e.eg)?;
        if mn[0] != "to_vcf" || mn[2] != "0" || en[2] != "0" {
            return Err("the depth pots are not as the KLM-307 drawing has them".into());
        }
        let link = parts.get(section, e.link)?;
        if !(link.nodes.iter().any(|n| n == "eg2_vcf") && link.nodes.iter().any(|n| *n == en[0])) {
            return Err("the EXT CUTOFF jack's normal is not EG2's".into());
        }
        let (up, lo) = adapt::pot_halves(r_trim, trim_pos)?;
        let g_tw = 1.0 / up + 1.0 / lo;
        let v_tw = (vp / up + vn / lo) / g_tw;
        let g_trim = 1.0 / (1.0 / g_tw + parts.ohms(section, "RFCA_SUM")?);
        Ok(ControlSum {
            g_ground: 1.0 / parts.ohms(section, e.r_sum)?,
            g_trim,
            i_trim: g_trim * v_tw,
            r_cut,
            r_cut_sum: parts.ohms(section, "RCUT_SUM")?,
            r_eg,
            r_eg_link: parts.ohms(section, e.link)?,
            r_eg_sum: parts.ohms(section, "REG_SUM")?,
            r_mg,
            r_mg_sum: parts.ohms(section, "RMG_SUM")?,
            vp,
            vn,
        })
    }

    /// The sum's Thevenin equivalent at `(cutoff, eg_depth, mod_depth)`: about 20 operations, no
    /// allocation.
    #[inline]
    pub fn thevenin(&self, cutoff: f64, eg_depth: f64, mod_depth: f64) -> Result<Thevenin, String> {
        let (cu, cl) = adapt::pot_halves(self.r_cut, cutoff)?;
        let g_cw = 1.0 / cu + 1.0 / cl;
        let v_cw = (self.vp / cu + self.vn / cl) / g_cw;
        let g_cut = 1.0 / (1.0 / g_cw + self.r_cut_sum);
        let (eu, el) = adapt::pot_halves(self.r_eg, eg_depth)?;
        let eh = eu + self.r_eg_link;
        let g_eg = 1.0 / (eh * el / (eh + el) + self.r_eg_sum);
        let a_eg = el / (eh + el);
        let (mu, ml) = adapt::pot_halves(self.r_mg, mod_depth)?;
        let g_mg = 1.0 / (mu * ml / (mu + ml) + self.r_mg_sum);
        let a_mg = ml / (mu + ml);
        let r = 1.0 / (self.g_ground + self.g_trim + g_cut + g_eg + g_mg);
        Ok(Thevenin {
            r,
            v0: (self.i_trim + g_cut * v_cw) * r,
            k_eg: g_eg * a_eg * r,
            k_mg: g_mg * a_mg * r,
        })
    }
}

/// A smooth function on a uniform grid as values and slopes (cubic Hermite between them, straight
/// beyond the ends).
#[derive(Debug, Clone)]
struct Table {
    v0: f64,
    h: f64,
    rows: Vec<(f64, f64)>,
}

impl Table {
    #[inline]
    fn eval(&self, v: f64) -> (f64, f64) {
        let n = self.rows.len();
        let x = (v - self.v0) / self.h;
        if x <= 0.0 {
            let (y, d) = self.rows[0];
            return (y + d * (v - self.v0), d);
        }
        if x >= (n - 1) as f64 {
            let (y, d) = self.rows[n - 1];
            return (y + d * (v - self.v0 - (n - 1) as f64 * self.h), d);
        }
        let i = (x as usize).min(n - 2);
        let t = x - i as f64;
        let ((y0, d0), (y1, d1)) = (self.rows[i], self.rows[i + 1]);
        let h = self.h;
        let (t2, t3) = (t * t, t * t * t);
        let y = (2.0 * t3 - 3.0 * t2 + 1.0) * y0
            + (t3 - 2.0 * t2 + t) * h * d0
            + (-2.0 * t3 + 3.0 * t2) * y1
            + (t3 - t2) * h * d1;
        let dy = ((6.0 * t2 - 6.0 * t) * y0
            + (3.0 * t2 - 4.0 * t + 1.0) * h * d0
            + (-6.0 * t2 + 6.0 * t) * y1
            + (3.0 * t2 - 2.0 * t) * h * d1)
            / h;
        (y, dy)
    }
}

/// The converter's grid: its base voltage from -0.8 to 1.2 V, a millivolt apart (the bias
/// current's logarithm interpolated within 1e-10).
const EXPO_LO: f64 = -0.8;
const EXPO_HI: f64 = 1.2;
const EXPO_STEP: f64 = 1e-3;

/// One filter's exponential converter: the bias current each LM13600 section takes, and the base
/// current the reference half sends into node 5 (9), against that node's voltage, both solved at
/// DC from the cards (the servo op-amp with its clamp), and the cutoff sum feeding the node.
/// Deterministic per-(calibration, section) exponential-converter lookup tables (independent of
/// panel pots, controls, and sample rate).
#[derive(Debug, Clone)]
pub(super) struct ExpoTables {
    ln_id: Table,
    i_in: Table,
}

impl ExpoTables {
    pub(super) fn encode(&self, out: &mut Vec<u8>) {
        use super::precomputed as pc;
        for t in [&self.ln_id, &self.i_in] {
            pc::put_f64(out, t.v0);
            pc::put_f64(out, t.h);
            pc::put_u32(out, t.rows.len() as u32);
            for &(y, d) in &t.rows {
                pc::put_f64(out, y);
                pc::put_f64(out, d);
            }
        }
    }

    pub(super) fn decode(cur: &mut &[u8]) -> Result<Self, String> {
        use super::precomputed as pc;
        let mut decode_table = || -> Result<Table, String> {
            let v0 = pc::get_f64(cur)?;
            let h = pc::get_f64(cur)?;
            let n = pc::get_u32(cur)? as usize;
            let mut rows = Vec::with_capacity(n);
            for _ in 0..n {
                let y = pc::get_f64(cur)?;
                let d = pc::get_f64(cur)?;
                rows.push((y, d));
            }
            Ok(Table { v0, h, rows })
        };
        let ln_id = decode_table()?;
        let i_in = decode_table()?;
        Ok(Self { ln_id, i_in })
    }
}

type ExpoCacheEntries = Vec<(Calibration, Section, Arc<ExpoTables>)>;

fn expo_cache() -> &'static Mutex<ExpoCacheEntries> {
    static CACHE: OnceLock<Mutex<ExpoCacheEntries>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(Vec::new()))
}

pub(super) fn install_expo_tables(
    cal: &Calibration,
    section: Section,
    tables: Arc<ExpoTables>,
) -> Result<(), String> {
    let mut guard = expo_cache()
        .lock()
        .map_err(|_| "rev2 expo cache poisoned")?;
    if let Some(slot) = guard
        .iter_mut()
        .find(|(c, sec, _)| c == cal && *sec == section)
    {
        slot.2 = tables;
    } else {
        guard.push((*cal, section, tables));
    }
    Ok(())
}

pub(super) fn shared_expo_tables(
    cal: &Calibration,
    section: Section,
) -> Result<Arc<ExpoTables>, String> {
    let rev2_cal = cal.with_filters(Filters::Klm307);
    {
        let guard = expo_cache()
            .lock()
            .map_err(|_| "rev2 expo cache poisoned")?;
        if let Some((_, _, t)) = guard
            .iter()
            .find(|(c, sec, _)| c == &rev2_cal && *sec == section)
        {
            return Ok(Arc::clone(t));
        }
    }
    let panel = Panel::default();
    let typed = rev2_cal.parts(&SECTIONS, &panel)?;
    let parts = Parts { all: &typed };
    let point = Point::new(&typed, Controls::default(), 0.0)?;
    let e = if section == Section::HighPass {
        &HP_EXPO
    } else {
        &LP_EXPO
    };
    let tables = Expo::compute_tables(&parts, section, e, &point)?;
    let arc = Arc::new(tables);
    let mut guard = expo_cache()
        .lock()
        .map_err(|_| "rev2 expo cache poisoned")?;
    if let Some((_, _, existing)) = guard
        .iter()
        .find(|(c, sec, _)| c == &rev2_cal && *sec == section)
    {
        return Ok(Arc::clone(existing));
    }
    guard.push((rev2_cal, section, Arc::clone(&arc)));
    Ok(arc)
}

/// Pre-warms both process-wide REV 2 exponential-converter tables (HP + LP) for `cal`.
pub fn warm_shared_tables(cal: &Calibration) -> Result<(), String> {
    let rev2_cal = cal.with_filters(Filters::Klm307);
    let _ = shared_expo_tables(&rev2_cal, Section::HighPass)?;
    let _ = shared_expo_tables(&rev2_cal, Section::LowPass)?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct Expo {
    tables: Arc<ExpoTables>,
    sum: ControlSum,
    th: Thevenin,
}

/// The converter's network at DC, its base node held: Q1.A and Q1.B (`[veb, vcb]` each), D7, the
/// two sections' bias diodes (one control), the servo's clamp.
struct ExpoNet {
    r: Reduced,
    q: [BjtP; 2],
    d: DiodeP,
    bias: DiodeP,
    vsat: (f64, f64),
    clamp: (f64, f64),
    input: OpIn,
}

impl ExpoNet {
    const P: usize = 8;

    fn build(
        parts: &Parts,
        s: Section,
        e: &ExpoDef,
    ) -> Result<(ExpoNet, Lin, String, Aliases), String> {
        let sum = parts.get(s, e.r_sum)?.nodes[0].clone();
        let mut l = Lin::new(&[sum.as_str()]);
        l.fixed("vp", 15.0);
        l.fixed("vn", -15.0);
        for name in [e.r_base, e.r_emitter, e.r_ref, e.r_out, e.r_abc, e.c] {
            linear(&mut l, parts.get(s, name)?)?;
        }
        let qa = bjt_port(&mut l, parts.get(s, &format!("{}.A", e.q))?)?.0;
        let qb = bjt_port(&mut l, parts.get(s, &format!("{}.B", e.q))?)?.0;
        if parts.get(s, &format!("{}.B", e.q))?.nodes[1] != sum {
            return Err("the reference half's base is not the cutoff sum".into());
        }
        let dp = parts.get(s, e.d)?;
        let Kind::D(dname) = dp.kind else {
            return Err(format!("{} is not a diode", e.d));
        };
        let dcard = diode_card(dname)?;
        let di = format!("{}#rs", element(dp));
        l.r(&dp.nodes[0], &di, dcard.rs.max(1e-3));
        l.port(&di, &dp.nodes[1]);
        l.out(&[(&di, -1.0), (&dp.nodes[1], 1.0)]);
        // The two sections' bias pins (each the OTA's diode from the pin to V-), in parallel.
        let abc = parts.get(s, e.r_abc)?.nodes[0].clone();
        l.port(&abc, "vn");
        l.out(&[(&abc, -1.0)]);
        // The servo as the kit's op-amp: its input stage's `tanh` (it saturates where the
        // converter's current outruns R14's reach) and its clamp on its internal node.
        let servo = parts.get(s, e.servo)?;
        let Kind::OpAmp(model) = servo.kind else {
            return Err(format!("{} is not an op-amp", e.servo));
        };
        let card = opamp_card(model)?;
        let input = OpIn::new(&kd_opamp(card));
        let x = format!("x_{}#x", element(servo));
        let (plus, minus, out) = (&servo.nodes[0], &servo.nodes[1], &servo.nodes[2]);
        l.inj(plus, 0, -card.ib);
        l.inj(minus, 0, -card.ib);
        l.r(&x, "0", card.a0 / input.gm);
        l.c(
            &format!("{}.Cx", element(servo)),
            &x,
            "0",
            input.gm / (TAU * card.gbw),
        );
        l.vccs(out, "0", &x, out, 1.0 / card.rout);
        l.port(&x, "0");
        l.out(&[(&x, -1.0)]);
        l.port(plus, minus);
        l.out(&[(&x, 1.0)]);
        let r = l
            .reduce(0.0)
            .map_err(|err| format!("{} converter: {err}", s.id()))?;
        Ok((
            ExpoNet {
                r,
                q: [qa, qb],
                d: DiodeP::new(&kd_diode(dcard), adapt::RELTOL),
                bias: OtaP::new(&adapt::LM13600_OTA).diode,
                vsat: (15.0 - card.vsat_pos, -15.0 + card.vsat_neg),
                clamp: (adapt::OPAMP_CLAMP_G, adapt::OPAMP_CLAMP_KNEE),
                input,
            },
            l,
            sum,
            vec![(di, dp.nodes[0].clone())],
        ))
    }

    /// The devices' static outputs and Jacobian at `p`.
    fn eval(&self, p: &[f64]) -> (Vec<f64>, Vec<[f64; 8]>) {
        let mut y = vec![0.0; 8];
        let mut f = vec![[0.0; 8]; 8];
        for k in 0..2 {
            let (mut out, mut jac) = ([0.0; 4], [0.0; 8]);
            self.q[k].eval(&p[2 * k..2 * k + 2], &mut out, &mut jac);
            y[2 * k] = out[0];
            y[2 * k + 1] = out[1];
            f[2 * k][2 * k] = jac[0];
            f[2 * k][2 * k + 1] = jac[1];
            f[2 * k + 1][2 * k] = jac[2];
            f[2 * k + 1][2 * k + 1] = jac[3];
        }
        let (mut out, mut jac) = ([0.0; 2], [0.0; 2]);
        self.d.eval(&p[4..5], &mut out, &mut jac);
        y[4] = out[0];
        f[4][4] = jac[0];
        self.bias.eval(&p[5..6], &mut out, &mut jac);
        y[5] = 2.0 * out[0];
        f[5][5] = 2.0 * jac[0];
        let (g, knee) = self.clamp;
        let (hi, lo) = (p[6] - self.vsat.0, self.vsat.1 - p[6]);
        y[6] = g * (softplus(hi, knee) - softplus(lo, knee));
        f[6][6] = g * (softplus_d(hi, knee) + softplus_d(lo, knee));
        let OpIn { gm, imax } = self.input;
        let t = (gm * p[7] / imax).tanh();
        y[7] = imax * t;
        f[7][7] = gm * (1.0 - t * t);
        (y, f)
    }

    /// The DC solution at base voltage `v` from `p` (Newton's method, each update held to 50 mV),
    /// and the bias current's and the base current's slopes in `v`.
    fn solve(&self, v: f64, p: &mut [f64; 8]) -> Result<(f64, f64, f64, f64), String> {
        let n = Self::P;
        let u = [1.0, v];
        let mut p0 = [0.0; 8];
        for i in 0..n {
            p0[i] = self.r.bp[(i, 0)] * u[0] + self.r.bp[(i, 1)] * u[1];
        }
        let mut last = f64::NAN;
        for _ in 0..400 {
            let (y, f) = self.eval(p);
            let mut r = vec![0.0; n];
            let mut jm = Mat::zeros(n, n);
            for i in 0..n {
                let mut s = p[i] - p0[i];
                for l in 0..n {
                    s -= self.r.k[(i, l)] * y[l];
                }
                r[i] = s;
                for j in 0..n {
                    let mut a = if i == j { 1.0 } else { 0.0 };
                    for l in 0..n {
                        a -= self.r.k[(i, l)] * f[l][j];
                    }
                    jm[(i, j)] = a;
                }
            }
            let lu = Lu::new(&jm);
            let d = lu.solve(&r);
            let big = d.iter().fold(0.0f64, |m, x| m.max(x.abs()));
            if !big.is_finite() {
                return Err(format!("converter: non-finite at {v} V"));
            }
            let scale = if big > 0.05 { 0.05 / big } else { 1.0 };
            for i in 0..n {
                p[i] -= scale * d[i];
            }
            // The junctions' updates, to the solve's rounding: R18's 10 Mohm and the servo's gain
            // of a hundred thousand leave a floor of about 1e-9 to 1e-8 V (4e-7 of the bias
            // current at most), so the solve ends there or once the updates stop shrinking below
            // 1e-7 V; the servo's internal node is held looser.
            let junctions = d[..6].iter().fold(0.0f64, |m, x| m.max(x.abs()));
            let stalled = junctions < 1e-7 && junctions > 0.5 * last;
            last = junctions;
            if (junctions < 1e-9 || stalled) && d[6].abs() < 1e-4 && d[7].abs() < 1e-9 {
                let (y, f) = self.eval(p);
                // dp/dv = (I - K F)^-1 Bp[:, 1]; dy = F dp.
                let mut jm = Mat::zeros(n, n);
                for i in 0..n {
                    for j in 0..n {
                        let mut a = if i == j { 1.0 } else { 0.0 };
                        for l in 0..n {
                            a -= self.r.k[(i, l)] * f[l][j];
                        }
                        jm[(i, j)] = a;
                    }
                }
                let rhs: Vec<f64> = (0..n).map(|i| self.r.bp[(i, 1)]).collect();
                let dp = Lu::new(&jm).solve(&rhs);
                let dy = |row: usize| (0..n).map(|j| f[row][j] * dp[j]).sum::<f64>();
                return Ok((0.5 * y[5], 0.5 * dy(5), y[3], dy(3)));
            }
        }
        Err(format!(
            "converter: no convergence at {v} V (last update {last:e} V, {p:?})"
        ))
    }
}

fn softplus(z: f64, k: f64) -> f64 {
    z.max(0.0) + k * libm::log1p(libm::exp(-(z.abs()) / k))
}

fn softplus_d(z: f64, k: f64) -> f64 {
    let e = libm::exp(-(z.abs()) / k);
    if z >= 0.0 {
        1.0 / (1.0 + e)
    } else {
        e / (1.0 + e)
    }
}

impl Expo {
    fn compute_tables(
        parts: &Parts,
        s: Section,
        e: &ExpoDef,
        point: &Point,
    ) -> Result<ExpoTables, String> {
        let (net, l, sum, aliases) = ExpoNet::build(parts, s, e)?;
        // Start where the operating point has it.
        let mut p0 = [0.0; 8];
        for (i, (a, k)) in l.port_nodes.iter().enumerate() {
            p0[i] = v_at(point, &aliases, a)? - v_at(point, &aliases, k)?;
        }
        let v_op = point.v(&sum)?;
        let n = ((EXPO_HI - EXPO_LO) / EXPO_STEP).round() as usize + 1;
        let grid = |i: usize| EXPO_LO + i as f64 * EXPO_STEP;
        let i0 = (((v_op - EXPO_LO) / EXPO_STEP).round().max(0.0) as usize).min(n - 1);
        let mut rows = vec![(0.0, 0.0, 0.0, 0.0); n];
        // Continuation from the operating point to the grid point, then each way along it.
        let walk = |from: f64, to: f64, p: &mut [f64; 8]| -> Result<(f64, f64, f64, f64), String> {
            let mut steps = 1;
            loop {
                let mut q = *p;
                let mut last = Err(String::new());
                let mut ok = true;
                for j in 1..=steps {
                    let v = from + (to - from) * j as f64 / steps as f64;
                    last = net.solve(v, &mut q);
                    if last.is_err() {
                        ok = false;
                        break;
                    }
                }
                if ok {
                    *p = q;
                    return last;
                }
                steps *= 2;
                if steps > 256 {
                    return last;
                }
            }
        };
        let mut p = p0;
        rows[i0] = walk(v_op, grid(i0), &mut p)?;
        let start = p;
        for i in i0 + 1..n {
            rows[i] = walk(grid(i - 1), grid(i), &mut p)?;
        }
        p = start;
        for i in (0..i0).rev() {
            rows[i] = walk(grid(i + 1), grid(i), &mut p)?;
        }
        if rows
            .iter()
            .any(|r| r.0.is_nan() || r.0 <= 0.0 || ![r.1, r.2, r.3].iter().all(|v| v.is_finite()))
        {
            return Err(format!("{} converter: a non-positive bias current", s.id()));
        }
        Ok(ExpoTables {
            ln_id: Table {
                v0: EXPO_LO,
                h: EXPO_STEP,
                rows: rows.iter().map(|r| (r.0.ln(), r.1 / r.0)).collect(),
            },
            i_in: Table {
                v0: EXPO_LO,
                h: EXPO_STEP,
                rows: rows.iter().map(|r| (r.2, r.3)).collect(),
            },
        })
    }

    fn new(
        cal: &Calibration,
        parts: &Parts,
        s: Section,
        e: &ExpoDef,
        point: &Point,
        panel: &Panel,
    ) -> Result<Expo, String> {
        let cached = {
            let guard = expo_cache()
                .lock()
                .map_err(|_| "rev2 expo cache poisoned")?;
            guard
                .iter()
                .find(|(c, sec, _)| c == cal && *sec == s)
                .map(|(_, _, t)| Arc::clone(t))
        };
        let tables = match cached {
            Some(t) => t,
            None => {
                let t = Arc::new(Self::compute_tables(parts, s, e, point)?);
                let mut guard = expo_cache()
                    .lock()
                    .map_err(|_| "rev2 expo cache poisoned")?;
                if let Some((_, _, existing)) =
                    guard.iter().find(|(c, sec, _)| c == cal && *sec == s)
                {
                    Arc::clone(existing)
                } else {
                    guard.push((*cal, s, Arc::clone(&t)));
                    t
                }
            }
        };
        let sumc = ControlSum::from_parts(parts, s, e)?;
        let f = if s == Section::HighPass {
            &panel.high_pass
        } else {
            &panel.low_pass
        };
        Ok(Expo {
            tables,
            th: sumc.thevenin(f.cutoff, f.eg_depth, f.modulation_depth)?,
            sum: sumc,
        })
    }

    /// The converter's base voltage (node 5 or 9) at `controls`: the cutoff sum's Thevenin
    /// voltage less what the reference half's base current drops across its resistance.
    #[inline]
    pub fn base(&self, c: &Controls) -> f64 {
        let th = &self.th;
        let vth = th.v0 + th.k_eg * c.eg2_vcf + th.k_mg * c.to_vcf;
        let mut v = vth;
        for _ in 0..6 {
            let (i, di) = self.tables.i_in.eval(v);
            let g = v - vth - th.r * i;
            let dv = g / (1.0 - th.r * di);
            v -= dv;
            if dv.abs() < 1e-13 {
                break;
            }
        }
        v
    }

    /// The bias current each LM13600 section takes at `controls`, A.
    #[inline]
    pub fn id(&self, c: &Controls) -> f64 {
        self.tables.ln_id.eval(self.base(c)).0.exp()
    }

    /// The cutoff sum now.
    pub fn thevenin(&self) -> Thevenin {
        self.th
    }
}

// --- The devices -------------------------------------------------------------------------------

/// A block's devices: outputs `y` at controls `p` and `dy/dp` (rows of outputs).
pub trait Devs<const P: usize, const Y: usize> {
    /// Each output row's nonzero columns (first, count).
    fn cols(&self) -> &'static [(usize, usize)];
    fn eval(&mut self, p: &[f64; P], y: &mut [f64; Y], f: &mut [[f64; P]; Y]);
    /// Takes the solution `p - dp` (to first order from the last evaluation) into the charges'
    /// histories.
    fn commit(&mut self, dp: &[f64; P]);
    /// The histories at rest at `p`.
    fn rest(&mut self, p: &[f64; P]);
    /// At `p`: `dy/dp` (with the charges' companions), and each charge's `dq/dp`, `dy/dh` and
    /// companion factor.
    fn linear(&mut self, p: &[f64; P]) -> DevLinear<P, Y>;
    /// The filter's two sections and diode strings.
    fn filt(&mut self) -> &mut Filt;
    fn filt_ref(&self) -> &Filt;
    /// Limits Newton's update `dp` (subtracted from `p`) in place, `limit` the largest an
    /// update may move a control that is not a junction. By default the whole update is scaled
    /// to `limit`.
    #[inline]
    fn limit(&self, p: &[f64; P], dp: &mut [f64; P], limit: f64) {
        let _ = p;
        let big = dp.iter().fold(0.0f64, |m, v| m.max(v.abs()));
        if big > limit {
            let s = limit / big;
            dp.iter_mut().for_each(|v| *v *= s);
        }
    }
}

/// SPICE's junction limit (`pnjlim`): a junction's new voltage `vnew` from `vold`, taken along
/// its exponential's logarithm above its critical voltage `vcrit` (thermal voltage `vt`), so an
/// update from a junction that barely conducts cannot overshoot its exponential.
#[inline]
fn pnjlim(vnew: f64, vold: f64, vt: f64, vcrit: f64) -> f64 {
    if vnew > vcrit && (vnew - vold).abs() > 2.0 * vt {
        if vold > 0.0 {
            let arg = 1.0 + (vnew - vold) / vt;
            if arg > 0.0 {
                vold + vt * arg.ln()
            } else {
                vcrit
            }
        } else {
            vt * (vnew / vt).ln()
        }
    } else {
        vnew
    }
}

/// A junction's critical voltage, V: where its current's curvature is largest against its
/// voltage (SPICE's `vcrit`, `vt ln(vt / (sqrt 2 is))`).
fn vcrit(vt: f64, is: f64) -> f64 {
    vt * (vt / (std::f64::consts::SQRT_2 * is)).ln()
}

/// The update `dp[i]` limited by [`pnjlim`] for a junction (or, `sym`, an antiparallel pair)
/// whose voltage is `scale` times control `i`.
#[inline]
fn junction<const P: usize>(
    p: &[f64; P],
    dp: &mut [f64; P],
    i: usize,
    scale: f64,
    vt: f64,
    vc: f64,
    sym: bool,
) {
    let (vold, vnew) = (scale * p[i], scale * (p[i] - dp[i]));
    let v = if sym && vnew < 0.0 {
        -pnjlim(-vnew, -vold, vt, vc)
    } else {
        pnjlim(vnew, vold, vt, vc)
    };
    dp[i] = p[i] - v / scale;
}

/// A block's devices linearised ([`Devs::linear`]).
#[derive(Debug, Clone)]
pub struct DevLinear<const P: usize, const Y: usize> {
    pub f: [[f64; P]; Y],
    pub dq: Vec<[f64; P]>,
    pub gy: Vec<[f64; Y]>,
    pub c: Vec<f64>,
}

/// A filter's two LM13600 sections (controls 0 and 1: each one's input difference; outputs 0 to
/// 3: the first's output current and base-current difference, then the second's) and its PEAK
/// amplifier's diode strings (control 2: the three junctions' voltage; output 4: their current,
/// with their charge's).
#[derive(Debug, Clone)]
pub struct Filt {
    /// The sections' transconductance per unit full scale, 1/V.
    k: f64,
    /// Each section's full-scale output current (times the prewarping), and its inputs' base
    /// current scale `I_abc / 2 beta_in`, A.
    pub full: f64,
    pub bid: f64,
    pair: DiodePair,
    /// One string junction's critical voltage ([`vcrit`]), V.
    vcrit: f64,
    c: f64,
    hq: f64,
    q: f64,
    cq: f64,
}

impl Filt {
    fn new(pair: DiodePair, vcrit: f64, c: f64) -> Filt {
        Filt {
            k: adapt::LM13600_OTA.gm_per_i,
            full: 0.0,
            bid: 0.0,
            pair,
            vcrit,
            c,
            hq: 0.0,
            q: 0.0,
            cq: 0.0,
        }
    }

    /// The sections' updates clamped to `limit` each (their `tanh` saturates within 0.1 V), and
    /// the strings' by one junction's voltage (a third of theirs): [`pnjlim`] up the exponential,
    /// and back down it, where Newton's tangent creeps by about `vte` an iteration, the voltage
    /// at which the pair (`2 is sinh(v / vte)`) carries the current the tangent predicts (unless
    /// that current has turned). Within half a `vte` of the last iterate Newton's own update
    /// stands (its quadratic convergence kept).
    #[inline]
    fn limit_into<const P: usize>(&self, p: &[f64; P], dp: &mut [f64; P], limit: f64) {
        dp[0] = dp[0].clamp(-limit, limit);
        dp[1] = dp[1].clamp(-limit, limit);
        let vte = self.pair.vte;
        let (vold, vnew) = (p[2] / 3.0, (p[2] - dp[2]) / 3.0);
        if vnew.abs() < vold.abs() && vold.abs() > 2.0 * vte && (vold - vnew).abs() > 0.5 * vte {
            let x = vold / vte;
            let s = x.sinh() + x.cosh() * (vnew - vold) / vte;
            if s * vold > 0.0 && s.is_finite() {
                dp[2] = p[2] - 3.0 * vte * s.asinh();
                return;
            }
        }
        junction(p, dp, 2, 1.0 / 3.0, vte, self.vcrit, true);
    }

    #[inline]
    fn eval_into<const P: usize, const Y: usize>(
        &mut self,
        p: &[f64; P],
        y: &mut [f64; Y],
        f: &mut [[f64; P]; Y],
    ) {
        for s in 0..2 {
            let t = (self.k * p[s]).tanh();
            let d = self.k * (1.0 - t * t);
            y[2 * s] = self.full * t;
            f[2 * s][s] = self.full * d;
            y[2 * s + 1] = self.bid * t;
            f[2 * s + 1][s] = self.bid * d;
        }
        let (i, g, q, cq) = self.pair.eval(p[2] / 3.0);
        y[4] = i + self.c * q - self.hq;
        f[4][2] = (g + self.c * cq) / 3.0;
        self.q = q;
        self.cq = cq / 3.0;
    }

    #[inline]
    fn commit_from(&mut self, dp2: f64) {
        let q = self.q - self.cq * dp2;
        self.hq = 2.0 * self.c * q - self.hq;
    }

    fn rest_at(&mut self, v: f64) {
        let (_, _, q, cq) = self.pair.eval(v / 3.0);
        self.q = q;
        self.cq = cq / 3.0;
        self.hq = self.c * q;
    }
}

const FILT_COLS: [(usize, usize); 5] = [(0, 1), (0, 1), (1, 1), (1, 1), (2, 1)];

impl Devs<3, 5> for Filt {
    fn cols(&self) -> &'static [(usize, usize)] {
        &FILT_COLS
    }
    #[inline]
    fn eval(&mut self, p: &[f64; 3], y: &mut [f64; 5], f: &mut [[f64; 3]; 5]) {
        self.eval_into(p, y, f);
    }
    fn commit(&mut self, dp: &[f64; 3]) {
        self.commit_from(dp[2]);
    }
    fn rest(&mut self, p: &[f64; 3]) {
        self.rest_at(p[2]);
    }
    fn linear(&mut self, p: &[f64; 3]) -> DevLinear<3, 5> {
        let (mut y, mut f) = ([0.0; 5], [[0.0; 3]; 5]);
        self.eval_into(p, &mut y, &mut f);
        let mut gy = [0.0; 5];
        gy[4] = -1.0;
        DevLinear {
            f,
            dq: vec![[0.0, 0.0, self.cq]],
            gy: vec![gy],
            c: vec![self.c],
        }
    }
    fn filt(&mut self) -> &mut Filt {
        self
    }
    fn filt_ref(&self) -> &Filt {
        self
    }
    #[inline]
    fn limit(&self, p: &[f64; 3], dp: &mut [f64; 3], limit: f64) {
        self.limit_into(p, dp, limit);
    }
}

/// One transistor of a VCA with its charges' companions (`[qbe, qbc]`).
#[derive(Debug, Clone, Copy)]
struct Qc {
    m: BjtP,
    /// Its junctions' critical voltage ([`vcrit`]), V.
    vcrit: f64,
    hq: [f64; 2],
    q: [f64; 2],
    dq: [[f64; 2]; 2],
}

impl Qc {
    /// Outputs `[ic - iqbc, ib + iqbe + iqbc]` and their Jacobian at `[vbe, vbc]`.
    #[inline]
    fn eval(&mut self, c: f64, v: [f64; 2]) -> ([f64; 2], [[f64; 2]; 2]) {
        let (mut out, mut jac) = ([0.0; 4], [0.0; 8]);
        self.m.eval(&v, &mut out, &mut jac);
        let iqbe = c * out[2] - self.hq[0];
        let iqbc = c * out[3] - self.hq[1];
        self.q = [out[2], out[3]];
        self.dq = [[jac[4], jac[5]], [jac[6], jac[7]]];
        (
            [out[0] - iqbc, out[1] + iqbe + iqbc],
            [
                [jac[0] - c * jac[6], jac[1] - c * jac[7]],
                [
                    jac[2] + c * (jac[4] + jac[6]),
                    jac[3] + c * (jac[5] + jac[7]),
                ],
            ],
        )
    }
}

/// The low-pass's devices joined to its VCA's `N` transistors (controls 3 + 2k, 4 + 2k; outputs
/// 5 + 2k, 6 + 2k).
#[derive(Debug, Clone)]
pub struct Joint<const N: usize> {
    pub f: Filt,
    q: [Qc; N],
    c: f64,
}

const JOINT1_COLS: [(usize, usize); 7] = [(0, 1), (0, 1), (1, 1), (1, 1), (2, 1), (3, 2), (3, 2)];
const JOINT2_COLS: [(usize, usize); 9] = [
    (0, 1),
    (0, 1),
    (1, 1),
    (1, 1),
    (2, 1),
    (3, 2),
    (3, 2),
    (5, 2),
    (5, 2),
];

impl<const N: usize, const P: usize, const Y: usize> Devs<P, Y> for Joint<N> {
    fn cols(&self) -> &'static [(usize, usize)] {
        match N {
            1 => &JOINT1_COLS[..],
            _ => &JOINT2_COLS[..],
        }
    }
    #[inline]
    fn eval(&mut self, p: &[f64; P], y: &mut [f64; Y], f: &mut [[f64; P]; Y]) {
        self.f.eval_into(p, y, f);
        for k in 0..N {
            let a = 3 + 2 * k;
            let (o, j) = self.q[k].eval(self.c, [p[a], p[a + 1]]);
            y[5 + 2 * k] = o[0];
            y[6 + 2 * k] = o[1];
            f[5 + 2 * k][a] = j[0][0];
            f[5 + 2 * k][a + 1] = j[0][1];
            f[6 + 2 * k][a] = j[1][0];
            f[6 + 2 * k][a + 1] = j[1][1];
        }
    }
    fn commit(&mut self, dp: &[f64; P]) {
        self.f.commit_from(dp[2]);
        for k in 0..N {
            let a = 3 + 2 * k;
            let q = &mut self.q[k];
            for i in 0..2 {
                let qn = q.q[i] - q.dq[i][0] * dp[a] - q.dq[i][1] * dp[a + 1];
                q.hq[i] = 2.0 * self.c * qn - q.hq[i];
            }
        }
    }
    fn rest(&mut self, p: &[f64; P]) {
        self.f.rest_at(p[2]);
        for k in 0..N {
            let a = 3 + 2 * k;
            let q = &mut self.q[k];
            q.hq = [0.0; 2];
            q.eval(self.c, [p[a], p[a + 1]]);
            q.hq = [self.c * q.q[0], self.c * q.q[1]];
        }
    }
    fn linear(&mut self, p: &[f64; P]) -> DevLinear<P, Y> {
        let (mut y, mut f) = ([0.0; Y], [[0.0; P]; Y]);
        self.eval(p, &mut y, &mut f);
        let mut dq = Vec::new();
        let mut gy = Vec::new();
        let mut d = [0.0; P];
        d[2] = self.f.cq;
        dq.push(d);
        let mut g = [0.0; Y];
        g[4] = -1.0;
        gy.push(g);
        for k in 0..N {
            let a = 3 + 2 * k;
            let q = &self.q[k];
            // qbe: y[ib] -= hqbe's; qbc: y[ic] += hqbc, y[ib] -= hqbc.
            let mut d = [0.0; P];
            d[a] = q.dq[0][0];
            d[a + 1] = q.dq[0][1];
            dq.push(d);
            let mut g = [0.0; Y];
            g[6 + 2 * k] = -1.0;
            gy.push(g);
            let mut d = [0.0; P];
            d[a] = q.dq[1][0];
            d[a + 1] = q.dq[1][1];
            dq.push(d);
            let mut g = [0.0; Y];
            g[5 + 2 * k] = 1.0;
            g[6 + 2 * k] = -1.0;
            gy.push(g);
        }
        let n = dq.len();
        let mut c = vec![self.c; n];
        c[0] = self.f.c;
        DevLinear { f, dq, gy, c }
    }
    fn filt(&mut self) -> &mut Filt {
        &mut self.f
    }
    fn filt_ref(&self) -> &Filt {
        &self.f
    }
    #[inline]
    fn limit(&self, p: &[f64; P], dp: &mut [f64; P], limit: f64) {
        self.f.limit_into(p, dp, limit);
        let vt = dev::vt();
        for k in 0..N {
            let a = 3 + 2 * k;
            let vc = self.q[k].vcrit;
            junction(p, dp, a, 1.0, vt, vc, false);
            junction(p, dp, a + 1, 1.0, vt, vc, false);
        }
    }
}

// --- A block's step ----------------------------------------------------------------------------

/// A block's reduced equations at fixed size: `S` capacitors, `P` controls, `Y` device outputs,
/// `U` inputs (the constant first), `O` reads.
#[derive(Debug, Clone)]
pub struct Blk<const S: usize, const P: usize, const Y: usize, const U: usize, const O: usize> {
    ap: [[f64; S]; P],
    bp: [[f64; U]; P],
    k: [[f64; Y]; P],
    phi: [[f64; S]; S],
    gam: [[f64; U]; S],
    psi: [[f64; Y]; S],
    ao: [[f64; S]; O],
    bo: [[f64; U]; O],
    ko: [[f64; Y]; O],
    gcap: [f64; S],
    pub h: [f64; S],
    pub h_prev: [f64; S],
    pub p1: [f64; P],
    p2: [f64; P],
    pub y: [f64; Y],
    guess: u8,
    /// Newton's tolerance, V ([`TOL`] unless a study sets it).
    pub tol: f64,
    limit: f64,
}

fn rows<const R: usize, const C: usize>(m: &Mat) -> [[f64; C]; R] {
    std::array::from_fn(|i| std::array::from_fn(|j| m[(i, j)]))
}

impl<const S: usize, const P: usize, const Y: usize, const U: usize, const O: usize>
    Blk<S, P, Y, U, O>
{
    pub fn new(r: &Reduced, o: &Options) -> Result<Self, String> {
        if (
            r.ap.rows,
            r.ap.cols,
            r.bp.cols,
            r.k.cols,
            r.ao.rows,
            r.gcap.len(),
        ) != (P, S, U, Y, O, S)
        {
            return Err(format!(
                "block size: {} controls, {} capacitors, {} inputs, {} outputs, {} reads",
                r.ap.rows, r.ap.cols, r.bp.cols, r.k.cols, r.ao.rows
            ));
        }
        let ac: [[f64; S]; S] = rows(&r.ac);
        let bc: [[f64; U]; S] = rows(&r.bc);
        let kc: [[f64; Y]; S] = rows(&r.kc);
        Ok(Blk {
            ap: rows(&r.ap),
            bp: rows(&r.bp),
            k: rows(&r.k),
            phi: std::array::from_fn(|i| {
                std::array::from_fn(|j| 2.0 * r.gcap[i] * ac[i][j] - if i == j { 1.0 } else { 0.0 })
            }),
            gam: std::array::from_fn(|i| std::array::from_fn(|j| 2.0 * r.gcap[i] * bc[i][j])),
            psi: std::array::from_fn(|i| std::array::from_fn(|j| 2.0 * r.gcap[i] * kc[i][j])),
            ao: rows(&r.ao),
            bo: rows(&r.bo),
            ko: rows(&r.ko),
            gcap: std::array::from_fn(|i| r.gcap[i]),
            h: [0.0; S],
            h_prev: [0.0; S],
            p1: [0.0; P],
            p2: [0.0; P],
            y: [0.0; Y],
            guess: 0,
            tol: TOL,
            limit: o.limit,
        })
    }

    /// The same block with `other`'s equations (a pot moved), its state kept (the capacitors'
    /// companions are the same).
    fn retarget(&mut self, other: &Self) {
        self.ap = other.ap;
        self.bp = other.bp;
        self.k = other.k;
        self.phi = other.phi;
        self.gam = other.gam;
        self.psi = other.psi;
        self.ao = other.ao;
        self.bo = other.bo;
        self.ko = other.ko;
    }

    /// One step at inputs `u`: Newton's method on the controls, then the reads and histories.
    #[inline]
    pub fn step<D: Devs<P, Y>>(&mut self, d: &mut D, u: &[f64; U], n: &mut Counters) -> [f64; O] {
        let mut p0 = [0.0; P];
        for i in 0..P {
            let mut s = 0.0;
            for j in 0..S {
                s += self.ap[i][j] * self.h[j];
            }
            for j in 0..U {
                s += self.bp[i][j] * u[j];
            }
            p0[i] = s;
        }
        n.guesses[self.guess as usize] += 1;
        let mut p: [f64; P] = if self.guess == 0 {
            self.p1
        } else {
            std::array::from_fn(|i| 2.0 * self.p1[i] - self.p2[i])
        };
        let cols = d.cols();
        let (mut y, mut f) = ([0.0; Y], [[0.0; P]; Y]);
        let mut it = 0;
        let mut retried = false;
        let mut last = f64::INFINITY;
        loop {
            d.eval(&p, &mut y, &mut f);
            it += 1;
            let mut r = [0.0; P];
            for i in 0..P {
                let mut s = p[i] - p0[i];
                for l in 0..Y {
                    s -= self.k[i][l] * y[l];
                }
                r[i] = s;
            }
            let mut jm = [[0.0; P]; P];
            for i in 0..P {
                jm[i][i] = 1.0;
            }
            for (l, &(c0, nc)) in cols.iter().enumerate() {
                for j in c0..c0 + nc {
                    let fl = f[l][j];
                    for i in 0..P {
                        jm[i][j] -= self.k[i][l] * fl;
                    }
                }
            }
            solve(&mut jm, &mut r);
            let big = r.iter().fold(0.0f64, |m, v| m.max(v.abs()));
            if !big.is_finite() {
                // Kept at the last solution, the step counted as capped.
                n.capped += 1;
                p = self.p1;
                d.eval(&p, &mut y, &mut f);
                d.commit(&[0.0; P]);
                break;
            }
            d.limit(&p, &mut r, self.limit);
            for i in 0..P {
                p[i] -= r[i];
            }
            // The guess dropped for the last solution once, only where Newton is not closing in
            // (its update not halving).
            if it == RETRY && big > self.tol && big > 0.5 * last && !retried && self.guess != 0 {
                p = self.p1;
                retried = true;
                n.retries += 1;
                continue;
            }
            last = big;
            if big <= self.tol || it >= CAP {
                if big > self.tol {
                    n.capped += 1;
                }
                for (l, &(c0, nc)) in cols.iter().enumerate() {
                    let mut s = 0.0;
                    for j in c0..c0 + nc {
                        s += f[l][j] * r[j];
                    }
                    y[l] -= s;
                }
                d.commit(&r);
                break;
            }
        }
        n.steps += 1;
        n.iterations += it as u64;
        n.most = n.most.max(it);
        let mut o = [0.0; O];
        for i in 0..O {
            let mut s = 0.0;
            for j in 0..S {
                s += self.ao[i][j] * self.h[j];
            }
            for j in 0..U {
                s += self.bo[i][j] * u[j];
            }
            for j in 0..Y {
                s += self.ko[i][j] * y[j];
            }
            o[i] = s;
        }
        let mut h = [0.0; S];
        for i in 0..S {
            let mut s = 0.0;
            for j in 0..S {
                s += self.phi[i][j] * self.h[j];
            }
            for j in 0..U {
                s += self.gam[i][j] * u[j];
            }
            for j in 0..Y {
                s += self.psi[i][j] * y[j];
            }
            h[i] = s;
        }
        self.h_prev = self.h;
        self.h = h;
        let (mut e0, mut e1) = (0.0f64, 0.0f64);
        for i in 0..P {
            e0 = e0.max((p[i] - self.p1[i]).abs());
            e1 = e1.max((p[i] - 2.0 * self.p1[i] + self.p2[i]).abs());
        }
        self.guess = u8::from(e1 < e0);
        self.p2 = self.p1;
        self.p1 = p;
        self.y = y;
        o
    }

    /// The step's linearisation about its last solution from input `input` to read `out`:
    /// `x' = A x + B u`, `o = C x + D u`, the state the capacitors' and charges' histories.
    pub fn linearised<D: Devs<P, Y>>(
        &self,
        d: &mut D,
        input: usize,
        out: usize,
    ) -> (Mat, Vec<f64>, Vec<f64>, f64) {
        let lin = d.linear(&self.p1);
        let nq = lin.dq.len();
        let n = S + nq;
        let mut ikf = Mat::zeros(P, P);
        for i in 0..P {
            for j in 0..P {
                let mut v = if i == j { 1.0 } else { 0.0 };
                for l in 0..Y {
                    v -= self.k[i][l] * lin.f[l][j];
                }
                ikf[(i, j)] = v;
            }
        }
        let m = Lu::new(&ikf).inverse();
        // dp = M (Ap dh + Bp du + K Gy dhq); dy = F dp + Gy dhq.
        let mut kg = vec![[0.0; P]; nq];
        for q in 0..nq {
            for i in 0..P {
                for l in 0..Y {
                    kg[q][i] += self.k[i][l] * lin.gy[q][l];
                }
            }
        }
        let mut dp_x = Mat::zeros(P, n);
        let mut dp_u = vec![0.0; P];
        for i in 0..P {
            for l in 0..P {
                for j in 0..S {
                    dp_x[(i, j)] += m[(i, l)] * self.ap[l][j];
                }
                for q in 0..nq {
                    dp_x[(i, S + q)] += m[(i, l)] * kg[q][l];
                }
                dp_u[i] += m[(i, l)] * self.bp[l][input];
            }
        }
        let mut dy_x = Mat::zeros(Y, n);
        let mut dy_u = vec![0.0; Y];
        for i in 0..Y {
            for l in 0..P {
                for j in 0..n {
                    dy_x[(i, j)] += lin.f[i][l] * dp_x[(l, j)];
                }
                dy_u[i] += lin.f[i][l] * dp_u[l];
            }
            for q in 0..nq {
                dy_x[(i, S + q)] += lin.gy[q][i];
            }
        }
        let mut a = Mat::zeros(n, n);
        let mut b = vec![0.0; n];
        for i in 0..S {
            for j in 0..S {
                a[(i, j)] += self.phi[i][j];
            }
            for l in 0..Y {
                for j in 0..n {
                    a[(i, j)] += self.psi[i][l] * dy_x[(l, j)];
                }
                b[i] += self.psi[i][l] * dy_u[l];
            }
            b[i] += self.gam[i][input];
        }
        for q in 0..nq {
            let c = lin.c[q];
            for l in 0..P {
                for j in 0..n {
                    a[(S + q, j)] += 2.0 * c * lin.dq[q][l] * dp_x[(l, j)];
                }
                b[S + q] += 2.0 * c * lin.dq[q][l] * dp_u[l];
            }
            a[(S + q, S + q)] -= 1.0;
        }
        let mut cc = vec![0.0; n];
        let mut dd = self.bo[out][input];
        for j in 0..S {
            cc[j] += self.ao[out][j];
        }
        for l in 0..Y {
            for j in 0..n {
                cc[j] += self.ko[out][l] * dy_x[(l, j)];
            }
            dd += self.ko[out][l] * dy_u[l];
        }
        (a, b, cc, dd)
    }
}

/// Solves `a x = b` in place (`b` becomes `x`): partial pivoting, reciprocal pivots.
#[inline]
fn solve<const P: usize>(a: &mut [[f64; P]; P], b: &mut [f64; P]) {
    for k in 0..P {
        let mut p = k;
        let mut best = a[k][k].abs();
        for i in k + 1..P {
            let v = a[i][k].abs();
            if v > best {
                best = v;
                p = i;
            }
        }
        if p != k {
            a.swap(k, p);
            b.swap(k, p);
        }
        let inv = 1.0 / a[k][k];
        a[k][k] = inv;
        for i in k + 1..P {
            let m = a[i][k] * inv;
            if m != 0.0 {
                for j in k + 1..P {
                    a[i][j] -= m * a[k][j];
                }
                b[i] -= m * b[k];
            }
        }
    }
    for i in (0..P).rev() {
        let mut s = b[i];
        for j in i + 1..P {
            s -= a[i][j] * b[j];
        }
        b[i] = s * a[i][i];
    }
}

// --- Real-time pots ----------------------------------------------------------------------------

/// A block's network with `K` pot branches (two for each three-terminal pot) taken out as ports,
/// pre-reduced, for the exact Schur-complement update of [`super::rev1`]'s real-time pots on
/// [`Blk`]: with the branches' resistances `r`, `(diag(r) - Z_qq) i_q = Q_h h + Q_u u + Q_y y`,
/// and every matrix `X0 + Z_xq M Q_x`. Well conditioned over the whole travel (each branch at
/// least `POT_MIN`), allocation-free.
#[derive(Debug, Clone)]
pub struct PotBasis<
    const S: usize,
    const P: usize,
    const Y: usize,
    const U: usize,
    const O: usize,
    const K: usize,
> {
    base: Blk<S, P, Y, U, O>,
    z_pq: [[f64; K]; P],
    z_phi_q: [[f64; K]; S],
    z_oq: [[f64; K]; O],
    q_h: [[f64; S]; K],
    q_u: [[f64; U]; K],
    q_y: [[f64; Y]; K],
    z_qq: [[f64; K]; K],
}

impl<const S: usize, const P: usize, const Y: usize, const U: usize, const O: usize, const K: usize>
    PotBasis<S, P, Y, U, O, K>
{
    fn from_reduced(r: &Reduced, o: &Options) -> Result<Self, String> {
        if (r.ap.rows, r.k.cols) != (P + K, Y + K) {
            return Err("pot basis size".into());
        }
        // The block without the branches: the leading rows and columns.
        let mut core = r.clone();
        core.ap = sub(&r.ap, P, S);
        core.bp = sub(&r.bp, P, U);
        core.k = sub(&r.k, P, Y);
        core.kc = sub(&r.kc, S, Y);
        core.ko = sub(&r.ko, O, Y);
        let base = Blk::new(&core, o)?;
        let gcap: [f64; S] = std::array::from_fn(|i| r.gcap[i]);
        Ok(PotBasis {
            base,
            z_pq: std::array::from_fn(|i| std::array::from_fn(|k| r.k[(i, Y + k)])),
            z_phi_q: std::array::from_fn(|i| {
                std::array::from_fn(|k| 2.0 * gcap[i] * r.kc[(i, Y + k)])
            }),
            z_oq: std::array::from_fn(|i| std::array::from_fn(|k| r.ko[(i, Y + k)])),
            q_h: std::array::from_fn(|k| std::array::from_fn(|j| r.ap[(P + k, j)])),
            q_u: std::array::from_fn(|k| std::array::from_fn(|j| r.bp[(P + k, j)])),
            q_y: std::array::from_fn(|k| std::array::from_fn(|j| r.k[(P + k, j)])),
            z_qq: std::array::from_fn(|k| std::array::from_fn(|l| r.k[(P + k, Y + l)])),
        })
    }

    /// The block's equations with the branches at resistances `r`, in place, its state kept.
    /// Each row is its base's plus the branches' `z` times `M Q` (row by row, the inner loops
    /// along contiguous rows; a branch a row does not see skipped).
    fn apply(&self, r: &[f64; K], blk: &mut Blk<S, P, Y, U, O>) {
        let mut d = [[0.0; K]; K];
        for i in 0..K {
            for j in 0..K {
                d[i][j] = (if i == j { r[i] } else { 0.0 }) - self.z_qq[i][j];
            }
        }
        let m = invert(&d);
        let mut t_h = [[0.0; S]; K];
        let mut t_u = [[0.0; U]; K];
        let mut t_y = [[0.0; Y]; K];
        for k in 0..K {
            for l in 0..K {
                // Branches the network does not join (VR22's and VOLUME's) leave exact zeros.
                let mkl = m[k][l];
                if mkl == 0.0 {
                    continue;
                }
                axpy(&mut t_h[k], mkl, &self.q_h[l]);
                axpy(&mut t_u[k], mkl, &self.q_u[l]);
                axpy(&mut t_y[k], mkl, &self.q_y[l]);
            }
        }
        let b = &self.base;
        for i in 0..P {
            blk.ap[i] = b.ap[i];
            blk.bp[i] = b.bp[i];
            blk.k[i] = b.k[i];
            for k in 0..K {
                let z = self.z_pq[i][k];
                if z != 0.0 {
                    axpy(&mut blk.ap[i], z, &t_h[k]);
                    axpy(&mut blk.bp[i], z, &t_u[k]);
                    axpy(&mut blk.k[i], z, &t_y[k]);
                }
            }
        }
        for i in 0..S {
            blk.phi[i] = b.phi[i];
            blk.gam[i] = b.gam[i];
            blk.psi[i] = b.psi[i];
            for k in 0..K {
                let z = self.z_phi_q[i][k];
                if z != 0.0 {
                    axpy(&mut blk.phi[i], z, &t_h[k]);
                    axpy(&mut blk.gam[i], z, &t_u[k]);
                    axpy(&mut blk.psi[i], z, &t_y[k]);
                }
            }
        }
        for i in 0..O {
            blk.ao[i] = b.ao[i];
            blk.bo[i] = b.bo[i];
            blk.ko[i] = b.ko[i];
            for k in 0..K {
                let z = self.z_oq[i][k];
                if z != 0.0 {
                    axpy(&mut blk.ao[i], z, &t_h[k]);
                    axpy(&mut blk.bo[i], z, &t_u[k]);
                    axpy(&mut blk.ko[i], z, &t_y[k]);
                }
            }
        }
    }
}

/// `y += a x`.
#[inline(always)]
fn axpy<const N: usize>(y: &mut [f64; N], a: f64, x: &[f64; N]) {
    for (y, x) in y.iter_mut().zip(x) {
        *y += a * x;
    }
}

fn sub(m: &Mat, r: usize, c: usize) -> Mat {
    let mut s = Mat::zeros(r, c);
    for i in 0..r {
        for j in 0..c {
            s[(i, j)] = m[(i, j)];
        }
    }
    s
}

/// A small matrix's inverse (Gauss-Jordan, partial pivoting), allocation-free.
#[inline]
fn invert<const K: usize>(a: &[[f64; K]; K]) -> [[f64; K]; K] {
    let mut l = *a;
    let mut r = [[0.0; K]; K];
    for (i, row) in r.iter_mut().enumerate() {
        row[i] = 1.0;
    }
    for col in 0..K {
        let mut piv = col;
        for i in col + 1..K {
            if l[i][col].abs() > l[piv][col].abs() {
                piv = i;
            }
        }
        l.swap(col, piv);
        r.swap(col, piv);
        let inv = 1.0 / l[col][col];
        for j in 0..K {
            l[col][j] *= inv;
            r[col][j] *= inv;
        }
        for i in 0..K {
            if i != col {
                let f = l[i][col];
                if f != 0.0 {
                    for j in 0..K {
                        l[i][j] -= f * l[col][j];
                        r[i][j] -= f * r[col][j];
                    }
                }
            }
        }
    }
    r
}

/// A pot's two branches as ports (top to wiper, wiper to bottom) appended to `l`; returns its
/// resistance.
fn add_pot_ports(l: &mut Lin, p: &Part) -> Result<f64, String> {
    let Kind::Pot { r, .. } = p.kind else {
        return Err(format!("{} is not a pot", p.refdes));
    };
    let n = &p.nodes;
    l.port(&n[0], &n[1]);
    l.out(&[(&n[0], -1.0), (&n[1], 1.0)]);
    l.port(&n[1], &n[2]);
    l.out(&[(&n[1], -1.0), (&n[2], 1.0)]);
    Ok(r)
}

// --- Building the blocks -----------------------------------------------------------------------

/// Which filter: its section, its two LM13600 sections (first, second), PEAK amplifier, diode
/// strings (as `klm307::peak` names them: the forward string from the output's end, then the
/// reverse), its two integrating capacitors, PEAK pot, every other linear part, the parts of
/// other sections its nodes see, and its read.
struct Def {
    s: Section,
    otas: [&'static str; 2],
    amp: &'static str,
    diodes: [&'static str; 6],
    caps: [&'static str; 2],
    peak: &'static str,
    linear: &'static [&'static str],
    borrowed: &'static [(Section, &'static str)],
    out: &'static str,
}

const HP: Def = Def {
    s: Section::HighPass,
    otas: ["ic1b", "ic1a"],
    amp: "IC2.a",
    diodes: ["D1", "D2", "D3", "D4", "D5", "D6"],
    caps: ["C1", "C2"],
    peak: "VR19",
    linear: &[
        "R1",
        "R2",
        "R3",
        "R4",
        "C1",
        "R5",
        "R6",
        "R7",
        "R8",
        "R9",
        "C2",
        "C11",
        "R10",
        "R11",
        "R12",
        "VR1",
        "RPEAK_TOP",
        "NODE2",
    ],
    // The low-pass's input (R22's far end, the low-pass's own buffer, taken at ground: it moves HP
    // OUT by about 3e-5 of that buffer's voltage through C11's few ohms).
    borrowed: &[(Section::LowPass, "R19"), (Section::LowPass, "R21")],
    out: "hp_out",
};

const LP: Def = Def {
    s: Section::LowPass,
    otas: ["ic3b", "ic3a"],
    amp: "IC4.a",
    diodes: ["D8", "D9", "D10", "D11", "D12", "D13"],
    caps: ["C4", "C5"],
    peak: "VR22",
    linear: &[
        "R19",
        "R21",
        "R22",
        "R20",
        "R23",
        "C4",
        "R24",
        "R25",
        "R26",
        "R27",
        "C5",
        "R28",
        "C7",
        "R29",
        "R30",
        "R31",
        "VR2",
        "RPEAK_TOP",
    ],
    borrowed: &[(Section::HighPass, "NODE2")],
    out: "lp_out",
};

/// An LM13600 section's amplifier as [`adapt::LM13600_OTA`] into `l` (its control and two
/// outputs, its constant base currents on input `ib`, its output's resistance and capacitance)
/// and its Darlington buffer linearised at `point` (Q12's collector junction's charge beside the
/// output's capacitance).
fn ota_into(
    l: &mut Lin,
    parts: &Parts,
    s: Section,
    inst: &str,
    point: &Point,
) -> Result<(), String> {
    let get = |r: &str| parts.get(s, &format!("{inst}.{r}"));
    let plus = get("Q5")?.nodes[1].clone();
    let minus = get("Q4")?.nodes[1].clone();
    let out = get("Q11")?.nodes[0].clone();
    let o = &adapt::LM13600_OTA;
    let ib = l.input("ib");
    l.port(&plus, &minus);
    l.out(&[(&out, 1.0)]);
    l.out(&[(&plus, -1.0), (&minus, 1.0)]);
    l.inj(&plus, ib, -1.0);
    l.inj(&minus, ib, -1.0);
    l.r(&out, "0", o.rout);
    let q12 = get("Q12")?;
    let q13 = get("Q13")?;
    if q12.nodes[1] != out || q13.nodes[1] != q12.nodes[2] {
        return Err(format!("{inst}: the buffer is not the Darlington drawn"));
    }
    let mut cbc = 0.0;
    for (i, q) in [q12, q13].into_iter().enumerate() {
        let Kind::Q(name) = q.kind else {
            return Err(format!("{inst}: {} is not a transistor", q.refdes));
        };
        internal(l, q, bjt_card(name)?);
        let d = point.linearise(l, q, "")?;
        if i == 0 {
            cbc = d.dcharge[d.nv + 1];
        }
    }
    l.c(&format!("{}_{inst}.cout", s.id()), &out, "0", o.cout + cbc);
    Ok(())
}

/// Nodes the model adds that the kit's network does not have, each with the kit's node that holds
/// its voltage at rest.
type Aliases = Vec<(String, String)>;

/// A node's voltage at the operating point, through `aliases`.
fn v_at(point: &Point, aliases: &[(String, String)], n: &str) -> Result<f64, String> {
    match aliases.iter().find(|(a, _)| a == n) {
        Some((_, k)) => point.v(k),
        None => point.v(n),
    }
}

/// The PEAK amplifier's two antiparallel strings of three diodes into `l` as one control (the
/// strings' series resistance a resistor); returns one junction pair's law and the strings'
/// internal node with its alias.
fn strings_into(
    l: &mut Lin,
    parts: &Parts,
    s: Section,
    names: &[&str; 6],
) -> Result<(DiodePair, (String, String)), String> {
    let d: Vec<&Part> = names
        .iter()
        .map(|n| parts.get(s, n))
        .collect::<Result<_, _>>()?;
    let Kind::D(card) = d[0].kind else {
        return Err("not a diode".into());
    };
    if d.iter().any(|p| p.kind != d[0].kind) {
        return Err("the PEAK strings' diodes differ".into());
    }
    // Forward string: c from the input's node, b, a to the output; reverse: d, e, f back.
    let (a, b, c, e, f, g) = (d[0], d[1], d[2], d[3], d[4], d[5]);
    let minus = c.nodes[0].clone();
    let out = a.nodes[1].clone();
    let chained = c.nodes[1] == b.nodes[0]
        && b.nodes[1] == a.nodes[0]
        && e.nodes[0] == out
        && e.nodes[1] == f.nodes[0]
        && f.nodes[1] == g.nodes[0]
        && g.nodes[1] == minus;
    if !chained {
        return Err("the PEAK strings are not two antiparallel strings of three".into());
    }
    let m = diode_card(card)?;
    let int = format!("{}_peak_strings", s.id());
    l.r(&minus, &int, 3.0 * m.rs.max(1e-3));
    l.port(&int, &out);
    l.out(&[(&int, -1.0), (&out, 1.0)]);
    Ok((DiodePair::new(m)?, (int, minus)))
}

/// One junction of a filter's PEAK strings: its critical voltage ([`vcrit`]), V.
fn string_vcrit(parts: &Parts, def: &Def) -> Result<f64, String> {
    let Kind::D(card) = parts.get(def.s, def.diodes[0])?.kind else {
        return Err("not a diode".into());
    };
    let m = diode_card(card)?;
    Ok(vcrit(m.n * dev::vt(), m.is))
}

/// A filter's network and devices into `l` (whose inputs after the constant begin with the
/// filter's input and `ib`), its controls first; with `skip_peak` its PEAK pot left out.
fn filter_into(
    l: &mut Lin,
    parts: &Parts,
    def: &Def,
    point: &Point,
    skip_peak: bool,
) -> Result<(DiodePair, (String, String)), String> {
    l.fixed("vp", 15.0);
    l.fixed("vn", -15.0);
    for name in def.linear {
        linear(l, parts.get(def.s, name)?)?;
    }
    if !skip_peak {
        linear(l, parts.get(def.s, def.peak)?)?;
    }
    for &(section, name) in def.borrowed {
        linear(l, parts.get(section, name)?)?;
    }
    if def.s == Section::HighPass {
        let r22 = parts.get(Section::LowPass, "R22")?;
        let Kind::R(v) = r22.kind else {
            return Err("R22 is not a resistor".into());
        };
        l.r(&r22.nodes[1], "0", v);
    }
    linear(l, parts.get(def.s, def.amp)?)?;
    for inst in def.otas {
        ota_into(l, parts, def.s, inst, point)?;
    }
    strings_into(l, parts, def.s, &def.diodes)
}

/// The VCA's network and transistors into `l` (whose inputs hold `eg2_vca`).
fn vca_into(
    l: &mut Lin,
    parts: &Parts,
    vca: Vca,
    skip_volume: bool,
) -> Result<Vec<(BjtP, f64)>, String> {
    let s = Section::VcaOutput;
    let (list, devices): (&[&str], &[&str]) = match vca {
        Vca::Klm307 => (&rev1::KLM307_LINEAR, &rev1::KLM307_DEVICES),
        Vca::Early => (&rev1::VCA_LINEAR, &["Q19"]),
    };
    // The input divider, unless the VCA's own list holds it (the early VCA's does).
    for name in rev1::vca_input(vca) {
        if !list.contains(&name) {
            linear(l, parts.get(s, name)?)?;
        }
    }
    for name in list {
        if skip_volume && *name == "VOLUME_UNNUMBERED" {
            continue;
        }
        linear(l, parts.get(s, name)?)?;
    }
    devices
        .iter()
        .map(|n| bjt_port(l, parts.get(s, n)?))
        .collect()
}

/// The high-pass's network: inputs `mixed`, `ib`; read HP OUT.
fn hp_lin(parts: &Parts, point: &Point, skip: bool) -> Result<(Lin, DiodePair, Aliases), String> {
    let mut l = Lin::new(&["mixed", "ib"]);
    let (pair, alias) = filter_into(&mut l, parts, &HP, point, skip)?;
    l.read(&[(HP.out, 1.0)]);
    Ok((l, pair, vec![alias]))
}

/// The low-pass joined to the VCA: inputs `hp_out`, `ib`, `eg2_vca`; reads LP OUT, SIGNAL OUT.
#[allow(clippy::type_complexity)]
fn lp_lin(
    parts: &Parts,
    point: &Point,
    vca: Vca,
    skip: bool,
) -> Result<(Lin, DiodePair, Vec<(BjtP, f64)>, Aliases), String> {
    let mut l = Lin::new(&["hp_out", "ib", "eg2_vca"]);
    let (pair, alias) = filter_into(&mut l, parts, &LP, point, skip)?;
    let q = vca_into(&mut l, parts, vca, skip)?;
    l.read(&[(LP.out, 1.0)]);
    l.read(&[("signal_output", 1.0)]);
    Ok((l, pair, q, vec![alias]))
}

/// A filter block with its devices, network, converter and prewarping.
#[derive(Debug, Clone)]
pub struct Stage<
    const S: usize,
    const P: usize,
    const Y: usize,
    const U: usize,
    const O: usize,
    D: Devs<P, Y>,
> {
    pub blk: Blk<S, P, Y, U, O>,
    pub d: D,
    lin: Lin,
    expo: Expo,
    /// The natural frequency per unit full scale, rad/s/A, and the two integrating capacitors.
    alpha: f64,
    caps: [usize; 2],
    id: f64,
    w: f64,
}

impl<const S: usize, const P: usize, const Y: usize, const U: usize, const O: usize, D: Devs<P, Y>>
    Stage<S, P, Y, U, O, D>
{
    /// The block at rest at `point`, its sections' bias at `controls`, prewarped for `rate`.
    #[allow(clippy::too_many_arguments)]
    fn new(
        lin: Lin,
        mut d: D,
        expo: Expo,
        def: &Def,
        point: &Point,
        aliases: &[(String, String)],
        controls: &Controls,
        rate: f64,
        o: &Options,
    ) -> Result<Self, String> {
        let r = lin
            .reduce(2.0 * rate)
            .map_err(|e| format!("{}: {e}", def.s.id()))?;
        let mut blk = Blk::new(&r, o).map_err(|e| format!("{}: {e}", def.s.id()))?;
        let v = |n: &str| v_at(point, aliases, n);
        for (i, (a, k)) in lin.cap_nodes.iter().enumerate() {
            blk.h[i] = r.gcap[i] * (v(a)? - v(k)?);
        }
        blk.h_prev = blk.h;
        let mut p = [0.0; P];
        for (i, (a, k)) in lin.port_nodes.iter().enumerate() {
            p[i] = v(a)? - v(k)?;
        }
        blk.p1 = p;
        blk.p2 = p;
        d.rest(&p);
        let caps = def.caps.map(|c| {
            let name = format!("{}_{}", def.s.id(), c.to_lowercase());
            lin.caps.iter().position(|n| *n == name)
        });
        let [Some(c0), Some(c1)] = caps else {
            return Err(format!("{}: no integrating capacitors", def.s.id()));
        };
        let mut st = Stage {
            blk,
            d,
            lin,
            expo,
            alpha: 0.0,
            caps: [c0, c1],
            id: 0.0,
            w: 1.0,
        };
        // The natural frequency per unit full scale, from the block's own linearisation unwarped.
        let id = st.expo.id(controls);
        let full = full_scale(id);
        st.d.filt().full = full;
        st.d.filt().bid = 0.5 / adapt::LM13600_OTA.beta_in * id;
        let w0 = st
            .natural(rate)
            .ok_or_else(|| format!("{}: no natural frequency", def.s.id()))?;
        st.alpha = w0 / full;
        st.bias(controls, rate);
        Ok(st)
    }

    /// The filter's natural frequency now, rad/s: the geometric mean of the two poles its
    /// integrating capacitors carry most (or their pair's magnitude), from the step's own
    /// linearisation mapped back through the bilinear map (exact for the trapezoidal rule).
    pub fn natural(&mut self, rate: f64) -> Option<f64> {
        use plugin_kit_circuit::la::C64;
        let sys = self.blk.linearised(&mut self.d, 1, 0);
        let e = plugin_kit_circuit::la::eig(&sys.0);
        let c0 = 2.0 * rate;
        let mut found: Vec<(f64, f64, usize)> = Vec::new();
        let mut j = 0;
        while j < e.d.len() {
            let (re, im) = (e.d[j], e.e[j]);
            let pair = im > 0.0 && j + 1 < e.d.len();
            let z = C64::new(re, im);
            let den = z + C64::ONE;
            if den.abs() > 1e-12 {
                let s = ((z - C64::ONE) / den).scale(c0);
                let hz = s.abs() / TAU;
                if (1.0..=0.45 * rate).contains(&hz) {
                    let (mut on, mut all) = (0.0, 0.0);
                    for i in 0..S {
                        let g = 1.0 / self.blk.gcap[i];
                        let vr = e.v[(i, j)] * g;
                        let vi = if pair { e.v[(i, j + 1)] * g } else { 0.0 };
                        let m2 = vr * vr + vi * vi;
                        all += m2;
                        if self.caps.contains(&i) {
                            on += m2;
                        }
                    }
                    if all > 0.0 {
                        found.push((on / all, s.abs(), if pair { 2 } else { 1 }));
                    }
                }
            }
            j += if pair { 2 } else { 1 };
        }
        found.sort_by(|a, b| b.0.total_cmp(&a.0));
        if std::env::var_os("MS20_REV2_TRACE").is_some() {
            eprintln!(
                "natural: caps {:?} of {:?}: (score, Hz, pair) {:?}",
                self.caps,
                self.lin.caps,
                found
                    .iter()
                    .map(|f| (f.0, f.1 / TAU, f.2))
                    .collect::<Vec<_>>()
            );
        }
        let first = found.first()?;
        if first.2 == 2 {
            return Some(first.1);
        }
        let second = found.get(1)?;
        Some((first.1 * second.1).sqrt())
    }

    /// The sections' bias at `controls` and its prewarping for `rate`; allocation-free.
    #[inline]
    fn bias(&mut self, c: &Controls, rate: f64) {
        let id = self.expo.id(c);
        let full = full_scale(id);
        let f0 = (self.alpha * full / TAU).min(PREWARP_MAX);
        let x = PI * f0 / rate;
        let w = if x > 1e-9 { x.tan() / x } else { 1.0 };
        let f = self.d.filt();
        f.full = w * full;
        f.bid = 0.5 / adapt::LM13600_OTA.beta_in * id;
        self.id = id;
        self.w = w;
    }

    /// The prewarped natural frequency the bias gives, Hz.
    pub fn natural_hz(&self) -> f64 {
        self.alpha * full_scale(self.id) / TAU
    }

    /// The sections' bias current, A, and the prewarping's scale.
    pub fn bias_now(&self) -> (f64, f64) {
        (self.id, self.w)
    }

    /// The converter.
    pub fn expo(&self) -> &Expo {
        &self.expo
    }

    /// The block's capacitors, in the order of its histories.
    pub fn caps(&self) -> &[String] {
        &self.lin.caps
    }
}

/// An LM13600 section's full-scale output current at bias `id` ([`adapt::LM13600_OTA`]).
#[inline]
fn full_scale(id: f64) -> f64 {
    let o = &adapt::LM13600_OTA;
    o.gain * id * (1.0 + id / o.i_knee)
}

/// The high-pass block: 6 capacitors (C1, C2, C11, IC-2.a's pole, the two outputs'), 3 controls,
/// 5 outputs, 3 inputs (1, mixed, ib), 1 read.
pub type HpStage = Stage<6, 3, 5, 3, 1, Filt>;
/// The low-pass joined to the KLM-307's VCA: 10 capacitors (C4, C5, C7, IC-4.a's pole, the two
/// outputs', C8, C9, C10, IC-5's pole), 7 controls, 9 outputs, 4 inputs (1, hp_out, ib,
/// eg2_vca), 2 reads (LP OUT, SIGNAL OUT).
pub type LpKlm307 = Stage<10, 7, 9, 4, 2, Joint<2>>;
/// The low-pass joined to the early VCA (Q19; C33, C34, C35 and IC-11.b's pole).
pub type LpEarly = Stage<10, 5, 7, 4, 2, Joint<1>>;

/// The low-pass and VCA block, by the build's VCA.
#[derive(Debug, Clone)]
pub enum Lp {
    Klm307(Box<LpKlm307>),
    Early(Box<LpEarly>),
}

/// The real-time pots' bases ([`Rev2::enable_realtime_pots`]).
#[derive(Debug, Clone)]
enum LpBasis {
    Klm307(Box<PotBasis<10, 7, 9, 4, 2, 4>>),
    Early(Box<PotBasis<10, 5, 7, 4, 2, 4>>),
}

#[derive(Debug, Clone)]
struct Realtime {
    hp: Box<PotBasis<6, 3, 5, 3, 1, 2>>,
    lp: LpBasis,
    r_hp_peak: f64,
    r_lp_peak: f64,
    r_volume: f64,
}

/// The REV 2 filters and either VCA, stepped at one rate.
#[derive(Debug, Clone)]
pub struct Rev2 {
    pub hp: Box<HpStage>,
    pub lp: Lp,
    cal: Calibration,
    rate: f64,
    options: Options,
    controls: Controls,
    panel: Panel,
    point: Box<Point>,
    /// The solves' counts: high-pass, low-pass with the VCA, (none: the VCA is the low-pass's).
    pub counters: [Counters; 3],
    rt: Option<Box<Realtime>>,
}

/// The three blocks built at a panel.
struct Built {
    hp: HpStage,
    lp: Lp,
    point: Point,
}

fn build(
    cal: &Calibration,
    rate: f64,
    panel: &Panel,
    controls: Controls,
    input: f64,
    o: &Options,
) -> Result<Built, String> {
    let typed = cal.parts(&SECTIONS, panel)?;
    let point = Point::new(&typed, controls, input)?;
    build_at(cal, rate, panel, controls, point, o)
}

/// The blocks at a panel, the Darlington buffers linearised at `point`.
fn build_at(
    cal: &Calibration,
    rate: f64,
    panel: &Panel,
    controls: Controls,
    point: Point,
    o: &Options,
) -> Result<Built, String> {
    let typed = cal.parts(&SECTIONS, panel)?;
    let parts = Parts { all: &typed };
    let c0 = 2.0 * rate;
    let (hl, pair, ha) = hp_lin(&parts, &point, false)?;
    let hexpo = Expo::new(cal, &parts, Section::HighPass, &HP_EXPO, &point, panel)?;
    let hp = Stage::new(
        hl,
        Filt::new(pair, string_vcrit(&parts, &HP)?, c0),
        hexpo,
        &HP,
        &point,
        &ha,
        &controls,
        rate,
        o,
    )?;
    let (ll, pair, q, la) = lp_lin(&parts, &point, cal.build.vca, false)?;
    let lexpo = Expo::new(cal, &parts, Section::LowPass, &LP_EXPO, &point, panel)?;
    let qc = |(m, vcrit): (BjtP, f64)| Qc {
        m,
        vcrit,
        hq: [0.0; 2],
        q: [0.0; 2],
        dq: [[0.0; 2]; 2],
    };
    let lp = match cal.build.vca {
        Vca::Klm307 => {
            let [a, b] = q[..] else {
                return Err("the KLM-307's VCA is two transistors".into());
            };
            let d = Joint {
                f: Filt::new(pair, string_vcrit(&parts, &LP)?, c0),
                q: [qc(a), qc(b)],
                c: c0,
            };
            Lp::Klm307(Box::new(Stage::new(
                ll, d, lexpo, &LP, &point, &la, &controls, rate, o,
            )?))
        }
        Vca::Early => {
            let [a] = q[..] else {
                return Err("the early VCA is one transistor".into());
            };
            let d = Joint {
                f: Filt::new(pair, string_vcrit(&parts, &LP)?, c0),
                q: [qc(a)],
                c: c0,
            };
            Lp::Early(Box::new(Stage::new(
                ll, d, lexpo, &LP, &point, &la, &controls, rate, o,
            )?))
        }
    };
    Ok(Built { hp, lp, point })
}

impl Rev2 {
    /// The model on [`DEFAULT`] at `rate` Hz, at rest.
    pub fn new(rate: f64, panel: &Panel, controls: Controls) -> Result<Rev2, String> {
        Rev2::on(DEFAULT, rate, panel, controls, 0.0, Options::DEFAULT)
    }

    /// The model of the circuit `cal` (a REV 2 build) at `rate` Hz, at rest with `input` held at
    /// the high-pass's input.
    pub fn on(
        cal: Calibration,
        rate: f64,
        panel: &Panel,
        controls: Controls,
        input: f64,
        options: Options,
    ) -> Result<Rev2, String> {
        if !rate.is_finite() || !(8_000.0..=1_000_000.0).contains(&rate) {
            return Err("the filters' rate must be finite, 8 kHz to 1 MHz".into());
        }
        if !input.is_finite() {
            return Err("the filters' input must be finite".into());
        }
        if options.disc != rev1::Disc::Trapezoid {
            return Err("the REV 2 model is the trapezoidal rule".into());
        }
        check(&controls)?;
        check_calibration(&cal)?;
        let b = build(&cal, rate, panel, controls, input, &options)?;
        Ok(Rev2 {
            hp: Box::new(b.hp),
            lp: b.lp,
            cal,
            rate,
            options,
            controls,
            panel: *panel,
            point: Box::new(b.point),
            counters: [Counters::default(); 3],
            rt: None,
        })
    }

    /// The model of `cal` at `panel` (at rest, controls `controls`) with its Darlington buffers
    /// linearised at `point_panel`'s operating point instead of its own: what
    /// [`Rev2::set_panel_realtime`] holds (the bases keep [`Rev2::enable_realtime_pots`]'s point,
    /// and a PEAK pot moves the operating point a little: HP PEAK moves HP OUT's DC by about 0.2
    /// mV over its travel, and the low-pass's buffers' bias by about 4e-5 of itself). For
    /// comparing the bases; not for the audio thread.
    pub fn on_at_point(
        cal: Calibration,
        rate: f64,
        panel: &Panel,
        point_panel: &Panel,
        controls: Controls,
        options: Options,
    ) -> Result<Rev2, String> {
        if !rate.is_finite() || !(8_000.0..=1_000_000.0).contains(&rate) {
            return Err("the filters' rate must be finite, 8 kHz to 1 MHz".into());
        }
        if options.disc != rev1::Disc::Trapezoid {
            return Err("the REV 2 model is the trapezoidal rule".into());
        }
        check(&controls)?;
        check_calibration(&cal)?;
        let typed = cal.parts(&SECTIONS, point_panel)?;
        let point = Point::new(&typed, controls, 0.0)?;
        let b = build_at(&cal, rate, panel, controls, point, &options)?;
        Ok(Rev2 {
            hp: Box::new(b.hp),
            lp: b.lp,
            cal,
            rate,
            options,
            controls,
            panel: *panel,
            point: Box::new(b.point),
            counters: [Counters::default(); 3],
            rt: None,
        })
    }

    /// The circuit modelled.
    pub fn calibration(&self) -> Calibration {
        self.cal
    }

    pub fn rate(&self) -> f64 {
        self.rate
    }

    /// New controls (EG2's and the other modulation's voltages): each filter's bias and
    /// prewarping from its converter's table; allocation-free.
    pub fn set_controls(&mut self, controls: Controls) -> Result<(), String> {
        check(&controls)?;
        self.controls = controls;
        self.rebias();
        Ok(())
    }

    /// Independent HP and LP EG/EXT CV inputs (for patchbay `hp_cv` / `lp_cv` break jacks).
    pub fn set_controls_split(
        &mut self,
        hp_eg2_vcf: f64,
        lp_eg2_vcf: f64,
        to_vcf: f64,
        eg2_vca: f64,
    ) -> Result<(), String> {
        let c_hp = Controls {
            eg2_vcf: hp_eg2_vcf,
            to_vcf,
            eg2_vca,
        };
        let c_lp = Controls {
            eg2_vcf: lp_eg2_vcf,
            to_vcf,
            eg2_vca,
        };
        check(&c_hp)?;
        check(&c_lp)?;
        self.controls = c_lp;
        let rate = self.rate;
        self.hp.bias(&c_hp, rate);
        match &mut self.lp {
            Lp::Klm307(s) => s.bias(&c_lp, rate),
            Lp::Early(s) => s.bias(&c_lp, rate),
        }
        Ok(())
    }

    #[inline]
    fn rebias(&mut self) {
        let (c, rate) = (self.controls, self.rate);
        self.hp.bias(&c, rate);
        match &mut self.lp {
            Lp::Klm307(s) => s.bias(&c, rate),
            Lp::Early(s) => s.bias(&c, rate),
        }
    }

    /// New pots (CUTOFF, PEAK, the depths, VOLUME): the blocks' equations rebuilt from the
    /// transcription at the operating point, their states kept. Not for the audio thread.
    pub fn set_panel(&mut self, panel: &Panel) -> Result<(), String> {
        let b = build(
            &self.cal,
            self.rate,
            panel,
            self.controls,
            0.0,
            &self.options,
        )?;
        self.hp.blk.retarget(&b.hp.blk);
        self.hp.expo = b.hp.expo;
        self.hp.alpha = b.hp.alpha;
        self.hp.lin = b.hp.lin;
        match (&mut self.lp, b.lp) {
            (Lp::Klm307(s), Lp::Klm307(n)) => {
                s.blk.retarget(&n.blk);
                s.expo = n.expo;
                s.alpha = n.alpha;
                s.lin = n.lin;
            }
            (Lp::Early(s), Lp::Early(n)) => {
                s.blk.retarget(&n.blk);
                s.expo = n.expo;
                s.alpha = n.alpha;
                s.lin = n.lin;
            }
            _ => return Err("the VCA changed".into()),
        }
        *self.point = b.point;
        self.panel = *panel;
        if self.rt.is_some() {
            self.rt = Some(Box::new(self.realtime()?));
        }
        self.rebias();
        Ok(())
    }

    fn realtime(&self) -> Result<Realtime, String> {
        let typed = self.cal.parts(&SECTIONS, &self.panel)?;
        let parts = Parts { all: &typed };
        let c0 = 2.0 * self.rate;
        let o = &self.options;
        let (mut hl, _, _) = hp_lin(&parts, &self.point, true)?;
        let r_hp_peak = add_pot_ports(&mut hl, parts.get(Section::HighPass, HP.peak)?)?;
        let hr = hl.reduce(c0)?;
        let hp = Box::new(PotBasis::from_reduced(&hr, o)?);
        let (mut ll, _, _, _) = lp_lin(&parts, &self.point, self.cal.build.vca, true)?;
        let r_lp_peak = add_pot_ports(&mut ll, parts.get(Section::LowPass, LP.peak)?)?;
        let r_volume = add_pot_ports(&mut ll, parts.get(Section::VcaOutput, "VOLUME_UNNUMBERED")?)?;
        let lr = ll.reduce(c0)?;
        let lp = match self.lp {
            Lp::Klm307(_) => LpBasis::Klm307(Box::new(PotBasis::from_reduced(&lr, o)?)),
            Lp::Early(_) => LpBasis::Early(Box::new(PotBasis::from_reduced(&lr, o)?)),
        };
        Ok(Realtime {
            hp,
            lp,
            r_hp_peak,
            r_lp_peak,
            r_volume,
        })
    }

    /// Prepares the pre-reduced Schur-complement pot bases off the audio thread, so
    /// [`Rev2::set_panel_realtime`] moves every filter and VCA knob allocation-free.
    pub fn enable_realtime_pots(&mut self, panel: &Panel) -> Result<(), String> {
        let rt = self.realtime()?;
        self.rt = Some(Box::new(rt));
        self.realtime_to(panel, [true; 2])
    }

    /// Moves HP and LP CUTOFF, PEAK, MG and EG depth and VOLUME in place, allocation-free: each
    /// cutoff sum in closed form ([`ControlSum`]), PEAK and VOLUME by their bases ([`PotBasis`]).
    /// Requires [`Rev2::enable_realtime_pots`].
    pub fn set_panel_realtime(&mut self, panel: &Panel) -> Result<(), String> {
        let (old, new) = (&self.panel, panel);
        let pots = [
            new.high_pass.peak != old.high_pass.peak,
            new.low_pass.peak != old.low_pass.peak || new.volume != old.volume,
        ];
        self.realtime_to(panel, pots)
    }

    /// The panel in real time, each block's pots (high-pass, low-pass with the VCA) moved where
    /// `pots` says.
    fn realtime_to(&mut self, panel: &Panel, pots: [bool; 2]) -> Result<(), String> {
        let Some(rt) = &self.rt else {
            return Err("enable_realtime_pots must be called before set_panel_realtime".into());
        };
        let (h, l) = (&panel.high_pass, &panel.low_pass);
        let th_h = self
            .hp
            .expo
            .sum
            .thevenin(h.cutoff, h.eg_depth, h.modulation_depth)?;
        let th_l = match &self.lp {
            Lp::Klm307(s) => s
                .expo
                .sum
                .thevenin(l.cutoff, l.eg_depth, l.modulation_depth)?,
            Lp::Early(s) => s
                .expo
                .sum
                .thevenin(l.cutoff, l.eg_depth, l.modulation_depth)?,
        };
        if pots[0] {
            let (a, b) = adapt::pot_halves(rt.r_hp_peak, h.peak)?;
            rt.hp.apply(&[a, b], &mut self.hp.blk);
        }
        if pots[1] {
            let (a, b) = adapt::pot_halves(rt.r_lp_peak, l.peak)?;
            let (c, d) = adapt::pot_halves(rt.r_volume, panel.volume)?;
            match (&mut self.lp, &rt.lp) {
                (Lp::Klm307(s), LpBasis::Klm307(bs)) => bs.apply(&[a, b, c, d], &mut s.blk),
                (Lp::Early(s), LpBasis::Early(bs)) => bs.apply(&[a, b, c, d], &mut s.blk),
                _ => return Err("the VCA changed".into()),
            }
        }
        self.hp.expo.th = th_h;
        match &mut self.lp {
            Lp::Klm307(s) => s.expo.th = th_l,
            Lp::Early(s) => s.expo.th = th_l,
        }
        self.panel = *panel;
        self.rebias();
        Ok(())
    }

    /// One step with `mixed` at the high-pass's input: `[hp_out, lp_out, signal_output]`.
    #[inline]
    pub fn step(&mut self, mixed: f64) -> [f64; 3] {
        let hp = &mut *self.hp;
        let uh = [1.0, mixed, hp.d.bid];
        let h = hp.blk.step(&mut hp.d, &uh, &mut self.counters[0])[0];
        let eg = self.controls.eg2_vca;
        let l = match &mut self.lp {
            Lp::Klm307(s) => {
                let u = [1.0, h, s.d.f.bid, eg];
                s.blk.step(&mut s.d, &u, &mut self.counters[1])
            }
            Lp::Early(s) => {
                let u = [1.0, h, s.d.f.bid, eg];
                s.blk.step(&mut s.d, &u, &mut self.counters[1])
            }
        };
        [h, l[0], l[1]]
    }

    /// The solves' counts summed over the blocks.
    pub fn total(&self) -> Counters {
        let mut t = Counters::default();
        for c in &self.counters {
            t.steps += c.steps;
            t.iterations += c.iterations;
            t.capped += c.capped;
            t.retries += c.retries;
            for k in 0..4 {
                t.guesses[k] += c.guesses[k];
            }
            t.most = t.most.max(c.most);
        }
        t
    }

    /// Each filter's sections' bias current, A (high-pass, low-pass).
    pub fn ids(&self) -> [f64; 2] {
        [
            self.hp.id,
            match &self.lp {
                Lp::Klm307(s) => s.id,
                Lp::Early(s) => s.id,
            },
        ]
    }

    /// Each filter's cutoff-sum Thevenin source at the present pots (high-pass, low-pass): its
    /// voltage is `v0 + k_eg eg2_vcf + k_mg to_vcf` (read-only; for the LO path's cutoff law).
    pub fn thevenins(&self) -> [Thevenin; 2] {
        [
            self.hp.expo.th,
            match &self.lp {
                Lp::Klm307(s) => s.expo.th,
                Lp::Early(s) => s.expo.th,
            },
        ]
    }

    /// Each filter's converter base voltage (node 5, node 9), V.
    pub fn bases(&self) -> [f64; 2] {
        let c = &self.controls;
        [
            self.hp.expo.base(c),
            match &self.lp {
                Lp::Klm307(s) => s.expo.base(c),
                Lp::Early(s) => s.expo.base(c),
            },
        ]
    }

    /// Each filter's natural frequency at its bias now, Hz, and its prewarping's scale.
    pub fn naturals(&self) -> [(f64, f64); 2] {
        let lp = match &self.lp {
            Lp::Klm307(s) => (s.natural_hz(), s.w),
            Lp::Early(s) => (s.natural_hz(), s.w),
        };
        [(self.hp.natural_hz(), self.hp.w), lp]
    }

    /// Each filter's natural frequency from its block's linearisation now, Hz (diagnostics).
    pub fn linearised_naturals(&mut self) -> [Option<f64>; 2] {
        let rate = self.rate;
        let hp = self.hp.natural(rate).map(|w| w / TAU);
        let lp = match &mut self.lp {
            Lp::Klm307(s) => s.natural(rate),
            Lp::Early(s) => s.natural(rate),
        };
        [hp, lp.map(|w| w / TAU)]
    }

    /// The small-signal response at `hz` from the high-pass's input to `[hp_out, lp_out,
    /// signal_output]`, as (re, im): the model's own discrete-time linearisation about its last
    /// step.
    pub fn small_signal(&mut self, hz: f64) -> [(f64, f64); 3] {
        let w = TAU * hz / self.rate;
        let h = rev1::response(&self.hp.blk.linearised(&mut self.hp.d, 1, 0), w);
        let (l, v) = match &mut self.lp {
            Lp::Klm307(s) => (
                rev1::response(&s.blk.linearised(&mut s.d, 1, 0), w),
                rev1::response(&s.blk.linearised(&mut s.d, 1, 1), w),
            ),
            Lp::Early(s) => (
                rev1::response(&s.blk.linearised(&mut s.d, 1, 0), w),
                rev1::response(&s.blk.linearised(&mut s.d, 1, 1), w),
            ),
        };
        let mul = |a: (f64, f64), b: (f64, f64)| (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0);
        [h, mul(h, l), mul(h, v)]
    }

    /// Every block matrix, flattened (high-pass then low-pass), for comparing two models.
    pub fn equations(&self) -> Vec<f64> {
        fn flat<const S: usize, const P: usize, const Y: usize, const U: usize, const O: usize>(
            b: &Blk<S, P, Y, U, O>,
            v: &mut Vec<f64>,
        ) {
            v.extend(b.ap.iter().flatten());
            v.extend(b.bp.iter().flatten());
            v.extend(b.k.iter().flatten());
            v.extend(b.phi.iter().flatten());
            v.extend(b.gam.iter().flatten());
            v.extend(b.psi.iter().flatten());
            v.extend(b.ao.iter().flatten());
            v.extend(b.bo.iter().flatten());
            v.extend(b.ko.iter().flatten());
        }
        let mut v = Vec::new();
        flat(&self.hp.blk, &mut v);
        match &self.lp {
            Lp::Klm307(s) => flat(&s.blk, &mut v),
            Lp::Early(s) => flat(&s.blk, &mut v),
        }
        v
    }

    /// Newton's tolerance for every block (a study's; [`TOL`] otherwise).
    pub fn set_tolerance(&mut self, tol: f64) {
        self.hp.blk.tol = tol;
        match &mut self.lp {
            Lp::Klm307(s) => s.blk.tol = tol,
            Lp::Early(s) => s.blk.tol = tol,
        }
    }
}

/// The sections' bias currents at the kit's own operating point of the three sections (the
/// transcription with each LM13600 amplifier as [`adapt::LM13600_OTA`]), A, high-pass and
/// low-pass: R17's (R36's) current and R18's (R37's), halved; and each converter's base voltage.
/// Not for the audio thread: what [`Rev2::ids`] is held to.
pub fn operating_bias(
    cal: Calibration,
    panel: &Panel,
    controls: Controls,
) -> Result<[(f64, f64); 2], String> {
    check(&controls)?;
    check_calibration(&cal)?;
    let typed = cal.parts(&SECTIONS, panel)?;
    let parts = Parts { all: &typed };
    let point = Point::new(&typed, controls, 0.0)?;
    let mut out = [(0.0, 0.0); 2];
    for (k, (s, e)) in [(Section::HighPass, &HP_EXPO), (Section::LowPass, &LP_EXPO)]
        .into_iter()
        .enumerate()
    {
        let r_out = parts.get(s, e.r_out)?;
        let r_abc = parts.get(s, e.r_abc)?;
        let i = (point.v(&r_out.nodes[0])? - point.v(&r_out.nodes[1])?) / parts.ohms(s, e.r_out)?
            + (point.v(&r_abc.nodes[1])? - point.v(&r_abc.nodes[0])?) / parts.ohms(s, e.r_abc)?;
        let sum = parts.get(s, e.r_sum)?;
        // Its consistency: the bias diode's current at the pin's voltage.
        let (mut o, mut j) = ([0.0; 2], [0.0; 2]);
        OtaP::new(&adapt::LM13600_OTA).diode.eval(
            &[point.v(&r_abc.nodes[0])? - point.v("vn")?],
            &mut o,
            &mut j,
        );
        if std::env::var_os("MS20_REV2_TRACE").is_some() {
            eprintln!(
                "operating point {}: bias {:e} A by R17/R18, {:e} A by the pin's diode",
                s.id(),
                0.5 * i,
                o[0]
            );
        }
        out[k] = (0.5 * i, point.v(&sum.nodes[0])?);
    }
    Ok(out)
}

// --- The path ----------------------------------------------------------------------------------

/// The path as the plug-in would run it ([`rev1::Path`]'s): the host's samples at the high-pass's
/// input upsampled by [`Up2`] stages, the model at `factor` times the host's rate, its output
/// decimated by the kit's `over::Half` stages. HI ([`Rate::Hi`]) runs at twice the host's rate.
#[derive(Debug, Clone)]
pub struct Path {
    pub model: Rev2,
    up: Vec<Up2>,
    down: Vec<Half>,
    factor: usize,
    buf: [f64; 8],
    read: usize,
}

impl Path {
    /// `factor` 2, 4 or 8, on [`DEFAULT`], reading SIGNAL OUT.
    pub fn new(
        host: f64,
        factor: usize,
        panel: &Panel,
        controls: Controls,
    ) -> Result<Path, String> {
        Path::on(
            DEFAULT,
            Read::SignalOut,
            host,
            Rate::Fixed(factor),
            panel,
            controls,
            Options::DEFAULT,
        )
    }

    /// The path on the circuit `cal`, reading `read`, at `rate`.
    pub fn on(
        cal: Calibration,
        read: Read,
        host: f64,
        rate: Rate,
        panel: &Panel,
        controls: Controls,
        options: Options,
    ) -> Result<Path, String> {
        let factor = match rate {
            Rate::Hi => 2,
            Rate::Fixed(f) => f,
        };
        if ![2, 4, 8].contains(&factor) {
            return Err("the oversampling factor is 2, 4 or 8".into());
        }
        let mut model = Rev2::on(cal, host * factor as f64, panel, controls, 0.0, options)?;
        let read = read.index();
        let rest = model.step(0.0)[read];
        let stages = factor.trailing_zeros() as usize;
        let up = (0..stages).map(|_| Up2::new()).collect();
        let down = (0..stages)
            .map(|_| {
                let mut h = Half::new();
                h.fill(rest);
                h
            })
            .collect();
        Ok(Path {
            model,
            up,
            down,
            factor,
            buf: [0.0; 8],
            read,
        })
    }

    /// The output the path reads.
    pub fn read(&self) -> Read {
        if self.read == Read::LpOut.index() {
            Read::LpOut
        } else {
            Read::SignalOut
        }
    }

    pub fn set_controls(&mut self, controls: Controls) -> Result<(), String> {
        self.model.set_controls(controls)
    }

    pub fn set_controls_split(
        &mut self,
        hp_eg2_vcf: f64,
        lp_eg2_vcf: f64,
        to_vcf: f64,
        eg2_vca: f64,
    ) -> Result<(), String> {
        self.model
            .set_controls_split(hp_eg2_vcf, lp_eg2_vcf, to_vcf, eg2_vca)
    }

    /// New pots ([`Rev2::set_panel`]: not for the audio thread).
    pub fn set_panel(&mut self, panel: &Panel) -> Result<(), String> {
        self.model.set_panel(panel)
    }

    /// See [`Rev2::enable_realtime_pots`].
    pub fn enable_realtime_pots(&mut self, panel: &Panel) -> Result<(), String> {
        self.model.enable_realtime_pots(panel)
    }

    /// See [`Rev2::set_panel_realtime`].
    pub fn set_panel_realtime(&mut self, panel: &Panel) -> Result<(), String> {
        self.model.set_panel_realtime(panel)
    }

    /// The model's rate over the host's.
    pub fn factor(&self) -> usize {
        self.factor
    }

    /// Changes of rate so far (the REV 2 path keeps its rate).
    pub fn switches(&self) -> u64 {
        0
    }

    /// The underlying model's solver counters.
    pub fn total(&self) -> Counters {
        self.model.total()
    }

    /// The circuit calibration this path renders.
    pub fn calibration(&self) -> Calibration {
        self.model.calibration()
    }

    /// The delay at the host's rate, samples (up and down).
    pub fn latency(&self) -> f64 {
        let mut d = 0.0;
        let mut scale = 1.0;
        for (u, h) in self.up.iter().zip(&self.down) {
            d += (u.delay() + h.delay() as f64) * scale;
            scale *= 0.5;
        }
        d
    }

    /// One host sample in, one out.
    #[inline]
    pub fn process(&mut self, x: f64) -> f64 {
        let n = self.factor;
        self.buf[0] = x;
        let mut len = 1;
        for u in &mut self.up {
            for i in (0..len).rev() {
                let (a, b) = u.push(self.buf[i]);
                self.buf[2 * i] = a;
                self.buf[2 * i + 1] = b;
            }
            len *= 2;
        }
        debug_assert_eq!(len, n);
        for i in 0..n {
            self.buf[i] = self.model.step(self.buf[i])[self.read];
        }
        for h in &mut self.down {
            len /= 2;
            for i in 0..len {
                self.buf[i] = h.push(self.buf[2 * i], self.buf[2 * i + 1]);
            }
        }
        self.buf[0]
    }
}
