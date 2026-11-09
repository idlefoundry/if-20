//! The transcription's typed parts (`ms20_circuit::part`) as plugin-kit's circuit engine reads
//! them (`plugin_kit_circuit::part`), and the device cards as its library: the same circuit the
//! lab writes for ngspice (`ms20-lab`'s `netlist.rs` and `models.rs`), element for element.
//!
//! What the conversion does, each as the lab's netlist does it:
//! - a part's reference gains its chip instance (`IC1A_R5` for `R5` of instance `IC1A`), as the
//!   netlist's element names do, so the engine's internal node names stay unique;
//! - a pot or trimmer becomes its two resistors, at the lab's halves (the lower section clamped
//!   to `POT_MIN` and `r - POT_MIN`, the upper the rest: the kit's halves differ at the ends by
//!   `POT_MIN`), and a rheostat one resistor;
//! - a CMOS chip (`Subcircuit`) is expanded into its MOS transistors, protection networks and
//!   pad junctions as `models::cmos` writes its subcircuit, and the transistor pair
//!   `Q2SC1583PAIR` into its two transistors;
//! - a drawn boundary is left out, as the netlist comments it out.
//!
//! [`parts_with`] with [`Lm13600::Ota`] instead takes each LM13600 section's amplifier (its bias
//! mirror, input pair and output mirrors, 11 transistors and 4 diodes) as the kit's
//! transconductance device on [`LM13600_OTA`], fitted to those transistors (D107); its Darlington
//! buffer stays as its two transistors. That is a fit beside the drawn circuit, not the drawing.
//!
//! The parts the engine has no model for here (the key contacts' switches, the regulators, the
//! comparators, whose state the lab references to their negative rail and the kit's to ground,
//! the null-port op-amps and the photocoupler) are refused with an error, not approximated.

use ms20_circuit::devices as md;
use ms20_circuit::part::{self as mp, POT_MIN};
use plugin_kit_circuit::devices as kd;
use plugin_kit_circuit::net::{Circuit, Opts};
use plugin_kit_circuit::part::{self as kp};
use std::sync::OnceLock;

/// The op-amp macromodel's clamp, as `models::opamp` writes it: the softplus knee, V, and the
/// clamp's conductance, S.
pub const OPAMP_CLAMP_KNEE: f64 = 0.01;
pub const OPAMP_CLAMP_G: f64 = 0.01;

/// ngspice's defaults where the lab's cards leave a value to it: the MOS bulk junctions'
/// saturation current, A, and the transient's RELTOL (the decks set none; a diode's breakdown
/// is matched to it).
pub const MOS_IS: f64 = 1e-14;
pub const RELTOL: f64 = 1e-3;

/// The protection and pad diodes' card: `models::cmos`'s `_PROTECT` (and `_JUNCTION` with the
/// pads' charge).
fn protect(name: &'static str, cjo: f64) -> kd::Diode {
    kd::Diode {
        name,
        is: 1e-14,
        n: 1.0,
        rs: 10.0,
        cjo,
        tt: 0.0,
        bv: f64::INFINITY,
        ibv: 0.0,
    }
}

fn leak<T>(v: Vec<T>) -> &'static [T] {
    Box::leak(v.into_boxed_slice())
}

/// A leaked list's references, as the kit's library holds its cards.
fn refs<T>(v: Vec<T>) -> &'static [&'static T] {
    leak(leak(v).iter().collect())
}

