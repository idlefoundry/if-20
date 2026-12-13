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
    part::{Kind, POT_MIN, Section},
};
use std::sync::Arc;

/// Below this change a sample (V at IC5's output or modulation inputs) the currents are kept.
const STILL: f64 = 1e-12;
const RANGES: [usize; 4] = [1, 2, 4, 8];

fn range_index(range: usize) -> Result<usize, String> {
    match range {
        1 => Ok(0),
        2 => Ok(1),
        4 => Ok(2),
        8 => Ok(3),
        _ => Err(format!("invalid VCO range {range}")),
    }
}

fn parallel(a: f64, b: f64) -> f64 {
    a * b / (a + b)
}

/// Fixed resistor constants for VCO 2's `pitch_control` divider (VR6, R56, R47, VR2.PITCH, R55),
/// allowing allocation-free `set_panel` updates of `panel.interval`.
#[derive(Debug, Clone, Copy)]
struct Vco2PitchDivider {
    vp: f64,
    vn: f64,
    v_trim: f64,
    r_trim: f64,
    vr2_r: f64,
    r55: f64,
    r47: f64,
}

impl Vco2PitchDivider {
    fn of(cal: &Calibration) -> Result<Self, String> {
        let parts = circuit::section_with(Section::Vco2, &Panel::default(), &cal.trims, cal.build)?;
        let find = |name: &str| {
            parts
                .iter()
                .find(|p| p.refdes == name)
                .ok_or_else(|| format!("VCO 2 missing {name}"))
        };
        let r = |name: &str| match find(name)?.kind {
            Kind::R(v) => Ok(v),
            _ => Err(format!("VCO 2 {name} is not a resistor")),
        };
        let vp = circuit::RAILS
            .iter()
            .find(|x| x.0 == "vp")
            .ok_or("missing vp")?
            .1;
        let vn = circuit::RAILS
            .iter()
            .find(|x| x.0 == "vn")
            .ok_or("missing vn")?
            .1;
        let (vr6_r, vr6_pos) = match find("VR6")?.kind {
            Kind::Trim { r, pos } => (r, pos),
            _ => return Err("VCO 2 VR6 is not a trim".into()),
        };
        let (up1, lo1) = crate::adapt::pot_halves(vr6_r, vr6_pos)?;
        let v_trim = (vp / up1 + vn / lo1) / (1.0 / up1 + 1.0 / lo1);
        let r_trim = parallel(up1, lo1) + r("R56")?;
        let vr2_r = match find("VR2.PITCH")?.kind {
            Kind::Pot { r, .. } => r,
            _ => return Err("VCO 2 VR2.PITCH is not a pot".into()),
        };
        Ok(Self {
            vp,
            vn,
            v_trim,
            r_trim,
            vr2_r,
            r55: r("R55")?,
            r47: r("R47")?,
        })
    }

    fn eval(&self, interval: f64) -> Result<f64, String> {
        let (up2, lo2) = crate::adapt::pot_halves(self.vr2_r, interval)?;
        let v2 = (self.vp / up2 + self.vn / lo2) / (1.0 / up2 + 1.0 / lo2);
        let r2 = parallel(up2, lo2) + self.r55;
        Ok((self.v_trim / self.r_trim + v2 / r2) / (1.0 / self.r_trim + 1.0 / r2 + 1.0 / self.r47))
    }
}

/// Fixed constants for `(R30 + VR10 + r_on) * C6` portamento tau updates without allocation.
#[derive(Debug, Clone, Copy)]
struct PortamentoConst {
    r_fixed: f64,
    vr10_r: f64,
    c6: f64,
}

