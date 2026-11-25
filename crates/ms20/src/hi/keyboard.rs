//! The keyboard's pitch CV at a held key, and what it drives: the divider's tap, IC4.a's
//! follower, the hold switch J23 into C6 (conducting, its gate drawn to the portamento feed by
//! R31), IC5 with its null, then R46, J26's normal and R207 to `vco1_cv`, and J24's normal to
//! `vco2_cv`, where both VCOs' ladders draw their input currents into their summing nodes.
//!
//! Offline ([`steady`]): the CV path, J26, R207, J24 and both converters with their cascodes
//! solved together at DC, the trigger and hold logic left out (they set J23's gate only) but
//! IC13.a's input bias kept, drawn through R141 from the bus. In real time ([`Keys`]): IC5's
//! output at each of the 37 keys from the offline solve of the CV path alone (its output
//! impedance is IC5's, so it does not depend on the load), then the output network in closed
//! form: the ladders draw `(cv - v0) / r`, exactly linear (`vco_expo::Table`).

use super::{vco_expo, vco_prep::Net};
use crate::calibration::Calibration;
use ms20_circuit::{
    Panel,
    circuit::{self, keyboard::Ladder},
    devices as md,
    part::{Kind, Part, Section},
};

/// The trigger and hold logic's parts (they set J23's gate and make the trigger; at a held key
/// J23 conducts with its gate at the portamento feed's voltage through R31).
const LOGIC: &[&str] = &[
    "R88",
    "R87",
    "IC13.a",
    "R85",
    "C17",
    "R84",
    "R83",
    "IC13.b",
    "D11",
    "R82",
    "R81",
    "R80",
    "LED2",
    "R89",
    "C21",
    "R142",
    "Q16",
    "R140",
    "R143",
    "C20",
    "C19",
    "R139",
    "R137",
    "R135",
    "C18",
    "Q15",
    "Q14",
    "R138",
    "R136",
    "D13",
    "D12",
    "D_HOLD_UNNUMBERED",
    "Q13",
    "R86",
    "R133",
    "R134",
    "R132",
];

/// The keyboard's CV path with `key` (0 to 36) pressed, PORTAMENTO's taper and C6 as `cal`'s build
/// has them.
pub fn cv_parts(panel: &Panel, cal: &Calibration, key: usize) -> Result<Vec<Part>, String> {
    if key > 36 {
        return Err("a key is 0 to 36".into());
    }
    Ok(circuit::keyboard::parts_for_keys_built(
        panel,
        &cal.trims,
        Ladder::DrawingRegular18,
        &[key],
        cal.build.tapers,
        cal.build.hold_cap,
    )
    .into_iter()
    .filter(|p| !LOGIC.contains(&p.refdes.as_str()))
    .collect())
}

/// IC13.a's inverting input's bias current, drawn through R141 from the bus, A (OA4558's).
fn detect_bias() -> f64 {
    md::OA4558.ib
}

/// The offline steady state at a held key: `vco1_cv`, and the currents both VCOs' cascodes draw
/// from their ramps (held at 10.5 V), at `exp_control`.
pub fn steady(
    panel: &Panel,
    cal: &Calibration,
    key: usize,
    exp: f64,
) -> Result<(f64, f64, f64), String> {
    let mut parts = cv_parts(panel, cal, key)?;
    for section in [Section::Vco1, Section::Vco2] {
        parts.extend(vco_expo::parts(section, panel, cal)?);
    }
    let vco2 = circuit::section_with(Section::Vco2, panel, &cal.trims, cal.build)?;
    parts.extend(vco2.into_iter().filter(|p| p.refdes == "J24.normal"));
    let mut net = Net::of_parts(Section::Vco1, &parts)?;
    net.inject("keyboard_key_detect_minus", detect_bias())?;
    net.fix("exp_control", exp)?;
    net.fix("vco1_ramp", 10.5)?;
    net.fix("vco2_ramp", 10.5)?;
    let x = net.dc(&[])?;
    let v = |n: &str| {
        net.index(n)
            .map(|k| x[k])
            .ok_or_else(|| format!("missing {n}"))
    };
    Ok((
        v("vco1_cv")?,
        (v("vco1_ramp")? - v("vco1_sink_drain")?) / 1e4,
        (v("vco2_ramp")? - v("vco2_sink_drain")?) / 1e4,
    ))
}

