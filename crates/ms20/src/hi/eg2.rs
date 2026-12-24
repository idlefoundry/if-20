//! EG2's C40 timing network, with IC22's three gate voltages supplied at its boundary.
//!
//! This is a cost-first precursor, not a complete HI envelope: the hold latch, Q21, Q22,
//! C41 and C43 still belong to the caller. It cannot replace EG2 in a voice. IC22's four
//! conducting channels retain the shared node and the source-dependent square law, using
//! plugin-kit's MOS equations. Only reverse-biased junction leakage/charge and IC21/IC20's
//! dynamics are omitted. The sustain wiper's load and movement during decay are retained.
//!
//! The four algebraic nodes have a diagonal/2 by 2 Jacobian; no general circuit solver is
//! introduced. C40 advances by exponential midpoint, exact for a constant affine current.
//! Every algebraic solve has a counted cap and returns an error at that cap.

use ms20_circuit::{
    Panel, Trims,
    circuit::{self, Build},
    devices,
    part::{Kind, POT_MIN, Section},
};
use plugin_kit_circuit::{dev::MosP, devices::Mos};

const CAP: usize = 32;
const NODE_TOL: f64 = 1e-10;
const GMIN: f64 = 1e-12;

/// Voltages at IC22's pins 10, 3 and 6, in volts (not logic flags).
#[derive(Debug, Clone, Copy)]
pub struct Gates {
    pub attack: f64,
    pub decay: f64,
    pub hold: f64,
}

/// Cost and convergence evidence, including failed solves.
#[derive(Debug, Clone, Copy, Default)]
pub struct Counters {
    pub solves: u64,
    pub iterations: u64,
    pub capped: u64,
}

/// Ideal buffered timing-network outputs. IC20/IC21 dynamics are not included.
#[derive(Debug, Clone, Copy)]
pub struct Output {
    pub vca: f64,
    pub reverse: f64,
}

/// The isolated timing-network candidate. Construct and change controls off the audio thread.
#[derive(Debug, Clone)]
pub struct Timing {
    n: MosP,
    p: MosP,
    vp: f64,
    attack_v: f64,
    attack_r: f64,
    sustain_v: f64,
    sustain_r: f64,
    decay_r: f64,
    release_r: f64,
    c: f64,
    ib: f64,
    // Fixed constants for allocation-free `set_panel`.
    attack_r_fixed: f64,
    r_vr33: f64,
    r_vr32: f64,
    r178: f64,
    r_vr31_release: f64,
    pot_sustain_r: f64,
    top_r: f64,
    top_v: f64,
    sustain_load: f64,
    // Attack terminal, shared node, decay source, release sink.
    x: [f64; 4],
    env: f64,
    counters: Counters,
}