impl PortamentoConst {
    fn of(cal: &Calibration) -> Result<Self, String> {
        let parts =
            circuit::section_with(Section::Keyboard, &Panel::default(), &cal.trims, cal.build)?;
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
        let vr10_r = match find("VR10")?.kind {
            Kind::Rheostat { r, .. } => r,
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
        Ok(Self {
            r_fixed: r30 + r_on,
            vr10_r,
            c6,
        })
    }

    fn tau(&self, portamento: f64) -> Result<f64, String> {
        if !portamento.is_finite() || !(0.0..=1.0).contains(&portamento) {
            return Err("invalid portamento".into());
        }
        Ok((self.r_fixed + (self.vr10_r * portamento).max(POT_MIN)) * self.c6)
    }
}

/// Both VCOs' pitch path at one panel (or live-updatable via [`PitchPath::for_voice`] + [`PitchPath::set_panel`]).
#[derive(Debug, Clone)]
pub struct PitchPath {
    keys: Keys,
    bus: Bus,
    /// Active range table for VCO 1 and VCO 2.
    tables: [Arc<Table>; 2],
    /// Optional full 4-range cache `[1, 2, 4, 8]` per VCO (populated by [`PitchPath::for_voice`]).
    all_tables: Option<[[Arc<Table>; 4]; 2]>,
    vco2_pitch: Vco2PitchDivider,
    porta: PortamentoConst,
    rate: f64,
    shifts: [f64; 2],
    cores: [Core; 2],
    /// Portamento's step factor a sample, and IC5's output now and its target.
    glide: f64,
    v: f64,
    target: f64,
    /// The currents and `@to_vcf` of the last CV / modulation evaluation.
    currents: [f64; 2],
    ln_currents: [f64; 2],
    current_cache: [super::vco_expo::CurrentCache; 2],
    last_mg: f64,
    last_eg1: f64,
    last_to_vcf: f64,
    stale: bool,
    /// Optional external Hz/V CV override (patchbay `hzv_in` / `voct_in`).
    cv_override: Option<f64>,
    /// MIDI pitch bend multiplier in Hz/V (`1.0` = no bend).
    pitch_bend_ratio: f64,
    /// K-2 MK II front-panel `SYNC` (`VCO 1 -> 2` hard sync) and `FM` (`VCO 1 -> 2` FM).
    sync: bool,
    fm: bool,
    last_vco1_fm: f64,
    /// Both VCOs' waveshapers, when prepared ([`PitchPath::with_shapers`]).
    shapers: Option<Box<[Shapers; 2]>>,
}

impl PitchPath {
    /// Prepares the path at `panel` (tables and maps: a few seconds the first time in a process,
    /// off the audio thread).
    pub fn new(panel: &Panel, cal: &Calibration, rate: f64) -> Result<Self, String> {
        let t1 = Arc::new(Table::new(Section::Vco1, panel, cal)?);
        let t2 = Arc::new(Table::new(Section::Vco2, panel, cal)?);
        let keys = Keys::new(panel, cal, [&t1, &t2])?;
        let vco2_pitch = Vco2PitchDivider::of(cal)?;
        let porta = PortamentoConst::of(cal)?;
        let shifts = [
            t1.shift(Section::Vco1, panel, cal)?,
            t2.shift(Section::Vco2, panel, cal)?,
        ];
        let m1 = CoreMap::shared_at(Section::Vco1, cal, Boundary::Core)?;
        let m2 = CoreMap::shared_at(Section::Vco2, cal, Boundary::Loaded)?;
        let cores = [Core::new(m1, rate)?, Core::new(m2, rate)?];
        let glide = libm::exp(-1.0 / (rate * porta.tau(panel.portamento)?));
        let v = keys.buffered[24];
        let bus = Bus::new(panel, cal)?;
        Ok(Self {
            last_to_vcf: bus.to_vcf_0,
            bus,
            keys,
            tables: [t1, t2],
            all_tables: None,
            vco2_pitch,
            porta,
            rate,
            shifts,
            cores,
            glide,
            v,
            target: v,
            currents: [0.0; 2],
            ln_currents: [0.0; 2],
            current_cache: [super::vco_expo::CurrentCache::default(); 2],
            last_mg: 0.0,
            last_eg1: 0.0,
            stale: true,
            cv_override: None,
            pitch_bend_ratio: 1.0,
            sync: false,
            fm: false,
            last_vco1_fm: 0.0,
            shapers: None,
        })
    }

