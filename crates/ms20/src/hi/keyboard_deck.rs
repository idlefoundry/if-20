//! The portamento bench's network and timing, shared by the offline solve
//! (`examples/portamento_probe.rs`) and ngspice's deck (`tests/portamento.rs`): the whole keyboard
//! section with keys 12 and 24 on separate contacts, J24's normal, both converters' ladders as
//! resistors into their summing nodes (held at the converters' own voltages, which are within
//! nanovolts of the converters' at these currents); at rest for 1 s, key 12 from 1.000005 s for
//! twelve portamento time constants (50 ms at least), released, key 24 half a millisecond later.
//! Every part, C6 and PORTAMENTO's taper included, is the calibration's.

use super::{pitch::portamento_tau, vco_expo::Table};
use crate::calibration::Calibration;
use ms20_circuit::{
    Panel,
    circuit::{self, keyboard::Ladder},
    part::{Part, Section},
};

/// Both ladders' node, summing voltage and resistance, ohm.
pub type Ladders = [(String, f64, f64); 2];

/// The bench's times: key 12 on and off, key 24 on, the end, s.
pub fn times(panel: &Panel, cal: &Calibration) -> Result<[f64; 4], String> {
    let tau = portamento_tau(panel, cal)?;
    let on = 1.000005;
    let off = on + (12.0 * tau).max(0.05);
    Ok([on, off, off + 5e-4, off + 5e-4 + 10.0 * tau.max(2e-3)])
}

/// The longest step, s.
pub fn step(panel: &Panel, cal: &Calibration) -> Result<f64, String> {
    Ok((portamento_tau(panel, cal)? / 200.0).clamp(1e-6, 1e-4))
}

/// The bench's parts, and both ladders' (node, summing voltage, ohm).
pub fn parts(panel: &Panel, cal: &Calibration) -> Result<(Vec<Part>, Ladders), String> {
    let mut parts = keyboard(panel, cal, &[12, 24]);
    for p in parts.iter_mut().filter(|p| p.refdes == "KEY24") {
        p.nodes[2] = "key_pressed_b".into();
    }
    parts.extend(
        circuit::section_with(Section::Vco2, panel, &cal.trims, cal.build)?
            .into_iter()
            .filter(|p| p.refdes == "J24.normal"),
    );
    let mut ladders = Vec::new();
    for (section, cv) in [(Section::Vco1, "vco1_cv"), (Section::Vco2, "vco2_cv")] {
        let (v, r) = Table::new(section, panel, cal)?.ladder();
        ladders.push((cv.to_string(), v, r));
    }
    let ladders: Ladders = ladders.try_into().map_err(|_| "two ladders")?;
    Ok((parts, ladders))
}

/// A key sequence's bench: the whole keyboard section with a contact for each key in `keys`, each
/// on its own control (`key_pressed_{k}`, key `keys[0]` on `key_pressed`), J24 and the ladders as
/// in [`parts`].
pub fn sequence_parts(
    panel: &Panel,
    cal: &Calibration,
    keys: &[usize],
) -> Result<(Vec<Part>, Ladders), String> {
    let mut parts = keyboard(panel, cal, keys);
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
    let (base, ladders) = self::parts(panel, cal)?;
    parts.extend(base.into_iter().filter(|p| p.refdes == "J24.normal"));
    Ok((parts, ladders))
}

/// The keyboard section with a contact for each of `keys`, as `cal`'s build has it.
fn keyboard(panel: &Panel, cal: &Calibration, keys: &[usize]) -> Vec<Part> {
    circuit::keyboard::parts_for_keys_built(
        panel,
        &cal.trims,
        Ladder::DrawingRegular18,
        keys,
        cal.build.tapers,
        cal.build.hold_cap,
    )
}