impl Timing {
    /// All part values and controls come through the same build/trims entry point as the lab.
    /// EG2 has no trimmer in the current transcription.
    pub fn new(panel: &Panel, trims: &Trims, build: Build) -> Result<Self, String> {
        let eg = panel.eg2;
        if [eg.hold, eg.attack, eg.decay, eg.sustain, eg.release]
            .iter()
            .any(|v| !v.is_finite() || !(0.0..=1.0).contains(v))
        {
            return Err("invalid EG2 control".into());
        }
        let parts = circuit::parts_with(&[Section::Eg2], panel, trims, build)?;
        let kind = |name: &str| -> Result<&Kind, String> {
            parts
                .iter()
                .find(|p| p.refdes == name)
                .map(|p| &p.kind)
                .ok_or_else(|| format!("EG2 has no {name}"))
        };
        let value = |name: &str| -> Result<f64, String> {
            match *kind(name)? {
                Kind::R(r) | Kind::C(r) | Kind::Ce(r) => Ok(r),
                Kind::Rheostat { r, pos, .. } => Ok((r * pos).max(POT_MIN)),
                _ => Err(format!("EG2 {name} is not a scalar part")),
            }
        };
        let vp = circuit::RAILS
            .iter()
            .find(|(name, _)| *name == "vp")
            .ok_or("missing positive rail")?
            .1;
        let (pot_r, pot_pos) = match *kind("VR31.SUSTAIN")? {
            Kind::Pot { r, pos, .. } => (r, pos),
            _ => return Err("missing sustain pot".into()),
        };
        let (top, bottom) = (
            (pot_r * (1.0 - pot_pos)).max(POT_MIN),
            (pot_r * pot_pos).max(POT_MIN),
        );
        let parallel = |a: f64, b: f64| a * b / (a + b);
        let r169 = value("R169")?;
        let r168 = value("R168")?;
        let top_r = parallel(r169, r168);
        let top_v = vp * r168 / (r169 + r168);
        let sustain_load = value("R171")? + value("R172")?;
        let sustain_bottom = parallel(bottom, sustain_load);
        let sustain_r = parallel(top_r + top, sustain_bottom);
        let sustain_v = top_v * sustain_bottom / (top_r + top + sustain_bottom);
        let (r180, r179) = (value("R180")?, value("R179")?);
        let m = devices::CMOS
            .iter()
            .find(
                |m| matches!(kind("IC22"), Ok(Kind::Subcircuit { model, .. }) if *model == m.name),
            )
            .ok_or("missing IC22 device card")?;
        let card = |pmos: bool| {
            MosP::new(&Mos {
                name: "EG2 timing channel",
                pmos,
                vto: if pmos { -m.vto } else { m.vto },
                beta: m.kp,
                lambda: m.lambda,
                is: 1e-14,
            })
        };
        let ib = match kind("IC21")? {
            Kind::OpAmp(name) => {
                devices::OPAMPS
                    .iter()
                    .find(|m| m.name == *name)
                    .ok_or("missing IC21 card")?
                    .ib
            }
            _ => return Err("IC21 is not an amplifier".into()),
        };
        let track = |name: &str| -> Result<f64, String> {
            match *kind(name)? {
                Kind::Rheostat { r, .. } => Ok(r),
                _ => Err(format!("EG2 {name} is not a rheostat")),
            }
        };
        let attack_r_fixed = parallel(r180, r179);
        let r178 = value("R178")?;
        let attack_v = vp * r179 / (r180 + r179);
        Ok(Self {
            n: card(false),
            p: card(true),
            vp,
            attack_v,
            attack_r: value("VR33")? + attack_r_fixed,
            sustain_v,
            sustain_r,
            decay_r: value("VR32")? + r178 + sustain_r,
            release_r: value("VR31.RELEASE")?,
            c: value("C40")?,
            ib,
            attack_r_fixed,
            r_vr33: track("VR33")?,
            r_vr32: track("VR32")?,
            r178,
            r_vr31_release: track("VR31.RELEASE")?,
            pot_sustain_r: pot_r,
            top_r,
            top_v,
            sustain_load,
            x: [attack_v, sustain_v, sustain_v, 0.0],
            env: 0.0,
            counters: Counters::default(),
        })
    }

    /// Updates ATTACK, DECAY, SUSTAIN and RELEASE in closed form without allocation.
    pub fn set_panel(&mut self, panel: &Panel) -> Result<(), String> {
        let eg = panel.eg2;
        if [eg.hold, eg.attack, eg.decay, eg.sustain, eg.release]
            .iter()
            .any(|v| !v.is_finite() || !(0.0..=1.0).contains(v))
        {
            return Err("invalid EG2 control".into());
        }
        let parallel = |a: f64, b: f64| a * b / (a + b);
        let top = (self.pot_sustain_r * (1.0 - eg.sustain)).max(POT_MIN);
        let bottom = (self.pot_sustain_r * eg.sustain).max(POT_MIN);
        let sustain_bottom = parallel(bottom, self.sustain_load);
        self.sustain_r = parallel(self.top_r + top, sustain_bottom);
        self.sustain_v = self.top_v * sustain_bottom / (self.top_r + top + sustain_bottom);
        self.attack_r = (self.r_vr33 * eg.attack).max(POT_MIN) + self.attack_r_fixed;
        self.decay_r = (self.r_vr32 * eg.decay).max(POT_MIN) + self.r178 + self.sustain_r;
        self.release_r = (self.r_vr31_release * eg.release).max(POT_MIN);
        Ok(())
    }

    pub fn counters(&self) -> Counters {
        self.counters
    }

    /// Resets C40 and the algebraic warm start to rest (zero allocations).
    pub(super) fn reset_to_rest(&mut self) {
        self.x = [self.attack_v, self.sustain_v, self.sustain_v, 0.0];
        self.env = 0.0;
    }

