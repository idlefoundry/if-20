//! The ring modulator at HI (KLM-127: D1 and D8 into R3 and R68, the four NAND gates of IC1 as an
//! exclusive OR, and R65 into R66 and R67 centring its output), from the transcription's parts.
//!
//! Its inputs are the two pulse comparators' outputs, VCO 1's IC2.a (`@pulse_drive`) and VCO 2's
//! IC6.a (`@vco2_comparator`), each slewing between its clamps at about a volt a microsecond. Its
//! output switches when one of them crosses its threshold, a few tens of nanoseconds later, in a
//! few nanoseconds, between two levels the gates' output transistors and R65 to R67 set. So the
//! model is events, as the VCOs' resets are:
//!
//! - each input's threshold on its comparator's output, with the other input low and with it
//!   high (they differ by about half a volt: the gates' switching points move with the other
//!   input), from the device-level DC solve of the whole drawn network (the diodes, the
//!   protection networks and every MOS transistor, plugin-kit's engine on the transcription's
//!   cards), by bisection;
//! - each input's delay from crossing its threshold to the output's crossing mid-rail, rising and
//!   falling, from the engine's device-level transient of the same network driven by a ramp at
//!   the comparator's own slew;
//! - the output's two levels at `@ring_wave` with the load on it (`set_load`: the mixer's VCO 2
//!   LEVEL pot when RING is selected), from the output inverter's MOS equations and R65 to R67,
//!   by bisection (monotone, no allocation).
//!
//! In real time each comparator reports its crossings of its two thresholds within the sample
//! (`Shapers::watch`, the comparator's own closed form); the gates' logic follows (an input is
//! high while it is above its threshold for the other's present state), and each change of the
//! output is a band-limited step (`vco_core::Blep`) at its instant plus its delay, aligned with
//! the VCOs' outputs (their band-limiting latency). Building is not for the audio thread (the
//! characterisation takes a fraction of a second and is shared by every ring of a process);
//! stepping allocates nothing.

// The characterisation's loops index thresholds, delays and inputs by input and state at once,
// as their equations read.
#![allow(clippy::needless_range_loop)]

use super::vco_core::Blep;
use crate::adapt;
use crate::calibration::Calibration;
use ms20_circuit::Panel;
use ms20_circuit::devices as md;
use ms20_circuit::part::{Kind, Part, Section};
use plugin_kit_circuit::{dc, net::Net, run::Stepper, ss};
use std::sync::{Mutex, OnceLock};

/// The comparators' driven nodes, VCO 1's and VCO 2's (input 0 and 1).
pub const INPUTS: [&str; 2] = ["pulse_drive", "vco2_comparator"];
/// The gates' output node and the ring's output node in the engine's names.
const LOGIC: &str = "ring_ring_logic";

/// The ring's device-level characterisation: thresholds and delays.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Character {
    /// Input `i`'s threshold on its comparator's output, V, with the other input low (`[i][0]`)
    /// and high (`[i][1]`).
    pub thresholds: [[f64; 2]; 2],
    /// Input `i`'s delay, s, with the other input low or high, falling (`[i][o][0]`) and rising.
    pub delays: [[[f64; 2]; 2]; 2],
    /// The comparators' clamped outputs the characterisation used (low, high), V, and each
    /// comparator's slew, V/s.
    pub rails: [[f64; 2]; 2],
    pub slew: [f64; 2],
}

fn find<'a>(parts: &'a [Part], name: &str) -> Result<&'a Part, String> {
    parts
        .iter()
        .find(|p| p.refdes == name)
        .ok_or_else(|| format!("missing {name}"))
}

fn ohms(parts: &[Part], name: &str) -> Result<f64, String> {
    match find(parts, name)?.kind {
        Kind::R(v) => Ok(v),
        _ => Err(format!("{name} is not a resistor")),
    }
}

fn opamp(parts: &[Part], name: &str) -> Result<&'static md::OpAmp, String> {
    match find(parts, name)?.kind {
        Kind::OpAmp(model) => md::OPAMPS
            .iter()
            .copied()
            .find(|m| m.name == model)
            .ok_or_else(|| format!("no op-amp card {model}")),
        _ => Err(format!("{name} is not an op-amp")),
    }
}

