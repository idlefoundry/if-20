//! The pitch path in real time, from a held key to both VCOs' ramps: the keyboard's CV
//! (`keyboard::Keys`) with portamento, the output network into both ladders, MASTER TUNE's
//! `exp_control` bus loaded by both converters' bases (`total::Bus`), both converters
//! (`vco_expo::Table`, PITCH and the trims as shifts) and both cores with their buffers and
//! cascodes (`vco_core` at `Boundary::Core`; VCO 2 at `Boundary::Loaded`, with its buffer's load).
//!
//! Portamento: C6 charges from IC4.a's follower through R30, VR10 and J23's channel, so IC5's
//! output moves as one exact first-order step a sample towards the key's steady value, its time
//! constant `(R30 + VR10 + r_on) C6` with J23's channel at its zero-bias resistance
//! `1 / (2 beta (-VTO))` plus its ohmic terminals. J23's gate follows the feed through R31 and C7
//! (1 ms) and moves that resistance during a glide; this is left out and recorded. Not here:
//! the trigger (`trigger`), the hold logic's delay after each new key, the waveshapers and PW. The
//! hold after release is [`PitchPath::release`].

use super::{
    keyboard::Keys,
    shapers::{Outputs, Shapers},
    total::Bus,
    vco_core::{Core, CoreMap},
    vco_expo::Table,
    vco_prep::Boundary,
};
use crate::calibration::Calibration;
use ms20_circuit::{
    Panel, circuit, devices as md,
    part::{Kind, Section},
};

/// Below this change a sample (V at IC5's output) the CV is still and the currents are kept.
const STILL: f64 = 1e-12;

/// Both VCOs' pitch path at one panel.
#[derive(Debug, Clone)]
pub struct PitchPath {
    keys: Keys,
    bus: Bus,
    tables: [Table; 2],
    shifts: [f64; 2],
    cores: [Core; 2],
    /// Portamento's step factor a sample, and IC5's output now and its target.
    glide: f64,
    v: f64,
    target: f64,
    /// The currents of the last CV.
    currents: [f64; 2],
    stale: bool,
    /// Both VCOs' waveshapers, when prepared ([`PitchPath::with_shapers`]).
    shapers: Option<Box<[Shapers; 2]>>,
}

impl PitchPath {
    /// Prepares the path at `panel` (tables and maps: a few seconds the first time in a process,
    /// off the audio thread).
    pub fn new(panel: &Panel, cal: &Calibration, rate: f64) -> Result<Self, String> {
        let t1 = Table::new(Section::Vco1, panel, cal)?;
        let t2 = Table::new(Section::Vco2, panel, cal)?;
        let keys = Keys::new(panel, cal, [&t1, &t2])?;
        let shifts = [
            t1.shift(Section::Vco1, panel, cal)?,
            t2.shift(Section::Vco2, panel, cal)?,
        ];
        let m1 = CoreMap::shared_at(Section::Vco1, cal, Boundary::Core)?;
        let m2 = CoreMap::shared_at(Section::Vco2, cal, Boundary::Loaded)?;
        let cores = [Core::new(m1, rate)?, Core::new(m2, rate)?];
        let glide = libm::exp(-1.0 / (rate * portamento_tau(panel, cal)?));
        let v = keys.buffered[24];
        Ok(Self {
            bus: Bus::new(panel, cal)?,
            keys,
            tables: [t1, t2],
            shifts,
            cores,
            glide,
            v,
            target: v,
            currents: [0.0; 2],
            stale: true,
            shapers: None,
        })
    }

    /// Holds `key` (0 to 36): IC5's output glides to its steady value.
    pub fn key(&mut self, key: usize) {
        self.target = self.keys.buffered[key.min(36)];
    }

    /// Releases every key: J23 is held off and C6 keeps its charge, so IC5's output stays where
    /// it is (the hold after release; at portamento 0 the circuit's release race moves it by up
    /// to 1.8 mV first, left out).
    pub fn release(&mut self) {
        self.target = self.v;
    }

    /// Sets IC5's output now and its target to `v` (C6 held there, as at rest).
    pub fn hold_at(&mut self, v: f64) {
        self.v = v;
        self.target = v;
        self.stale = true;
    }

    /// One output sample with `vco1_cv` given from outside (the keyboard solved at device level,
    /// for a comparison): the converters and cores as in [`PitchPath::tick`].
    pub fn tick_cv(&mut self, c1: f64) -> [f64; 2] {
        let c2 = self.keys.vco2_cv(c1);
        let [t1, t2] = &self.tables;
        let base = self.bus.bases(t1.input(c1), t2.input(c2));
        self.currents = [
            t1.current(c1, base + self.shifts[0]),
            t2.current(c2, base + self.shifts[1]),
        ];
        [
            self.cores[0].tick(self.currents[0]),
            self.cores[1].tick(self.currents[1]),
        ]
    }