/// IC5's output at `key`, from the CV path alone (offline).
pub fn buffered(panel: &Panel, cal: &Calibration, key: usize) -> Result<f64, String> {
    let parts = cv_parts(panel, cal, key)?;
    let mut net = Net::of_parts(Section::Keyboard, &parts)?;
    net.inject("keyboard_key_detect_minus", detect_bias())?;
    let x = net.dc(&[])?;
    net.index("keyboard_key_buffered")
        .map(|k| x[k])
        .ok_or_else(|| "missing IC5's output".into())
}

/// The keyboard and its loads in real time, at one panel and calibration.
#[derive(Debug, Clone)]
pub struct Keys {
    /// IC5's output at each key, V.
    pub buffered: [f64; 37],
    /// R46 plus J26's normal, ohm; R207 and its rail; J24's normal.
    r_out: f64,
    r_pull: f64,
    v_pull: f64,
    r_link: f64,
    /// Each VCO's ladder law (cv - v0) / r.
    ladders: [(f64, f64); 2],
}

impl Keys {
    pub fn new(
        panel: &Panel,
        cal: &Calibration,
        tables: [&vco_expo::Table; 2],
    ) -> Result<Self, String> {
        let mut buffered = [0.0; 37];
        for (k, b) in buffered.iter_mut().enumerate() {
            *b = buffered_at(panel, cal, k)?;
        }
        let kb = circuit::section_with(Section::Keyboard, panel, &cal.trims, cal.build)?;
        let ohms = |parts: &[Part], name: &str| {
            parts
                .iter()
                .find_map(|p| match p.kind {
                    Kind::R(v) | Kind::Link(v) if p.refdes == name => Some(v),
                    _ => None,
                })
                .ok_or_else(|| format!("missing {name}"))
        };
        let vco2 = circuit::section_with(Section::Vco2, panel, &cal.trims, cal.build)?;
        Ok(Self {
            buffered,
            r_out: ohms(&kb, "R46")? + ohms(&kb, "J26.normal")?,
            r_pull: ohms(&kb, "R207")?,
            v_pull: circuit::RAILS[0].1,
            r_link: ohms(&vco2, "J24.normal")?,
            ladders: [tables[0].ladder(), tables[1].ladder()],
        })
    }

    /// The two VCOs' CVs (`vco1_cv`, `vco2_cv`) when IC5's output is `v`: the output network's
    /// nodal equations, solved in closed form.
    pub fn cvs(&self, v: f64) -> (f64, f64) {
        let [(v1, r1), (v2, r2)] = self.ladders;
        // vco2_cv: (c1 - c2) / r_link = (c2 - v2) / r2, so c2 = (c1 r2 + v2 r_link) / (r2 + r_link).
        let k2 = r2 / (r2 + self.r_link);
        let o2 = v2 * self.r_link / (r2 + self.r_link);
        // vco1_cv: (v - c1) / r_out + (v_pull - c1) / r_pull = (c1 - v1) / r1 + (c1 - c2) / r_link.
        let g = 1.0 / self.r_out + 1.0 / self.r_pull + 1.0 / r1 + (1.0 - k2) / self.r_link;
        let c1 = (v / self.r_out + self.v_pull / self.r_pull + v1 / r1 + o2 / self.r_link) / g;
        (c1, k2 * c1 + o2)
    }

    /// `vco2_cv` when `vco1_cv` is `c1` (J24's normal into VCO 2's ladder).
    pub fn vco2_cv(&self, c1: f64) -> f64 {
        let (v2, r2) = self.ladders[1];
        (c1 * r2 + v2 * self.r_link) / (r2 + self.r_link)
    }

    /// Updates both VCOs' ladder laws `(v_sum, r)` when a range switch changes (no allocation).
    pub fn set_ladders(&mut self, ladders: [(f64, f64); 2]) {
        self.ladders = ladders;
    }

    /// IC5's target voltage for a MIDI note: exact `buffered[0..37]` for C2..C5 (MIDI 36..=72),
    /// geometrically extrapolated in Hz/V outside the 37-key bed and clamped to the converter's
    /// valid CV range (`[0.25, 10.5]` V).
    pub fn midi_voltage(&self, note: u8) -> f64 {
        let v = if (36..=72).contains(&note) {
            self.buffered[(note - 36) as usize]
        } else if note < 36 {
            self.buffered[0] * libm::exp2((note as f64 - 36.0) / 12.0)
        } else {
            self.buffered[36] * libm::exp2((note as f64 - 72.0) / 12.0)
        };
        v.clamp(vco_expo::CV_GRID.0, 10.5)
    }
}

fn buffered_at(panel: &Panel, cal: &Calibration, key: usize) -> Result<f64, String> {
    buffered(panel, cal, key)
}