    /// Prepares the path for a full voice: pre-caches all 4 range tables per VCO so `set_panel`
    /// switches SCALE without allocating, and wires `mg_source_r` and `eg1_source_r` into `Bus`.
    pub fn for_voice(
        panel: &Panel,
        cal: &Calibration,
        rate: f64,
        mg_source_r: f64,
        eg1_source_r: f64,
    ) -> Result<Self, String> {
        let mut t1_all = Vec::with_capacity(4);
        let mut t2_all = Vec::with_capacity(4);
        for range in RANGES {
            t1_all.push(Table::shared(Section::Vco1, range, cal)?);
            t2_all.push(Table::shared(Section::Vco2, range, cal)?);
        }
        let all_tables: [[Arc<Table>; 4]; 2] = [
            t1_all.try_into().map_err(|_| "4 VCO 1 tables")?,
            t2_all.try_into().map_err(|_| "4 VCO 2 tables")?,
        ];
        let i1 = range_index(panel.range_one)?;
        let i2 = range_index(panel.range_two)?;
        let t1 = all_tables[0][i1].clone();
        let t2 = all_tables[1][i2].clone();
        let keys = Keys::new(panel, cal, [&t1, &t2])?;
        let vco2_pitch = Vco2PitchDivider::of(cal)?;
        let porta = PortamentoConst::of(cal)?;
        let shifts = [
            t1.shift(Section::Vco1, panel, cal)?,
            t2.pitch0() - vco2_pitch.eval(panel.interval)?,
        ];
        let m1 = CoreMap::shared_at(Section::Vco1, cal, Boundary::Core)?;
        let m2 = CoreMap::shared_at(Section::Vco2, cal, Boundary::Loaded)?;
        let cores = [Core::new(m1, rate)?, Core::new(m2, rate)?];
        let glide = libm::exp(-1.0 / (rate * porta.tau(panel.portamento)?));
        let v = keys.buffered[24];
        let bus = Bus::with_sources(panel, cal, mg_source_r, eg1_source_r)?;
        Ok(Self {
            last_to_vcf: bus.to_vcf_0,
            bus,
            keys,
            tables: [t1, t2],
            all_tables: Some(all_tables),
            vco2_pitch,
            porta,
            rate,
            shifts,
            cores,
            glide,
            v,
            target: v,
            currents: [0.0; 2],
            ln_currents: [0.0; 2],
            current_cache: [super::vco_expo::CurrentCache::default(); 2],
            last_mg: 0.0,
            last_eg1: 0.0,
            stale: true,
            cv_override: None,
            pitch_bend_ratio: 1.0,
            sync: false,
            fm: false,
            last_vco1_fm: 0.0,
            shapers: None,
        })
    }

    /// Applies MASTER TUNE, VCO 2 PITCH (`interval`), FM depths, PORTAMENTO, VCO 1/2 SCALE
    /// (`range_one`/`range_two`, when constructed with [`PitchPath::for_voice`]), and VCO 1 PW
    /// without allocation.
    pub fn set_panel(&mut self, panel: &Panel) -> Result<(), String> {
        self.bus.set_panel(panel)?;
        if let Some(all) = &self.all_tables {
            let i1 = range_index(panel.range_one)?;
            let i2 = range_index(panel.range_two)?;
            self.tables[0] = Arc::clone(&all[0][i1]);
            self.tables[1] = Arc::clone(&all[1][i2]);
            self.keys
                .set_ladders([self.tables[0].ladder(), self.tables[1].ladder()]);
        }
        self.shifts[1] = self.tables[1].pitch0() - self.vco2_pitch.eval(panel.interval)?;
        self.glide = libm::exp(-1.0 / (self.rate * self.porta.tau(panel.portamento)?));
        if let Some(sh) = self.shapers.as_mut() {
            sh[0].set_pw(panel.pulse_width)?;
            sh[1].set_vco2_square(matches!(
                panel.waveform_two,
                ms20_circuit::panel::WaveformTwo::Square | ms20_circuit::panel::WaveformTwo::Ring
            ));
        }
        self.stale = true;
        Ok(())
    }

    /// Marks the modulation/CV current cache stale without recomputing unchanged panel constants.
    #[inline]
    pub(crate) fn mark_stale(&mut self) {
        self.stale = true;
    }

