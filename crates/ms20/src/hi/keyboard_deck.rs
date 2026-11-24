//! The portamento bench's network and timing, shared by the offline solve
//! (`examples/portamento_probe.rs`) and ngspice's deck (`tests/portamento.rs`): the whole keyboard
//! section with keys 12 and 24 on separate contacts, J24's normal, both converters' ladders as
//! resistors into their summing nodes (held at the converters' own voltages, which are within
//! nanovolts of the converters' at these currents); at rest for 1 s, key 12 from 1.000005 s for
//! twelve portamento time constants (50 ms at least), released, key 24 half a millisecond later.

use super::{pitch::portamento_tau, vco_expo::Table};
use ms20_circuit::{
    Panel, Trims,
    circuit::{self, Build, keyboard::Ladder},
    part::{Part, Section},
};

pub const BUILD: Build = Build::REFERENCE_2026_11_06;
pub const TRIMS: Trims = Trims::REFERENCE_2026_11_06;

/// Both ladders' node, summing voltage and resistance, ohm.
pub type Ladders = [(String, f64, f64); 2];

/// The bench's times: key 12 on and off, key 24 on, the end, s.
pub fn times(panel: &Panel) -> Result<[f64; 4], String> {
    let tau = portamento_tau(panel, &TRIMS)?;
    let on = 1.000005;
    let off = on + (12.0 * tau).max(0.05);
    Ok([on, off, off + 5e-4, off + 5e-4 + 10.0 * tau.max(2e-3)])
}

/// The longest step, s.
pub fn step(panel: &Panel) -> Result<f64, String> {
    Ok((portamento_tau(panel, &TRIMS)? / 200.0).clamp(1e-6, 1e-4))
}

/// The bench's parts, and both ladders' (node, summing voltage, ohm).
pub fn parts(panel: &Panel) -> Result<(Vec<Part>, Ladders), String> {
    let mut parts =
        circuit::keyboard::parts_for_keys(panel, &TRIMS, Ladder::DrawingRegular18, &[12, 24]);
    for p in parts.iter_mut().filter(|p| p.refdes == "KEY24") {
        p.nodes[2] = "key_pressed_b".into();
    }
    parts.extend(
        circuit::section_with(Section::Vco2, panel, &TRIMS, BUILD)?
            .into_iter()
            .filter(|p| p.refdes == "J24.normal"),
    );
    let mut ladders = Vec::new();
    for (section, cv) in [(Section::Vco1, "vco1_cv"), (Section::Vco2, "vco2_cv")] {
        let (v, r) = Table::new(section, panel, &TRIMS, BUILD)?.ladder();
        ladders.push((cv.to_string(), v, r));
    }
    let ladders: Ladders = ladders.try_into().map_err(|_| "two ladders")?;
    Ok((parts, ladders))
}

/// A key sequence's bench: the whole keyboard section with a contact for each key in `keys`, each
/// on its own control (`key_pressed_{k}`, key `keys[0]` on `key_pressed`), J24 and the ladders as
/// in [`parts`].
pub fn sequence_parts(panel: &Panel, keys: &[usize]) -> Result<(Vec<Part>, Ladders), String> {
    let mut parts =
        circuit::keyboard::parts_for_keys(panel, &TRIMS, Ladder::DrawingRegular18, keys);
    for p in parts.iter_mut() {
        if let Some(k) = p
            .refdes
            .strip_prefix("KEY")
            .and_then(|k| k.parse::<usize>().ok())
            && keys.first() != Some(&k)
        {
            p.nodes[2] = format!("key_pressed_{k}");
        }
    }
    let (base, ladders) = self::parts(panel)?;
    parts.extend(base.into_iter().filter(|p| p.refdes == "J24.normal"));
    Ok((parts, ladders))
}