/// The ring's network in the engine, with both comparators' outputs as its inputs.
fn network(parts: &[Part]) -> Result<Net, String> {
    let kparts = adapt::parts(parts)?;
    let net = Net::build(&kparts, &adapt::opts(&INPUTS), &adapt::circuit());
    if net.node(LOGIC).is_none() || INPUTS.iter().any(|n| net.input(n).is_none()) {
        return Err("the ring's nodes changed".into());
    }
    Ok(net)
}

static CHARACTERS: OnceLock<Mutex<Vec<(Calibration, Character)>>> = OnceLock::new();

impl Character {
    /// Installs a precomputed characterisation into the process-wide cache for `cal`.
    pub(super) fn install(cal: &Calibration, c: Character) -> Result<(), String> {
        let cache = CHARACTERS.get_or_init(|| Mutex::new(Vec::new()));
        let mut cache = cache.lock().map_err(|_| "ring cache poisoned")?;
        if let Some(entry) = cache.iter_mut().find(|(k, _)| k == cal) {
            entry.1 = c;
        } else {
            cache.push((*cal, c));
        }
        Ok(())
    }

    /// The characterisation of the ring of `cal`, driven by its VCOs' comparators (cached per `cal`).
    pub fn of(cal: &Calibration) -> Result<Character, String> {
        let cache = CHARACTERS.get_or_init(|| Mutex::new(Vec::new()));
        {
            let guard = cache.lock().map_err(|_| "ring cache poisoned")?;
            if let Some((_, c)) = guard.iter().find(|(k, _)| k == cal) {
                return Ok(*c);
            }
        }
        let c = Self::compute(cal)?;
        let mut guard = cache.lock().map_err(|_| "ring cache poisoned")?;
        if let Some((_, existing)) = guard.iter().find(|(k, _)| k == cal) {
            return Ok(*existing);
        }
        guard.push((*cal, c));
        Ok(c)
    }

    fn compute(cal: &Calibration) -> Result<Character, String> {
        let base = Panel::default();
        let ring = cal.parts(&[Section::Ring], &base)?;
        // Each comparator's clamped levels and slew at its pin, through `rout` into its divider
        // (the macromodel's internal node slews at `sr (1 + rout / sr_load)`).
        let mut rails = [[0.0; 2]; 2];
        let mut slew = [0.0; 2];
        for (k, (section, amp, divider)) in [
            (Section::Vco1, "IC2.a", ["R2", "R1"]),
            (Section::Vco2, "IC6.a", ["R63", "R64"]),
        ]
        .into_iter()
        .enumerate()
        {
            let parts = cal.parts(&[section], &base)?;
            let a = opamp(&parts, amp)?;
            let load = ohms(&parts, divider[0])? + ohms(&parts, divider[1])?;
            let k_out = load / (load + a.rout);
            let (vp, vn) = (15.0, -15.0);
            rails[k] = [(vn + a.vsat_neg) * k_out, (vp - a.vsat_pos) * k_out];
            slew[k] = a.sr * (1.0 + a.rout / a.sr_load) * k_out;
        }
        let key = (ring.clone(), rails, slew);
        static CACHE: OnceLock<Mutex<Vec<(KeyOf, Character)>>> = OnceLock::new();
        let cache = CACHE.get_or_init(|| Mutex::new(Vec::new()));
        if let Some((_, c)) = cache
            .lock()
            .map_err(|_| "ring cache poisoned")?
            .iter()
            .find(|(k, _)| *k == key)
        {
            return Ok(*c);
        }
        let c = Character::solve(&ring, rails, slew)?;
        cache
            .lock()
            .map_err(|_| "ring cache poisoned")?
            .push((key, c));
        Ok(c)
    }