    /// Evaluate one channel and its partial derivatives in its drain and source voltages.
    /// Body junctions are evaluated by the shared device but not stamped here (see module scope).
    fn channel(
        m: &MosP,
        pmos: bool,
        drain: f64,
        source: f64,
        gate: f64,
        bulk: f64,
    ) -> (f64, f64, f64) {
        let sign = if pmos { -1.0 } else { 1.0 };
        let v = [
            sign * (gate - source),
            sign * (drain - source),
            sign * (bulk - source),
            sign * (bulk - drain),
        ];
        let mut i = [0.0; 3];
        let mut j = [0.0; 12];
        m.eval(&v, &mut i, &mut j);
        (sign * i[0], j[1], -j[0] - j[1])
    }

    /// Capacitor current, its total derivative in C40's voltage, and sustain wiper voltage.
    fn current(&mut self, env: f64, g: Gates) -> Result<(f64, f64, f64, f64), String> {
        self.counters.solves += 1;
        for _ in 0..CAP {
            self.counters.iterations += 1;
            let [a, s, d, r] = self.x;
            let (ip, ip_e, ip_a) = Self::channel(&self.p, true, env, a, g.attack, self.vp);
            let (ie, ie_e, ie_s) = Self::channel(&self.n, false, env, s, g.attack, 0.0);
            let (id, id_s, id_d) = Self::channel(&self.n, false, s, d, g.decay, 0.0);
            let (ir, ir_r, _) = Self::channel(&self.n, false, r, 0.0, g.hold, 0.0);
            let fa = (a - self.attack_v) / self.attack_r - ip;
            let fs = id - ie + GMIN * s;
            let fd = (d - self.sustain_v) / self.decay_r - id + GMIN * d;
            let fr = ir + (r - env) / self.release_r;
            let ja = 1.0 / self.attack_r - ip_a;
            let (jss, jsd, jds, jdd) = (
                id_s - ie_s + GMIN,
                id_d,
                -id_s,
                1.0 / self.decay_r - id_d + GMIN,
            );
            let det = jss * jdd - jsd * jds;
            let jr = ir_r + 1.0 / self.release_r;
            let delta = [
                fa / ja,
                (jdd * fs - jsd * fd) / det,
                (jss * fd - jds * fs) / det,
                fr / jr,
            ];
            if !delta.iter().all(|v| v.is_finite()) {
                return Err("non-finite EG2 algebraic solve".into());
            }
            if delta.iter().all(|v| v.abs() <= NODE_TOL) {
                let da = ip_e / ja;
                let ds = ie_e * jdd / det;
                let dr = 1.0 / (self.release_r * jr);
                // Use the channel side of the release branch: E-r loses digits when the
                // release pot is at its 0.1 ohm minimum and its switch is off.
                let slope = -(ip_e + ip_a * da) - (ie_e + ie_s * ds) - ir_r * dr;
                let current = -ip - ie - ir - self.ib;
                let wiper = self.sustain_v + (d - self.sustain_v) / self.decay_r * self.sustain_r;
                let wiper_slope = -jds * ie_e / det * self.sustain_r / self.decay_r;
                return Ok((current, slope, wiper, wiper_slope));
            }
            for (x, delta) in self.x.iter_mut().zip(delta) {
                *x -= delta.clamp(-2.0, 2.0);
            }
        }
        self.counters.capped += 1;
        Err("EG2 algebraic solve stopped at its cap".into())
    }