fn name(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

pub(crate) fn bjt(m: &md::Bjt) -> kd::Bjt {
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

pub(crate) fn diode(d: &md::Diode) -> kd::Diode {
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

pub(crate) fn jfet(j: &md::Jfet) -> kd::Jfet {
    let ohmic = j.ohmic();
    kd::Jfet {
        name: j.name,
        vto: j.vto,
        beta: j.beta,
        lambda: j.lambda,
        cgs: j.cgs,
        cgd: j.cgd,
        is: j.is,
        pb: j.pb,
        rd: ohmic.map_or(0.0, |o| o.rd),
        rs: ohmic.map_or(0.0, |o| o.rs),
    }
}

pub(crate) fn opamp(o: &md::OpAmp) -> kd::OpAmp {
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
        clamp_g: OPAMP_CLAMP_G,
        clamp_knee: OPAMP_CLAMP_KNEE,
    }
}

/// The MOS cards of a CMOS chip, as `models::cmos` writes them (W = L = 1 um, so beta is KP):
/// `_N`, `_N2` (the NAND's series pair, twice KP) and `_P`.
fn mos(m: &md::Cmos) -> [kd::Mos; 3] {
    let card = |suffix: &str, pmos: bool, vto: f64, beta: f64| kd::Mos {
        name: name(format!("{}_{suffix}", m.name)),
        pmos,
        vto,
        beta,
        lambda: m.lambda,
        is: MOS_IS,
    };
    [
        card("N", false, m.vto, m.kp),
        card("N2", false, m.vto, 2.0 * m.kp),
        card("P", true, -m.vto, m.kp),
    ]
}

/// How an LM13600 section reaches the engine: as its transistors (the drawing's equivalent
/// circuit, the default) or its amplifier as one transconductance device (D107).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lm13600 {
    #[default]
    Transistors,
    Ota,
}

/// The LM13600 section's amplifier as the kit's transconductance device, fitted to the section's
/// transistors (`examples/lm13600_fit.rs`, D107). Pins: bias input, inputs, V-, output, V+.
pub const LM13600_OTA: kd::Ota = kd::Ota {
    name: "LM13600_OTA",
    pins: &["iabc", "in-", "in+", "v-", "out", "v+"],
    gm_per_i: 1.0 / (2.0 * kd::VT),
    gain: 0.959,
    i_knee: 6e-3,
    beta_in: 150.0,
    vbias: 1.24,
    rout: 1e10,
    cout: 2e-12,
};

/// The parts of an LM13600 section's amplifier that [`Lm13600::Ota`] replaces.
const LM13600_AMPLIFIER: &[&str] = &[
    "Q1", "Q2", "D1", "Q4", "Q5", "D4", "Q6", "Q7", "D6", "Q10", "Q11", "D5", "Q8", "Q9",
];

/// Every device card the voice uses, both filter types' included, in the kit's form.
pub fn library() -> kd::Library {
    static LIBRARY: OnceLock<kd::Library> = OnceLock::new();
    *LIBRARY.get_or_init(|| {
        let bjts = md::BJTS.iter().chain(md::KLM307_BJTS).map(|m| bjt(m));
        let mut diodes: Vec<kd::Diode> = md::DIODES
            .iter()
            .chain(md::KLM307_DIODES)
            .map(|d| diode(d))
            .collect();
        diodes.push(diode(&md::DRECTIFIER));
        let mut mosfets = Vec::new();
        for m in md::CMOS {
            diodes.push(protect(name(format!("{}_PROTECT", m.name)), 0.0));
            if m.junction_c != 0.0 {
                diodes.push(protect(name(format!("{}_JUNCTION", m.name)), m.junction_c));
            }
            mosfets.extend(mos(m));
        }
        kd::Library {
            bjts: refs(bjts.collect()),
            diodes: refs(diodes),
            jfets: refs(md::JFETS.iter().map(|j| jfet(j)).collect()),
            opamps: refs(md::OPAMPS.iter().map(|o| opamp(o)).collect()),
            mos: refs(mosfets),
            otas: refs(vec![LM13600_OTA]),
            ..kd::Library::default()
        }
    })
}

/// The library and the voice's ideal rails (`circuit::RAILS`).
pub fn circuit() -> Circuit {
    Circuit {
        library: library(),
        rails: ms20_circuit::circuit::RAILS
            .iter()
            .map(|&(n, v)| (n.to_string(), v))
            .collect(),
    }
}

/// The network's options as the lab's decks run: no `rshunt`, ngspice's RELTOL, the time-varying
/// sources at `sources`.
pub fn opts(sources: &[&str]) -> Opts {
    Opts {
        sources: sources.iter().map(|s| s.to_string()).collect(),
        reltol: RELTOL,
        rshunt: None,
        ..Opts::default()
    }
}

fn diode_name(library: &kd::Library, n: &str) -> Result<&'static str, String> {
    library
        .diodes
        .iter()
        .find(|d| d.name == n)
        .map(|d| d.name)
        .ok_or_else(|| format!("no diode card {n}"))
}

fn mos_name(library: &kd::Library, n: &str) -> Result<&'static str, String> {
    library
        .mos
        .iter()
        .find(|m| m.name == n)
        .map(|m| m.name)
        .ok_or_else(|| format!("no MOS card {n}"))
}