    fn solve(ring: &[Part], rails: [[f64; 2]; 2], slew: [f64; 2]) -> Result<Character, String> {
        let net = network(ring)?;
        let logic = net.node(LOGIC).ok_or("logic node")?;
        let iu = [
            net.input(INPUTS[0]).ok_or("input")?,
            net.input(INPUTS[1]).ok_or("input")?,
        ];
        let mid = 7.5;
        let at = |v: [f64; 2]| -> Result<f64, String> {
            let mut u = vec![0.0; net.inputs.len()];
            u[0] = 1.0;
            u[iu[0]] = v[0];
            u[iu[1]] = v[1];
            Ok(dc::operating_point(&net, &u)?.x[logic])
        };
        let mut thresholds = [[0.0; 2]; 2];
        for i in 0..2 {
            for other in 0..2 {
                let o = 1 - i;
                let mut v = [0.0; 2];
                v[o] = rails[o][other];
                // Bisection between the input's clamps on the gates' output crossing mid-rail.
                let (mut lo, mut hi) = (rails[i][0], rails[i][1]);
                v[i] = lo;
                let s_lo = at(v)? > mid;
                v[i] = hi;
                if (at(v)? > mid) == s_lo {
                    return Err(format!("ring input {i} never switches the gates"));
                }
                for _ in 0..60 {
                    let m = 0.5 * (lo + hi);
                    v[i] = m;
                    if (at(v)? > mid) == s_lo {
                        lo = m;
                    } else {
                        hi = m;
                    }
                    if hi - lo < 1e-7 {
                        break;
                    }
                }
                thresholds[i][other] = 0.5 * (lo + hi);
            }
        }
        // The delays: the network at rest with input i a volt and a half from its threshold,
        // then a ramp through it at the comparator's slew (its RC and gate transients settle
        // within a fraction of a microsecond), on a 2 ns step, the output's mid-rail crossing
        // interpolated; rising and falling apart.
        let mut delays = [[[0.0; 2]; 2]; 2];
        let h = 2e-9;
        let window = 1.5;
        for i in 0..2 {
            for other in 0..2 {
                let o = 1 - i;
                let th = thresholds[i][other];
                for dir in 0..2 {
                    let sign = if dir == 1 { 1.0 } else { -1.0 };
                    let mut u = vec![0.0; net.inputs.len()];
                    u[0] = 1.0;
                    u[iu[o]] = rails[o][other];
                    u[iu[i]] = th - sign * window;
                    let op = dc::operating_point(&net, &u)?;
                    let sys = ss::System::new(&net, &op, &u, &[LOGIC]);
                    let modal = ss::Modal::new(&sys);
                    let mut st = Stepper::new(&sys, modal, h);
                    let t_cross = window / slew[i];
                    let steps = (2.0 * t_cross / h).ceil() as usize;
                    let mut prev = (0.0, st.y[sys.nv]);
                    let mut found = f64::NAN;
                    for k in 1..=steps {
                        let t = k as f64 * h;
                        u[iu[i]] = th - sign * window + sign * slew[i] * t;
                        st.step(&u);
                        let y = st.y[sys.nv];
                        if !y.is_finite() {
                            return Err("ring transient diverged".into());
                        }
                        if found.is_nan() && (prev.1 - mid) * (y - mid) < 0.0 {
                            let tc = prev.0 + (mid - prev.1) / (y - prev.1) * (t - prev.0);
                            found = tc - t_cross;
                        }
                        prev = (t, y);
                    }
                    if !found.is_finite() || found.abs() > 1e-6 {
                        return Err(format!("ring delay not found: input {i}, other {other}"));
                    }
                    delays[i][other][dir] = found;
                }
            }
        }
        Ok(Character {
            thresholds,
            delays,
            rails,
            slew,
        })
    }
}

type KeyOf = (Vec<Part>, [[f64; 2]; 2], [f64; 2]);

/// The output inverter's transistors and the centring network.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Output {
    vto: f64,
    kp: f64,
    lambda: f64,
    vdd: f64,
    vss: f64,
    r65: f64,
    r66: f64,
    r67: f64,
    vn: f64,
}

impl Output {
    /// A level-1 MOS channel's current, drain to source, at gate `vg`, drain `vd` and source
    /// `vs` (an N-channel's; a P-channel's with its voltages mirrored), either way through it.
    fn ids(&self, vg: f64, vd: f64, vs: f64) -> f64 {
        let one = |vgs: f64, vds: f64| -> f64 {
            let vov = vgs - self.vto;
            if vov <= 0.0 {
                return 0.0;
            }
            let m = 1.0 + self.lambda * vds;
            if vds < vov {
                self.kp * (vov * vds - 0.5 * vds * vds) * m
            } else {
                0.5 * self.kp * vov * vov * m
            }
        };
        if vd >= vs {
            one(vg - vs, vd - vs)
        } else {
            -one(vg - vd, vs - vd)
        }
    }

