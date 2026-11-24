//! VCO 1's pulse-width reference: IC2.a compares the saw with VR9's wiper, and VR9's top is the
//! PW divider. On a build with the PWM IN jack (`circuit::PwmIn::Reference20261123`) the divider is
//! the jack's normal, R10 402 kΩ and R11 100 kΩ, joined to VR9's top by the jack's switched contact
//! (`PwmIn.normal`); on the drawn builds R10 300 kΩ and R11 100 kΩ meet at VR9's top. Either way the
//! network is read from the build's parts, so the real-time VCO path takes the normal's voltage
//! from here rather than from a fixed list of resistors. A cable in the jack (opening the normal
//! and driving VR9's top) is outside stage 1.

use super::lin::Lin;
use crate::adapt;
use crate::calibration::Calibration;
use ms20_circuit::devices as md;
use ms20_circuit::part::{Kind, Part, Section};
use ms20_circuit::{Panel, circuit};

/// The PW reference's network: the divider, the jack's normal where the build has one, VR9 and R12.
pub const PARTS: [&str; 5] = ["R10", "R11", "PwmIn.normal", "VR9", "R12"];

/// The PW reference at DC, V.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reference {
    /// VR9's top: the normal's voltage loaded by VR9 and R12 (where a cable would drive it).
    pub top: f64,
    /// VR9's wiper, IC2.a's non-inverting input: the threshold the saw is compared with.
    pub threshold: f64,
}

/// The PW reference of `cal` at `panel`'s PW (an electrical fraction), with IC2.a's input bias
/// current drawn from the wiper. Not for the audio thread (it builds VCO 1's section).
pub fn reference(cal: &Calibration, panel: &Panel) -> Result<Reference, String> {
    let typed = cal.parts(&[Section::Vco1], panel)?;
    let find = |name: &str| typed.iter().find(|p| p.refdes == name);
    let vr9 = find("VR9").ok_or("VCO 1 has no VR9")?;
    let (top, wiper) = (vr9.nodes[0].clone(), vr9.nodes[1].clone());
    let mut l = Lin::new(&[]);
    for (name, v) in circuit::RAILS {
        l.fixed(name, v);
    }
    let mut taken = 0;
    for name in PARTS {
        let Some(p) = find(name) else {
            // Only the jack's normal is absent on a build without the jack.
            if name == "PwmIn.normal" && !cal.build.pwm_in.jack() {
                continue;
            }
            return Err(format!("VCO 1 has no {name}"));
        };
        resistive(&mut l, p)?;
        taken += 1;
    }
    if cal.build.pwm_in.jack() != (taken == PARTS.len()) {
        return Err("the PWM IN normal does not match the build".into());
    }
    let ic2 = find("IC2.a").ok_or("VCO 1 has no IC2.a")?;
    let Kind::OpAmp(model) = ic2.kind else {
        return Err("IC2.a is not an amplifier".into());
    };
    if ic2.nodes[0] != wiper {
        return Err("IC2.a's non-inverting input is not VR9's wiper".into());
    }
    let card = md::OPAMPS
        .iter()
        .copied()
        .find(|m| m.name == model)
        .ok_or_else(|| format!("no op-amp card {model}"))?;
    // The input's bias current, out of the input (`ib` signed as the lab writes it).
    l.inj(&wiper, 0, -card.ib);
    l.read(&[(&top, 1.0)]);
    l.read(&[(&wiper, 1.0)]);
    let r = l.reduce(0.0).map_err(|e| format!("PW reference: {e}"))?;
    let out = Reference {
        top: r.bo[(0, 0)],
        threshold: r.bo[(1, 0)],
    };
    if !out.top.is_finite() || !out.threshold.is_finite() {
        return Err("non-finite PW reference".into());
    }
    Ok(out)
}

fn resistive(l: &mut Lin, p: &Part) -> Result<(), String> {
    let n = &p.nodes;
    match p.kind {
        Kind::R(v) | Kind::Link(v) => l.r(&n[0], &n[1], v),
        Kind::Pot { r, pos, .. } | Kind::Trim { r, pos } => {
            let (up, lo) = adapt::pot_halves(r, pos).map_err(|e| format!("{}: {e}", p.refdes))?;
            l.r(&n[0], &n[1], up);
            l.r(&n[1], &n[2], lo);
        }
        _ => return Err(format!("{} is not resistive", p.refdes)),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The normal's voltage by hand (the build report): 15 V × (R11 ∥ (VR9 + R12)) over R10 plus
    /// that, 2.77 V with the jack's 402 kΩ and 3.49 V with the drawn 300 kΩ; the wiper follows PW.
    #[test]
    fn the_normal_is_the_builds() {
        let mut p = Panel::default();
        for (cal, r10) in [
            (Calibration::REFERENCE_2026_11_23, 402e3),
            (Calibration::REFERENCE_2026_11_06, 300e3),
        ] {
            p.pulse_width = 0.0;
            let r = reference(&cal, &p).expect("reference");
            let load = 1.0 / (1.0 / 100e3 + 1.0 / (1e6 + 1e3));
            let hand = 15.0 * load / (r10 + load);
            eprintln!(
                "R10 {r10}: top {:.6} V (by hand {hand:.6}), threshold {:.6} V",
                r.top, r.threshold
            );
            // The bias current moves it microvolts.
            assert!((r.top - hand).abs() < 2e-3, "{} against {hand}", r.top);
            p.pulse_width = 0.5;
            let half = reference(&cal, &p).expect("half");
            assert!(half.threshold < 0.6 * half.top && half.threshold > 0.4 * half.top);
        }
    }
}