    /// Advance a segment with constant gate voltages, for `seconds`. Split at external events.
    /// No memory allocation or table construction on a successful step.
    pub fn step(&mut self, gates: Gates, seconds: f64) -> Result<Output, String> {
        if ![gates.attack, gates.decay, gates.hold, seconds]
            .iter()
            .all(|v| v.is_finite())
            || seconds <= 0.0
            || seconds > 1.0 / 1000.0
            || [gates.attack, gates.decay, gates.hold]
                .iter()
                .any(|v| !(-1.0..=self.vp + 1.0).contains(v))
        {
            return Err("invalid EG2 timing input".into());
        }
        let (i, j, _, _) = self.current(self.env, gates)?;
        let z = 0.5 * seconds * j / self.c;
        let phi = if z == 0.0 { 1.0 } else { libm::expm1(z) / z };
        let mid = self.env + 0.5 * seconds * i / self.c * phi;
        let (im, jm, _, _) = self.current(mid, gates)?;
        let zm = 0.5 * seconds * jm / self.c;
        let sinhc = if zm == 0.0 { 1.0 } else { libm::sinh(zm) / zm };
        self.env += seconds * im / self.c * sinhc;
        let (_, _, sustain, _) = self.current(self.env, gates)?;
        if !self.env.is_finite() || !sustain.is_finite() {
            return Err("non-finite EG2 output".into());
        }
        Ok(Output {
            vca: self.env,
            reverse: sustain - self.env,
        })
    }
}

/// Contour-rate timing solve, with cubic interpolation and explicit event restarts.
/// A prediction assumes constant gates; an event discards its unused future and restarts
/// at the interpolated present. This introduces no output delay.
#[derive(Debug, Clone)]
pub struct RateTiming {
    timing: Timing,
    h: f64,
    elapsed: f64,
    curve: [[f64; 4]; 2],
    ready: bool,
}

impl RateTiming {
    pub(super) fn present(&self) -> Output {
        let v = if self.ready {
            self.at(self.elapsed)
        } else {
            [self.timing.env, self.timing.sustain_v]
        };
        Output {
            vca: v[0],
            reverse: v[1] - v[0],
        }
    }
    /// C40's present rate (V/s) from the prediction (zero before one exists).
    pub(super) fn slope(&self) -> f64 {
        if !self.ready {
            return 0.0;
        }
        let s = self.elapsed / self.h;
        let c = self.curve[0];
        (c[1] + s * (2.0 * c[2] + s * 3.0 * c[3])) / self.h
    }
    pub(super) fn restart(&mut self, g: Gates) -> Result<(), String> {
        if self.ready {
            self.timing.env = self.at(self.elapsed)[0];
        }
        self.ready = false;
        self.prepare(g)
    }
    pub(super) fn set_panel(&mut self, panel: &Panel, g: Gates) -> Result<(), String> {
        self.timing.set_panel(panel)?;
        self.restart(g)
    }
    pub(super) fn polynomial(&mut self, g: Gates) -> Result<([f64; 4], f64), String> {
        if !self.ready || self.elapsed >= self.h {
            self.prepare(g)?;
        }
        let s = self.elapsed / self.h;
        let c = self.curve[0];
        Ok((
            [
                c[0] + s * (c[1] + s * (c[2] + s * c[3])),
                (c[1] + s * (2.0 * c[2] + s * 3.0 * c[3])) / self.h,
                (c[2] + 3.0 * c[3] * s) / (self.h * self.h),
                c[3] / (self.h * self.h * self.h),
            ],
            self.h - self.elapsed,
        ))
    }
    pub fn new(
        panel: &Panel,
        trims: &Trims,
        build: Build,
        rate: f64,
        every: usize,
    ) -> Result<Self, String> {
        if !rate.is_finite() || rate < super::MIN_SAMPLE_RATE || !(1..=16).contains(&every) {
            return Err("invalid EG2 contour rate".into());
        }
        Ok(Self {
            timing: Timing::new(panel, trims, build)?,
            // At low host rates, keep the prediction interval bounded. The event solver
            // still advances by the actual elapsed time and can cross multiple predictions.
            h: every as f64 / rate.max(32_000.0),
            elapsed: 0.0,
            curve: [[0.0; 4]; 2],
            ready: false,
        })
    }

    pub fn counters(&self) -> Counters {
        self.timing.counters()
    }

    /// Resets the contour predictor and C40 state to rest (zero allocations).
    pub(super) fn reset_to_rest(&mut self) {
        self.timing.reset_to_rest();
        self.elapsed = 0.0;
        self.curve = [[0.0; 4]; 2];
        self.ready = false;
    }

    #[inline]
    fn at(&self, time: f64) -> [f64; 2] {
        let s = time / self.h;
        self.curve
            .map(|c| c[0] + s * (c[1] + s * (c[2] + s * c[3])))
    }