    /// The currents both converters give now, A.
    pub fn currents(&self) -> [f64; 2] {
        self.currents
    }

    /// Prepares both VCOs' waveshapers (`hi::shapers`, VCO 1's triangle glitch included; off the
    /// audio thread), their coupling capacitors started at the path's present currents.
    pub fn with_shapers(
        mut self,
        panel: &Panel,
        cal: &Calibration,
        rate: f64,
    ) -> Result<Self, String> {
        self.advance();
        let mut out = Vec::with_capacity(2);
        for (k, section) in [Section::Vco1, Section::Vco2].into_iter().enumerate() {
            let map = self.cores[k].map();
            let mut sh = Shapers::new(section, panel, cal, rate)?;
            sh.prepare_glitch(panel, cal, map)?;
            let e = map.at(self.currents[k]);
            sh.start_between(
                e.threshold,
                map.end + self.currents[k] / e.capacitance * e.event,
            );
            out.push(sh);
        }
        let shapers: [Shapers; 2] = out.try_into().map_err(|_| "two shapers")?;
        self.shapers = Some(Box::new(shapers));
        Ok(self)
    }

    /// Moves IC5's output a sample and, if it moved, the currents.
    #[inline]
    fn advance(&mut self) {
        let next = self.target + (self.v - self.target) * self.glide;
        if (next - self.v).abs() > STILL || self.stale {
            self.v = next;
            let (c1, c2) = self.keys.cvs(self.v);
            let [t1, t2] = &self.tables;
            let base = self.bus.bases(t1.input(c1), t2.input(c2));
            self.currents = [
                t1.current(c1, base + self.shifts[0]),
                t2.current(c2, base + self.shifts[1]),
            ];
            self.stale = false;
        }
    }

    /// One output sample: both VCOs' band-limited ramps.
    #[inline]
    pub fn tick(&mut self) -> [f64; 2] {
        self.advance();
        [
            self.cores[0].tick(self.currents[0]),
            self.cores[1].tick(self.currents[1]),
        ]
    }

    /// One output sample with both VCOs' waveshapers (prepared by [`PitchPath::with_shapers`];
    /// without them, the default outputs).
    #[inline]
    pub fn tick_outputs(&mut self) -> [Outputs; 2] {
        self.advance();
        let mut out = [Outputs::default(); 2];
        for (k, o) in out.iter_mut().enumerate() {
            self.cores[k].tick(self.currents[k]);
            if let Some(sh) = self.shapers.as_mut() {
                *o = sh[k].tick(&self.cores[k]);
            }
        }
        out
    }

    pub fn core(&self, k: usize) -> &Core {
        &self.cores[k]
    }

    /// Both VCOs waveshapers, when prepared: for the voices hooks (`Shapers::set_saw_load`,
    /// `Shapers::watch`, `Shapers::crossings`).
    pub fn shapers_mut(&mut self) -> Option<&mut [Shapers; 2]> {
        self.shapers.as_deref_mut()
    }
}

/// Portamento's time constant at `panel`, s: (R30 + VR10 + J23's zero-bias channel and ohmic
/// terminals) C6, C6 as `cal`'s build has it.
pub fn portamento_tau(panel: &Panel, cal: &Calibration) -> Result<f64, String> {
    let parts = circuit::section_with(Section::Keyboard, panel, &cal.trims, cal.build)?;
    let find = |name: &str| {
        parts
            .iter()
            .find(|p| p.refdes == name)
            .ok_or_else(|| format!("missing {name}"))
    };
    let r30 = match find("R30")?.kind {
        Kind::R(v) => v,
        _ => return Err("R30".into()),
    };
    let vr10 = match find("VR10")?.kind {
        Kind::Rheostat { r, pos, .. } => (r * pos).max(ms20_circuit::part::POT_MIN),
        _ => return Err("VR10".into()),
    };
    let c6 = match find("C6")?.kind {
        Kind::C(v) | Kind::Ce(v) => v,
        _ => return Err("C6".into()),
    };
    let j23 = match find("J23")?.kind {
        Kind::J(model) => md::JFETS
            .iter()
            .copied()
            .find(|m| m.name == model)
            .ok_or("J23's card")?,
        _ => return Err("J23".into()),
    };
    let ohmic = j23.ohmic().map_or(0.0, |o| o.rd + o.rs);
    let r_on = 1.0 / (2.0 * j23.beta * (-j23.vto)) + ohmic;
    Ok((r30 + vr10 + r_on) * c6)
}
