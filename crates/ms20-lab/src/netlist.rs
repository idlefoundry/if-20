//! Writes the typed parts as ngspice lines and as a Markdown table.
//! Adapted from tr808-lab::netlist; electrical pot fractions are explicit.

use ms20_circuit::part::{Kind, POT_MIN, Part};
use std::{collections::HashSet, fmt::Write};

pub fn element(p: &Part) -> String {
    let letter = match p.kind {
        Kind::Boundary { .. } => '*',
        Kind::R(_)
        | Kind::Link(_)
        | Kind::Pot { .. }
        | Kind::Trim { .. }
        | Kind::Rheostat { .. } => 'r',
        Kind::KeyContact => 's',
        Kind::C(_) | Kind::Ce(_) => 'c',
        Kind::Q(_) => 'q',
        Kind::D(_) => 'd',
        Kind::J(_) => 'j',
        _ => 'x',
    };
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
    let instance = if p.instance.is_empty() {
        String::new()
    } else {
        format!("{}_", p.instance)
    };
    format!("{letter}_{}_{instance}{reference}", p.section.id())
}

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

fn validate(parts: &[Part]) -> Result<(), String> {
    let mut ids = HashSet::new();
    for p in parts {
        if p.refdes.is_empty() || p.nodes.len() != p.kind.arity() || !ids.insert(element(p)) {
            return Err(format!("invalid or duplicate part {}", p.refdes));
        }
        if p.nodes
            .iter()
            .any(|n| n.is_empty() || !n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
        {
            return Err(format!("invalid nodes for {}", p.refdes));
        }
        match p.kind {
            Kind::R(v) | Kind::Link(v) | Kind::C(v) | Kind::Ce(v) if !v.is_finite() || v <= 0.0 => {
                return Err(format!("invalid value for {}", p.refdes));
            }
            Kind::Pot { r, pos, .. } | Kind::Trim { r, pos } | Kind::Rheostat { r, pos, .. } => {
                pot_halves(r, pos)?;
            }
            _ => (),
        }
    }
    Ok(())
}

pub fn elements(parts: &[Part]) -> Result<String, String> {
    validate(parts)?;
    let mut s = String::new();
    for p in parts {
        let id = element(p);
        let n = &p.nodes;
        let line = match p.kind {
            Kind::Boundary { description, .. } => format!("{id} {} {description}", n.join(" ")),
            Kind::R(v) | Kind::Link(v) | Kind::C(v) | Kind::Ce(v) => {
                format!("{id} {} {} {v:e}", n[0], n[1])
            }
            Kind::Rheostat { r, pos, .. } => {
                format!("{id} {} {} {:e}", n[0], n[1], (r * pos).max(POT_MIN))
            }
            Kind::KeyContact => format!(
                ".model {id}_model SW(Ron=0.1 Roff=1e15 Vt=2.5 Vh=0)\n{id} {} {id}_model",
                n.join(" ")
            ),
            Kind::Q(m) | Kind::J(m) => format!("{id} {} {m}", n.join(" ")),
            Kind::D(m)
            | Kind::OpAmp(m)
            | Kind::Schmitt(m)
            | Kind::Comparator(m)
            | Kind::Regulator(m) => format!("{id} {} {m}", n.join(" ")),
            Kind::Subcircuit { model, .. } => format!("{id} {} {model}", n.join(" ")),
            Kind::Pot { r, pos, .. } | Kind::Trim { r, pos } => {
                let (up, lo) = pot_halves(r, pos)?;
                format!(
                    "{id}u {} {} {up:e}\n{id}l {} {} {lo:e}",
                    n[0], n[1], n[1], n[2]
                )
            }
        };
        for line in line.lines() {
            writeln!(s, "{line} $ {}", p.refdes).expect("write a string");
        }
    }
    Ok(s)
}

pub fn value(kind: &Kind) -> String {
    let units = |value: f64, scale: f64, unit: &str| {
        let number = format!("{:.6}", value / scale);
        format!(
            "{} {unit}",
            number.trim_end_matches('0').trim_end_matches('.')
        )
    };
    match kind {
        Kind::Boundary { description, .. } => (*description).into(),
        Kind::R(v) | Kind::Link(v) => {
            if *v >= 1e6 {
                units(*v, 1e6, "Mohm")
            } else if *v >= 1e3 {
                units(*v, 1e3, "kohm")
            } else {
                units(*v, 1.0, "ohm")
            }
        }
        Kind::C(v) | Kind::Ce(v) => {
            if *v >= 1e-6 {
                units(*v, 1e-6, "uF")
            } else if *v >= 1e-9 {
                units(*v, 1e-9, "nF")
            } else {
                units(*v, 1e-12, "pF")
            }
        }
        Kind::Pot { r, taper, pos } => format!("{r:e} ohm {}; fraction {pos}", taper.letter()),
        Kind::Trim { r, pos } => format!("{r:e} ohm; fraction {pos}"),
        Kind::Rheostat { r, taper, pos } => {
            format!("{r:e} ohm {}; rheostat fraction {pos}", taper.letter())
        }
        Kind::KeyContact => "Ideal key contact; 0.1 ohm closed".into(),
        Kind::Q(m)
        | Kind::D(m)
        | Kind::J(m)
        | Kind::OpAmp(m)
        | Kind::Schmitt(m)
        | Kind::Comparator(m)
        | Kind::Regulator(m) => (*m).into(),
        Kind::Subcircuit { model, .. } => (*model).into(),
    }
}

pub fn parts_table(parts: &[Part]) -> Result<String, String> {
    validate(parts)?;
    let mut s = String::from(
        "| Part | Value or model | Nodes, in terminal order | Pins | Note |\n|---|---|---|---|---|\n",
    );
    for p in parts {
        writeln!(
            s,
            "| {} | {} | {} | {} | {} |",
            if p.instance.is_empty() {
                p.refdes.clone()
            } else {
                format!("{}.{}", p.instance.to_ascii_uppercase(), p.refdes)
            },
            value(&p.kind),
            p.nodes.join(", "),
            p.pins,
            p.note
        )
        .expect("write a string");
    }
    Ok(s)
}