    /// `@ring_wave` with the gates' output high or low, and `g` S more to ground on it.
    fn level(&self, high: bool, g: f64) -> f64 {
        // ring_wave = (logic / R65 + vn / R66) / (1/R65 + 1/R66 + 1/R67 + g): the channel's
        // current into R65 is (logic - wave) / R65 = (logic - k1 logic - k0) / R65.
        let d = 1.0 / self.r65 + 1.0 / self.r66 + 1.0 / self.r67 + g;
        let (k1, k0) = (1.0 / (self.r65 * d), self.vn / (self.r66 * d));
        let load = |v: f64| (v - k1 * v - k0) / self.r65;
        // The current into the gates' output from its conducting transistor (either way through
        // its channel: low, R65 pulls the output below ground and the N-channel sources it),
        // less the load's: it falls as the output rises, so one root, by bisection.
        let (vdd, vss) = (self.vdd, self.vss);
        let f = |v: f64| -> f64 {
            let into = if high {
                // The P-channel from VDD, gate at VSS: mirrored, an N-channel's current.
                self.ids(vdd - vss, vdd - v, 0.0)
            } else {
                -self.ids(vdd - vss, v - vss, 0.0)
            };
            into - load(v)
        };
        let (mut lo, mut hi) = (vss - (vdd - vss), vdd + (vdd - vss));
        for _ in 0..100 {
            let m = 0.5 * (lo + hi);
            if f(m) > 0.0 {
                lo = m;
            } else {
                hi = m;
            }
        }
        let v = 0.5 * (lo + hi);
        k1 * v + k0
    }
}

/// The ring modulator at HI.
#[derive(Debug, Clone)]
pub struct Ring {
    pub character: Character,
    output: Output,
    h: f64,
    /// `@ring_wave`'s two levels at the present load (gates' output low, high).
    pub levels: [f64; 2],
    /// Last applied load conductance (S) so repeated unchanged `set_load` calls skip bisection.
    last_load: f64,
    /// Each input above each of its thresholds; each input's logic; the gates' output.
    above: [[bool; 2]; 2],
    logic: [bool; 2],
    out: bool,
    /// Edges due after this sample: (when, in samples from this sample's start; height).
    pending: [(f64, f64); 8],
    pending_count: usize,
    blep: Blep,
    delay: [f64; Blep::LATENCY + 1],
    at: usize,
    /// Edges beyond the pending list's capacity (none expected; counted).
    pub dropped: u64,
}

impl Ring {
    /// The ring of `cal` at `rate`, with no load on its output, at rest with both inputs low.
    pub fn new(cal: &Calibration, rate: f64) -> Result<Ring, String> {
        if !rate.is_finite() || rate <= 0.0 {
            return Err("invalid rate".into());
        }
        let character = Character::of(cal)?;
        let ring = cal.parts(&[Section::Ring], &Panel::default())?;
        let card = match find(&ring, "IC1.d")?.kind {
            Kind::Subcircuit { model, .. } => md::CMOS
                .iter()
                .copied()
                .find(|m| m.name == model)
                .ok_or("CMOS card")?,
            _ => return Err("IC1.d is not a CMOS gate".into()),
        };
        let rail = |n: &str| {
            ms20_circuit::circuit::RAILS
                .iter()
                .find(|r| r.0 == n)
                .map(|r| r.1)
                .ok_or("rail")
        };
        let output = Output {
            vto: card.vto,
            kp: card.kp,
            lambda: card.lambda,
            vdd: rail("vp")?,
            vss: 0.0,
            r65: ohms(&ring, "R65")?,
            r66: ohms(&ring, "R66")?,
            r67: ohms(&ring, "R67")?,
            vn: rail("vn")?,
        };
        let mut r = Ring {
            character,
            output,
            h: 1.0 / rate,
            levels: [output.level(false, 0.0), output.level(true, 0.0)],
            last_load: 0.0,
            above: [[false; 2]; 2],
            logic: [false; 2],
            out: false,
            pending: [(0.0, 0.0); 8],
            pending_count: 0,
            blep: Blep::new(),
            delay: [0.0; Blep::LATENCY + 1],
            at: 0,
            dropped: 0,
        };
        let c = r.character.rails;
        r.start(c[0][0], c[1][0]);
        Ok(r)
    }

    /// Each comparator's two thresholds (other input low, high), for `Shapers::watch`.
    pub fn thresholds(&self, input: usize) -> [f64; 2] {
        self.character.thresholds[input]
    }