    #[inline(never)]
    fn prepare(&mut self, g: Gates) -> Result<(), String> {
        let e0 = self.timing.env;
        let (i0, j0, w0, dw0) = self.timing.current(e0, g)?;
        let f0 = i0 / self.timing.c;
        let j = j0 / self.timing.c;
        let z = self.h * j;
        let phi1 = |z: f64| if z == 0.0 { 1.0 } else { libm::expm1(z) / z };
        let phi3 = if z.abs() < 0.1 {
            1.0 / 6.0
                + z * (1.0 / 24.0
                    + z * (1.0 / 120.0
                        + z * (1.0 / 720.0
                            + z * (1.0 / 5040.0 + z * (1.0 / 40320.0 + z / 362880.0)))))
        } else {
            (libm::expm1(z) - z - 0.5 * z * z) / (z * z * z)
        };
        // Third-order exponential Rosenbrock step. The residual at the half step
        // corrects the current's curvature; an affine current has zero residual.
        let mid_delta = 0.5 * self.h * phi1(0.5 * z) * f0;
        let fm = self.timing.current(e0 + mid_delta, g)?.0 / self.timing.c;
        let e1 = e0 + self.h * phi1(z) * f0 + 8.0 * self.h * phi3 * (fm - f0 - j * mid_delta);
        self.timing.env = e1;
        let (i1, _, w1, dw1) = self.timing.current(e1, g)?;
        let f1 = i1 / self.timing.c;
        let cubic = |v0: f64, v1: f64, d0: f64, d1: f64| {
            [
                v0,
                self.h * d0,
                3.0 * (v1 - v0) - self.h * (2.0 * d0 + d1),
                2.0 * (v0 - v1) + self.h * (d0 + d1),
            ]
        };
        self.curve = [cubic(e0, e1, f0, f1), cubic(w0, w1, dw0 * f0, dw1 * f1)];
        self.elapsed = 0.0;
        self.ready = true;
        Ok(())
    }

    #[inline]
    pub fn step(&mut self, gates: Gates, seconds: f64, event: bool) -> Result<Output, String> {
        if !seconds.is_finite()
            || seconds <= 0.0
            || seconds > 1e-3
            || !(-1.0..=16.0).contains(&gates.attack)
            || !(-1.0..=16.0).contains(&gates.decay)
            || !(-1.0..=16.0).contains(&gates.hold)
        {
            return Err("invalid EG2 contour input".into());
        }
        if !event && self.ready && seconds <= self.h - self.elapsed {
            self.elapsed += seconds;
        } else {
            self.step_slow(gates, seconds, event)?;
        }
        let [env, sustain] = self.at(self.elapsed);
        if !env.is_finite() || !sustain.is_finite() {
            return Err("non-finite EG2 contour output".into());
        }
        Ok(Output {
            vca: env,
            reverse: sustain - env,
        })
    }