    /// Holds `key` (0 to 36): IC5's output glides to its steady value.
    pub fn key(&mut self, key: usize) {
        self.target = self.keys.buffered[key.min(36)];
    }

    /// Holds a MIDI note (exact on C2..C5 = 36..=72, extrapolated in Hz/V outside).
    pub fn midi_note(&mut self, note: u8) {
        self.target = self.keys.midi_voltage(note);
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

    /// The keyboard table, for inspecting key/MIDI voltages.
    pub fn keys(&self) -> &Keys {
        &self.keys
    }

    /// Prepares both VCOs' waveshapers (`hi::shapers`, VCO 1's triangle glitch included; off the
    /// audio thread), their coupling capacitors started at the path's present currents.
    pub fn with_shapers(
        mut self,
        panel: &Panel,
        cal: &Calibration,
        rate: f64,
    ) -> Result<Self, String> {
        self.advance_mod(0.0, 0.0);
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
        let mut shapers: [Shapers; 2] = out.try_into().map_err(|_| "two shapers")?;
        shapers[1].set_vco2_square(matches!(
            panel.waveform_two,
            ms20_circuit::panel::WaveformTwo::Square | ms20_circuit::panel::WaveformTwo::Ring
        ));
        self.shapers = Some(Box::new(shapers));
        Ok(self)
    }

    /// Current post-portamento Hz/V keyboard CV (`IC5` output, V).
    #[inline]
    pub fn cv_now(&self) -> f64 {
        self.v
    }

    /// Sets MIDI pitch bend in semitones (applied as exact Hz/V ratio `2^(st/12)`; up to ±96, an
    /// MPE member's widest range, the CV still held to its 0.25 to 10.5 V span).
    #[inline]
    pub fn set_pitch_bend(&mut self, semitones: f64) {
        let ratio = if semitones.is_finite() {
            libm::exp2(semitones.clamp(-96.0, 96.0) / 12.0)
        } else {
            1.0
        };
        if (ratio - self.pitch_bend_ratio).abs() > 1e-12 {
            self.pitch_bend_ratio = ratio;
            self.stale = true;
        }
    }

    /// Overrides the keyboard Hz/V CV from a patchbay cable (`hzv_in` or converted `voct_in`).
    #[inline]
    pub fn set_cv_override(&mut self, cv_hz_v: Option<f64>) {
        let clamped = cv_hz_v.map(|v| v.clamp(0.25, 10.5));
        let changed = match (self.cv_override, clamped) {
            (None, None) => false,
            (Some(a), Some(b)) => (a - b).abs() > 1e-12,
            _ => true,
        };
        if changed {
            self.cv_override = clamped;
            self.stale = true;
        }
    }

    /// Enables/disables K-2 MK II `SYNC` (`VCO 1 -> 2` hard sync) and `FM` (`VCO 1 -> 2`).
    #[inline]
    pub fn set_sync_fm(&mut self, sync: bool, fm: bool) {
        self.sync = sync;
        self.fm = fm;
    }

    /// Sets VCO 1 effective pulse width (`0.0..=1.0`, zero allocs, for `PWM IN` patchbay).
    #[inline]
    pub fn set_pw_effective(&mut self, pw: f64) -> Result<(), String> {
        if let Some(sh) = self.shapers.as_mut() {
            sh[0].set_pw(pw.clamp(0.0, 1.0))?;
        }
        Ok(())
    }

    /// Moves IC5's output a sample and, if it or modulation moved, updates the currents and `@to_vcf`.
    #[inline]
    fn advance_mod(&mut self, mg_triangle: f64, eg1_vco: f64) {
        let next = self.target + (self.v - self.target) * self.glide;
        let moved_v = (next - self.v).abs() > STILL;
        let moved_mod =
            (mg_triangle - self.last_mg).abs() > STILL || (eg1_vco - self.last_eg1).abs() > STILL;
        if moved_v || moved_mod || self.stale {
            self.v = next;
            self.last_mg = mg_triangle;
            self.last_eg1 = eg1_vco;
            let eff_v = match self.cv_override {
                Some(ov) => (ov * self.pitch_bend_ratio).clamp(0.25, 10.5),
                None if (self.pitch_bend_ratio - 1.0).abs() > 1e-12 => {
                    (self.v * self.pitch_bend_ratio).clamp(0.25, 10.5)
                }
                None => self.v,
            };
            let (c1, c2) = self.keys.cvs(eff_v);
            let [t1, t2] = &self.tables;
            let (base, to_vcf) = if mg_triangle == 0.0 && eg1_vco == 0.0 {
                (
                    self.bus.bases(t1.input(c1), t2.input(c2)),
                    self.bus.to_vcf_0,
                )
            } else {
                self.bus
                    .bases_mod(t1.input(c1), t2.input(c2), mg_triangle, eg1_vco)
            };
            let (i0, ln0) =
                t1.current_cached(c1, base + self.shifts[0], &mut self.current_cache[0]);
            let (i1, ln1) =
                t2.current_cached(c2, base + self.shifts[1], &mut self.current_cache[1]);
            self.currents = [i0, i1];
            self.ln_currents = [ln0, ln1];
            self.last_to_vcf = to_vcf;
            self.stale = false;
        }
    }

    /// One output sample: both VCOs' band-limited ramps.
    #[inline]
    pub fn tick(&mut self) -> [f64; 2] {
        self.advance_mod(0.0, 0.0);
        [
            self.cores[0].tick_with_ln(self.currents[0], self.ln_currents[0]),
            self.cores[1].tick_with_ln(self.currents[1], self.ln_currents[1]),
        ]
    }

    /// One output sample with both VCOs' waveshapers (prepared by [`PitchPath::with_shapers`];
    /// without them, the default outputs).
    #[inline]
    pub fn tick_outputs(&mut self) -> [Outputs; 2] {
        self.tick_outputs_mod(0.0, 0.0).0
    }

    /// One output sample with live MG triangle and EG1 VCO modulation inputs; returns
    /// `(vco_outputs, to_vcf)`.
    #[inline]
    pub fn tick_outputs_mod(&mut self, mg_triangle: f64, eg1_vco: f64) -> ([Outputs; 2], f64) {
        self.advance_mod(mg_triangle, eg1_vco);
        self.tick_outputs_now()
    }

    /// The cores and waveshapers a sample at the currents the last modulation step left
    /// ([`PitchPath::tick_currents_mod`]); with it, the same as [`PitchPath::tick_outputs_mod`].
    #[inline]
    pub fn tick_outputs_now(&mut self) -> ([Outputs; 2], f64) {
        let mut out = [Outputs::default(); 2];

        // VCO 1 always runs freely.
        self.cores[0].tick_with_ln(self.currents[0], self.ln_currents[0]);
        if let Some(sh) = self.shapers.as_mut() {
            out[0] = sh[0].tick(&self.cores[0]);
        }

        // VCO 2: optional K-2 MK II VCO 1 -> 2 FM and/or band-limited hard sync.
        let (i2, ln_i2) = if self.fm {
            // Exponential FM from VCO 1 saw/triangle (~±1.5 octaves at full VCO 1 swing).
            let mod_oct = (self.last_vco1_fm * 0.35).clamp(-3.0, 3.0);
            let i = (self.currents[1] * mod_oct.exp2())
                .clamp(super::vco_core::I_MIN, super::vco_core::I_MAX);
            (i, self.ln_currents[1] + mod_oct * std::f64::consts::LN_2)
        } else {
            (self.currents[1], self.ln_currents[1])
        };
        if self.sync {
            let seg0 = *self.cores[0].segment();
            let fracs = &seg0.resets[..seg0.count];
            self.cores[1].tick_synced(i2, fracs);
        } else {
            self.cores[1].tick_with_ln(i2, ln_i2);
        }
        if let Some(sh) = self.shapers.as_mut() {
            out[1] = sh[1].tick(&self.cores[1]);
        }
        self.last_vco1_fm = out[0].saw;
        (out, self.last_to_vcf)
    }

    /// LO's pitch step: IC5's portamento, the modulation bus and both converters' currents
    /// (as [`PitchPath::tick_outputs_mod`] moves them), without stepping the cores or the
    /// waveshapers; returns `@to_vcf`. Allocates nothing.
    #[inline]
    pub fn tick_currents_mod(&mut self, mg_triangle: f64, eg1_vco: f64) -> f64 {
        self.advance_mod(mg_triangle, eg1_vco);
        self.last_to_vcf
    }

    /// `@to_vcf` of the last modulation evaluation, V.
    #[inline]
    pub fn to_vcf_now(&self) -> f64 {
        self.last_to_vcf
    }

    /// Whether K-2 MK II `SYNC` and `FM` are on.
    #[inline]
    pub fn sync_fm(&self) -> (bool, bool) {
        (self.sync, self.fm)
    }

    pub fn core(&self, k: usize) -> &Core {
        &self.cores[k]
    }

    /// The modulation bus (`exp_control` and `@to_vcf`).
    pub fn bus(&self) -> &Bus {
        &self.bus
    }

    /// Both VCOs' waveshapers, when prepared.
    pub fn shapers(&self) -> Option<&[Shapers; 2]> {
        self.shapers.as_deref()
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
    PortamentoConst::of(cal)?.tau(panel.portamento)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hi::{mg, vco_expo};

    #[test]
    fn vco2_pitch_divider_matches_pitch_control_across_builds() {
        for cal in [
            crate::calibration::DEFAULT,
            Calibration::REFERENCE_2026_11_23,
        ] {
            let div = Vco2PitchDivider::of(&cal).unwrap();
            let mut panel = Panel::default();
            for interval in [0.0, 0.25, 0.5, 0.75, 1.0] {
                panel.interval = interval;
                let got = div.eval(interval).unwrap();
                let expected = vco_expo::pitch_control(Section::Vco2, &panel, &cal).unwrap();
                assert!(
                    (got - expected).abs() < 1e-12,
                    "interval={interval}: got {got} vs {expected}"
                );
            }
        }
    }

    #[test]
    fn pitch_path_for_voice_live_updates_and_midi_range() {
        let cal = Calibration::REFERENCE_2026_11_23;
        let mut panel = Panel {
            pitch_mg_depth: 0.5,
            pitch_eg_depth: 0.5,
            ..Panel::default()
        };
        let mut path = PitchPath::for_voice(&panel, &cal, 48_000.0, mg::TRIANGLE_SOURCE, 667.0)
            .unwrap()
            .with_shapers(&panel, &cal, 48_000.0)
            .unwrap();
        // Check MIDI notes 21..=91 produce valid finite currents and outputs.
        for note in [21u8, 36, 48, 60, 69, 72, 84, 91] {
            path.midi_note(note);
            path.hold_at(path.keys().midi_voltage(note));
            let (outs, to_vcf) = path.tick_outputs_mod(2.0, 3.0);
            assert!(to_vcf.is_finite());
            for (k, o) in outs.iter().enumerate() {
                assert!(path.currents()[k].is_finite() && path.currents()[k] > 0.0);
                assert!(o.saw.is_finite() && o.pulse.is_finite());
            }
        }
        // Check modulation changes currents and to_vcf.
        path.hold_at(path.keys().buffered[24]);
        let (_, v_lo) = path.tick_outputs_mod(-2.0, 0.0);
        let i_lo = path.currents()[0];
        let (_, v_hi) = path.tick_outputs_mod(2.0, 5.0);
        let i_hi = path.currents()[0];
        assert!((v_hi - v_lo).abs() > 3.0, "to_vcf span {}", v_hi - v_lo);
        assert!(
            (i_hi - i_lo).abs() > 1e-7,
            "FM current delta {}",
            i_hi - i_lo
        );
        // Check live set_panel across scales, interval, tune, portamento, PW.
        panel.range_one = 1;
        panel.range_two = 8;
        panel.interval = 0.75;
        panel.master_tune = 0.25;
        panel.portamento = 0.4;
        panel.pulse_width = 0.6;
        path.set_panel(&panel).unwrap();
        let (outs, _) = path.tick_outputs_mod(0.0, 5.0);
        assert!(outs[0].saw.is_finite() && outs[1].saw.is_finite());
    }
}