/// The netlist's element name without its letter (`eg2_ic22`), as `netlist::element` writes it.
fn element(p: &mp::Part) -> String {
    let reference: String = p
        .refdes
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect();
    if p.instance.is_empty() {
        format!("{}_{reference}", p.section.id())
    } else {
        format!("{}_{}_{reference}", p.section.id(), p.instance)
    }
}

/// The lab's pot halves (`netlist::pot_halves`): (terminal 3 to wiper, wiper to terminal 1).
pub fn pot_halves(r: f64, fraction: f64) -> Result<(f64, f64), String> {
    if !r.is_finite()
        || r <= 2.0 * POT_MIN
        || !fraction.is_finite()
        || !(0.0..=1.0).contains(&fraction)
    {
        return Err("invalid pot value or fraction".into());
    }
    let lower = (r * fraction).clamp(POT_MIN, r - POT_MIN);
    Ok((r - lower, lower))
}

struct Out<'a> {
    from: &'a mp::Part,
    refdes: String,
    parts: Vec<kp::Part>,
}

impl Out<'_> {
    fn push(&mut self, suffix: &str, kind: kp::Kind, nodes: Vec<String>) {
        let refdes = if suffix.is_empty() {
            self.refdes.clone()
        } else {
            format!("{}.{suffix}", self.refdes)
        };
        self.parts.push(kp::Part {
            refdes,
            kind,
            nodes,
            section: self.from.section.id().to_string(),
            block: self.from.block,
            pins: self.from.pins,
            note: self.from.note,
        });
    }
}

/// A CMOS chip's subcircuit as `models::cmos` writes it, its ports on `nodes` and its internal
/// nodes named after the element (`x_eg2_ic22#g1`).
fn cmos(
    out: &mut Out,
    m: &md::Cmos,
    nodes: &[String],
    library: &kd::Library,
) -> Result<(), String> {
    let ports: &[&str] = match m.kind {
        md::CmosKind::Array4007 => &[
            "p1", "p2", "p3", "p4", "p5", "p6", "vn", "p8", "p9", "p10", "p11", "p12", "p13", "vp",
        ],
        md::CmosKind::Inverter => &["in", "out", "vp", "vn"],
        md::CmosKind::Nand => &["a", "b", "out", "vp", "vn"],
    };
    if ports.len() != nodes.len() {
        return Err(format!(
            "{}: {} terminals for {}",
            out.refdes,
            nodes.len(),
            m.name
        ));
    }
    let id = format!("x_{}", element(out.from));
    let node = |local: &str| -> String {
        match ports.iter().position(|p| *p == local) {
            Some(i) => nodes[i].clone(),
            None => format!("{id}#{local}"),
        }
    };
    let n = |locals: &[&str]| locals.iter().map(|l| node(l)).collect::<Vec<_>>();
    let protect_d = diode_name(library, &format!("{}_PROTECT", m.name))?;
    let (pn, pn2, pp) = (
        mos_name(library, &format!("{}_N", m.name))?,
        mos_name(library, &format!("{}_N2", m.name))?,
        mos_name(library, &format!("{}_P", m.name))?,
    );
    let protection = |out: &mut Out, port: &str, gate: &str| {
        out.push(
            &format!("R{port}"),
            kp::Kind::R(m.protection_r),
            n(&[port, gate]),
        );
        out.push(
            &format!("D{port}hi"),
            kp::Kind::D(protect_d),
            n(&[port, "vp"]),
        );
        out.push(
            &format!("D{port}lo"),
            kp::Kind::D(protect_d),
            n(&["vn", port]),
        );
        out.push(&format!("C{port}"), kp::Kind::C(m.cin), n(&[gate, "vn"]));
        out.push(&format!("R{port}leak"), kp::Kind::R(1e12), n(&[gate, "vn"]));
    };
    let inverter = |out: &mut Out, stage: &str, input: &str, o: &str| {
        out.push(
            &format!("Mp{stage}"),
            kp::Kind::M(pp),
            n(&[o, input, "vp", "vp"]),
        );
        out.push(
            &format!("Mn{stage}"),
            kp::Kind::M(pn),
            n(&[o, input, "vn", "vn"]),
        );
    };
    match m.kind {
        md::CmosKind::Array4007 => {
            for (p, g) in [("p3", "g2"), ("p6", "g1"), ("p10", "g3")] {
                protection(out, p, g);
            }
            for (r, d, g, s, b, model) in [
                ("Mp1", "p13", "g1", "vp", "vp", pp),
                ("Mn1", "p8", "g1", "vn", "vn", pn),
                ("Mp2", "p1", "g2", "p2", "vp", pp),
                ("Mn2", "p5", "g2", "p4", "vn", pn),
                ("Mp3", "p12", "g3", "p11", "vp", pp),
                ("Mn3", "p12", "g3", "p9", "vn", pn),
            ] {
                out.push(r, kp::Kind::M(model), n(&[d, g, s, b]));
            }
            let pad = if m.junction_c == 0.0 {
                protect_d
            } else {
                diode_name(library, &format!("{}_JUNCTION", m.name))?
            };
            for p in ["p1", "p2", "p4", "p5", "p8", "p9", "p11", "p12", "p13"] {
                out.push(&format!("D{p}hi"), kp::Kind::D(pad), n(&[p, "vp"]));
                out.push(&format!("D{p}lo"), kp::Kind::D(pad), n(&["vn", p]));
            }
        }
        md::CmosKind::Inverter => {
            protection(out, "in", "gate");
            inverter(out, "1", "gate", "out");
            out.push("Cout", kp::Kind::C(m.cout), n(&["out", "vn"]));
        }
        md::CmosKind::Nand => {
            protection(out, "a", "ga");
            protection(out, "b", "gb");
            out.push("Mp1", kp::Kind::M(pp), n(&["nand", "ga", "vp", "vp"]));
            out.push("Mp2", kp::Kind::M(pp), n(&["nand", "gb", "vp", "vp"]));
            out.push("Mn1", kp::Kind::M(pn2), n(&["nand", "ga", "series", "vn"]));
            out.push("Mn2", kp::Kind::M(pn2), n(&["series", "gb", "vn", "vn"]));
            out.push("Cseries", kp::Kind::C(m.cout), n(&["series", "vn"]));
            out.push("Rseries", kp::Kind::R(1e12), n(&["series", "vn"]));
            out.push("Cnand", kp::Kind::C(m.cout), n(&["nand", "vn"]));
            inverter(out, "buf1", "nand", "buffer");
            inverter(out, "buf2", "buffer", "out");
            out.push("Cbuffer", kp::Kind::C(m.cout), n(&["buffer", "vn"]));
            out.push("Cout", kp::Kind::C(m.cout), n(&["out", "vn"]));
        }
    }
    Ok(())
}