    #[inline(never)]
    fn step_slow(&mut self, gates: Gates, seconds: f64, event: bool) -> Result<(), String> {
        if event && self.ready {
            self.timing.env = self.at(self.elapsed)[0];
            self.ready = false;
        }
        let mut left = seconds;
        while left > 0.0 {
            if !self.ready || self.elapsed >= self.h {
                self.prepare(gates)?;
            }
            let step = left.min(self.h - self.elapsed);
            self.elapsed += step;
            left -= step;
            if left < 1e-15 {
                break;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constant_gate_contour_interpolation_matches_fine_timing_steps() {
        let p = Panel::default();
        let mut direct = Timing::new(&p, &Trims::FACTORY, Build::DRAWING).expect("model");
        let mut slow =
            RateTiming::new(&p, &Trims::FACTORY, Build::DRAWING, 48_000.0, 8).expect("model");
        let g = Gates {
            attack: 0.0,
            decay: 15.0,
            hold: 0.0,
        };
        let mut max = 0.0f64;
        for k in 0..2400 {
            let a = direct.step(g, 1.0 / 48_000.0).expect("fine step");
            let b = slow.step(g, 1.0 / 48_000.0, k == 0).expect("contour step");
            max = max.max((a.vca - b.vca).abs());
        }
        eprintln!("constant-gate interpolation difference {max:.9e} V");
        assert!(max < 3e-6);
        assert_eq!(slow.counters().capped, 0);
    }

    #[test]
    fn contour_events_discard_the_unused_prediction_without_a_delay() {
        let p = Panel::default();
        let mut fine = Timing::new(&p, &Trims::FACTORY, Build::DRAWING).expect("model");
        let mut slow =
            RateTiming::new(&p, &Trims::FACTORY, Build::DRAWING, 48_000.0, 8).expect("model");
        for k in 0..1000 {
            let phase = k % 37;
            let g = if phase < 11 {
                Gates {
                    attack: 0.0,
                    decay: 15.0,
                    hold: 0.0,
                }
            } else {
                Gates {
                    attack: 15.0,
                    decay: 0.0,
                    hold: 15.0,
                }
            };
            let a = fine.step(g, 1.0 / 48_000.0).expect("fine");
            let b = slow
                .step(g, 1.0 / 48_000.0, phase == 0 || phase == 11)
                .expect("interpolated");
            assert!(
                (a.vca - b.vca).abs() < 1e-4,
                "sample {k}: {} vs {}",
                a.vca,
                b.vca
            );
        }
        assert_eq!(slow.counters().capped, 0);
    }

    #[test]
    fn contour_rate_and_step_inputs_fail_closed() {
        let p = Panel::default();
        for (rate, every) in [
            (f64::NAN, 8),
            (f64::INFINITY, 8),
            (0.0, 8),
            (48_000.0, 0),
            (48_000.0, 17),
        ] {
            assert!(RateTiming::new(&p, &Trims::FACTORY, Build::DRAWING, rate, every).is_err());
        }
        let mut m =
            RateTiming::new(&p, &Trims::FACTORY, Build::DRAWING, 48_000.0, 8).expect("model");
        let g = Gates {
            attack: 0.0,
            decay: 15.0,
            hold: 0.0,
        };
        for h in [f64::NAN, f64::INFINITY, 0.0, -1.0, 1.0] {
            assert!(m.step(g, h, false).is_err());
        }
        assert!(
            m.step(
                Gates {
                    attack: f64::NAN,
                    ..g
                },
                1.0 / 48_000.0,
                true
            )
            .is_err()
        );
    }

    #[test]
    fn eliminated_current_derivative_matches_central_differences() {
        for controls in [0.0, 0.5, 1.0] {
            let mut p = Panel::default();
            p.eg2.attack = controls;
            p.eg2.decay = controls;
            p.eg2.release = controls;
            for g in [
                Gates {
                    attack: 0.0,
                    decay: 15.0,
                    hold: 0.0,
                },
                Gates {
                    attack: 15.0,
                    decay: 15.0,
                    hold: 0.0,
                },
                Gates {
                    attack: 15.0,
                    decay: 0.0,
                    hold: 15.0,
                },
                Gates {
                    attack: 7.0,
                    decay: 8.0,
                    hold: 7.0,
                },
            ] {
                let mut m = Timing::new(&p, &Trims::FACTORY, Build::DRAWING).expect("model");
                for v in [0.01, 2.0, 5.0, 8.0] {
                    let (_, j, _, _) = m.current(v, g).expect("current");
                    let up = m.current(v + 1e-4, g).expect("up").0;
                    let down = m.current(v - 1e-4, g).expect("down").0;
                    let difference = (up - down) / 2e-4;
                    assert!(
                        (difference - j).abs() < 2e-9 + 1e-5 * j.abs(),
                        "controls {controls}, gates {g:?}, env {v}: {j} vs {difference}"
                    );
                }
                assert_eq!(m.counters().capped, 0);
            }
        }
    }

    #[test]
    fn every_algebraic_iteration_cap_is_counted_and_fails() {
        let mut m = Timing::new(&Panel::default(), &Trims::FACTORY, Build::DRAWING).expect("model");
        // Each node moves at most 2 V per iteration. This deliberately invalid warm start
        // cannot recover in 32 iterations; it must never quietly return an output.
        m.x = [1e6; 4];
        assert!(
            m.current(
                2.0,
                Gates {
                    attack: 15.0,
                    decay: 15.0,
                    hold: 15.0
                }
            )
            .is_err()
        );
        assert_eq!(m.counters().capped, 1);
        assert_eq!(m.counters().iterations, CAP as u64);
    }
}