    /// The load on `@ring_wave`, a conductance to ground, S (the mixer's `source_loads()[1]`
    /// while RING is selected). Applied at once, as a step of the present level; allocates
    /// nothing.
    pub fn set_load(&mut self, siemens: f64) {
        if !siemens.is_finite() || siemens < 0.0 || siemens == self.last_load {
            return;
        }
        self.last_load = siemens;
        let old = self.levels[usize::from(self.out)];
        self.levels = [
            self.output.level(false, siemens),
            self.output.level(true, siemens),
        ];
        let new = self.levels[usize::from(self.out)];
        if new != old {
            for v in self.delay.iter_mut() {
                *v += new - old;
            }
        }
    }

    /// The logic consistent with the inputs' positions, keeping `self.logic` where it is.
    fn resolve(&self, prefer: usize) -> [bool; 2] {
        let ok = |l: [bool; 2]| {
            l[0] == self.above[0][usize::from(l[1])] && l[1] == self.above[1][usize::from(l[0])]
        };
        if ok(self.logic) {
            return self.logic;
        }
        // The crossing input first, then the other, then both.
        let mut a = self.logic;
        a[prefer] = !a[prefer];
        if ok(a) {
            return a;
        }
        let mut b = self.logic;
        b[1 - prefer] = !b[1 - prefer];
        if ok(b) {
            return b;
        }
        let c = [!self.logic[0], !self.logic[1]];
        if ok(c) {
            return c;
        }
        // No consistent state (both inputs between their thresholds): the crossing input
        // follows its threshold for the other's present state.
        let mut d = self.logic;
        d[prefer] = self.above[prefer][usize::from(self.logic[1 - prefer])];
        d
    }

    /// Restarts with the comparators' outputs at `one` and `two` volts.
    pub fn start(&mut self, one: f64, two: f64) {
        let v = [one, two];
        for i in 0..2 {
            for o in 0..2 {
                self.above[i][o] = v[i] > self.character.thresholds[i][o];
            }
        }
        self.logic = [false; 2];
        self.logic = self.resolve(0);
        self.out = self.logic[0] != self.logic[1];
        self.pending_count = 0;
        self.blep = Blep::new();
        self.delay = [self.levels[usize::from(self.out)]; Blep::LATENCY + 1];
        self.at = 0;
    }

    fn schedule(&mut self, when: f64, height: f64) {
        if when < 1.0 {
            self.blep.step_fast(height, when.max(0.0));
        } else if self.pending_count < self.pending.len() {
            self.pending[self.pending_count] = (when, height);
            self.pending_count += 1;
        } else {
            self.dropped += 1;
        }
    }

    /// One sample: each comparator's crossings of its thresholds in it (VCO 1's, VCO 2's, as
    /// `Shapers::crossings` gives them); returns `@ring_wave`, aligned with the VCOs' outputs.
    pub fn step(
        &mut self,
        one: &super::shapers::Crossings,
        two: &super::shapers::Crossings,
    ) -> f64 {
        // Edges carried from the last sample.
        let carried = self.pending_count;
        self.pending_count = 0;
        for k in 0..carried {
            let (when, height) = self.pending[k];
            self.schedule(when - 1.0, height);
        }
        let (mut a, mut b) = (0, 0);
        let inv_h = 1.0 / self.h;
        while a < one.count || b < two.count {
            let take_one = b >= two.count || (a < one.count && one.at[a] <= two.at[b]);
            let (input, at, level, rising) = if take_one {
                a += 1;
                (0, one.at[a - 1], one.level[a - 1], one.rising[a - 1])
            } else {
                b += 1;
                (1, two.at[b - 1], two.level[b - 1], two.rising[b - 1])
            };
            self.above[input][usize::from(level)] = rising;
            let logic = self.resolve(input);
            if logic == self.logic {
                continue;
            }
            let other = usize::from(logic[1 - input]);
            let dir = usize::from(logic[input]);
            self.logic = logic;
            let out = logic[0] != logic[1];
            if out != self.out {
                let height = self.levels[usize::from(out)] - self.levels[usize::from(self.out)];
                let when = at + self.character.delays[input][other][dir] * inv_h;
                self.out = out;
                self.schedule(when, height);
            }
        }
        // The level at this sample's end: the output's state less the edges still due.
        let mut naive = self.levels[usize::from(self.out)];
        for k in 0..self.pending_count {
            naive -= self.pending[k].1;
        }
        self.delay[self.at] = naive;
        self.at = (self.at + 1) % self.delay.len();
        self.delay[self.at] + self.blep.take()
    }
}