/// The parts in the engine's form, as the lab's netlist writes them for ngspice.
pub fn parts(parts: &[mp::Part]) -> Result<Vec<kp::Part>, String> {
    parts_with(parts, Lm13600::Transistors)
}

/// An LM13600 section's amplifier as [`LM13600_OTA`] on its pins, read from its transistors'
/// terminals: the bias input and V- from Q1, the inputs from Q4's and Q5's bases, the output
/// from Q11's collector and V+ from Q6's emitter.
fn lm13600_ota(section: &[&mp::Part]) -> Result<Vec<String>, String> {
    let terminal = |r: &str, i: usize| -> Result<String, String> {
        section
            .iter()
            .find(|p| p.refdes == r)
            .map(|p| p.nodes[i].clone())
            .ok_or_else(|| format!("an LM13600 section without its {r}"))
    };
    Ok(vec![
        terminal("Q1", 0)?,
        terminal("Q4", 1)?,
        terminal("Q5", 1)?,
        terminal("Q1", 2)?,
        terminal("Q11", 0)?,
        terminal("Q6", 2)?,
    ])
}

/// [`parts`], with the LM13600 sections as `lm13600` says.
pub fn parts_with(parts: &[mp::Part], lm13600: Lm13600) -> Result<Vec<kp::Part>, String> {
    let library = library();
    let mut result = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for p in parts {
        if p.nodes.len() != p.kind.arity() || !seen.insert(element(p)) {
            return Err(format!(
                "invalid or duplicate part {} in {}",
                p.refdes,
                p.section.id()
            ));
        }
        let refdes = if p.instance.is_empty() {
            p.refdes.clone()
        } else {
            format!("{}_{}", p.instance, p.refdes)
        };
        let mut out = Out {
            from: p,
            refdes,
            parts: Vec::new(),
        };
        let nodes = p.nodes.clone();
        if lm13600 == Lm13600::Ota
            && p.board == mp::Board::Lm13600
            && LM13600_AMPLIFIER.contains(&p.refdes.as_str())
        {
            if p.refdes == "Q1" {
                let section: Vec<&mp::Part> = parts
                    .iter()
                    .filter(|q| {
                        q.board == mp::Board::Lm13600
                            && q.section == p.section
                            && q.instance == p.instance
                    })
                    .collect();
                out.refdes = format!("{}_OTA", p.instance);
                out.push("", kp::Kind::Ota(LM13600_OTA.name), lm13600_ota(&section)?);
                result.extend(out.parts);
            }
            continue;
        }
        match p.kind {
            mp::Kind::Boundary { .. } => {}
            mp::Kind::R(v) => out.push("", kp::Kind::R(v), nodes),
            mp::Kind::Link(v) => out.push("", kp::Kind::Link(v), nodes),
            mp::Kind::C(v) => out.push("", kp::Kind::C(v), nodes),
            mp::Kind::Ce(v) => out.push("", kp::Kind::Ce(v), nodes),
            mp::Kind::Pot { r, pos, .. } | mp::Kind::Trim { r, pos } => {
                let (up, lo) = pot_halves(r, pos).map_err(|e| format!("{}: {e}", p.refdes))?;
                out.push(
                    "u",
                    kp::Kind::R(up),
                    vec![nodes[0].clone(), nodes[1].clone()],
                );
                out.push(
                    "l",
                    kp::Kind::R(lo),
                    vec![nodes[1].clone(), nodes[2].clone()],
                );
            }
            mp::Kind::Rheostat { r, pos, .. } => {
                pot_halves(r, pos).map_err(|e| format!("{}: {e}", p.refdes))?;
                out.push("", kp::Kind::R((r * pos).max(POT_MIN)), nodes)
            }
            mp::Kind::Q(m) => out.push("", kp::Kind::Q(m), nodes),
            mp::Kind::D(m) => out.push("", kp::Kind::D(m), nodes),
            mp::Kind::J(m) => out.push("", kp::Kind::J(m), nodes),
            mp::Kind::OpAmp(m) => out.push("", kp::Kind::OpAmp(m), nodes),
            mp::Kind::Subcircuit { model, .. } => {
                if let Some(m) = md::CMOS.iter().find(|m| m.name == model) {
                    cmos(&mut out, m, &nodes, &library)?;
                } else if model == "Q2SC1583PAIR" {
                    // b1 c1 e c2 b2, as `models::library` writes the pair.
                    let n = |i: [usize; 3]| i.iter().map(|&k| nodes[k].clone()).collect();
                    out.push("Q1", kp::Kind::Q("Q2SC1583"), n([1, 0, 2]));
                    out.push("Q2", kp::Kind::Q("Q2SC1583"), n([3, 4, 2]));
                } else {
                    return Err(format!("{}: no model for subcircuit {model}", p.refdes));
                }
            }
            mp::Kind::KeyContact
            | mp::Kind::Schmitt(_)
            | mp::Kind::Regulator(_)
            | mp::Kind::Comparator(_) => {
                return Err(format!(
                    "{} in {}: the engine has no model for {:?} here",
                    p.refdes,
                    p.section.id(),
                    p.kind
                ));
            }
        }
        result.extend(out.parts);
    }
    Ok(result)
}

/// The resistance an ideal bench source drives a node through when a capacitor is on that node,
/// ohm: the engine's inputs carry no capacitor (their derivative is not an input), and ngspice's
/// ideal source has none. A milliohm moves the node by its current times 1e-3 V.
pub const SOURCE_LINK: f64 = 1e-3;

/// The input that drives `node` from an ideal bench source: `node` itself, or, where a
/// capacitor is on it, `node#source` behind [`SOURCE_LINK`] (added to `parts`).
pub fn drive(parts: &mut Vec<kp::Part>, node: &str) -> String {
    let capacitor = parts.iter().any(|p| {
        matches!(p.kind, kp::Kind::C(_) | kp::Kind::Ce(_) | kp::Kind::Cbp(_))
            && p.nodes.iter().any(|n| n == node)
    });
    if !capacitor {
        return node.to_string();
    }
    let input = format!("{node}#source");
    parts.push(kp::Part {
        refdes: format!("{node}.SOURCE"),
        kind: kp::Kind::Link(SOURCE_LINK),
        nodes: vec![input.clone(), node.to_string()],
        section: "bench".to_string(),
        block: "",
        pins: "",
        note: "",
    });
    input
}
