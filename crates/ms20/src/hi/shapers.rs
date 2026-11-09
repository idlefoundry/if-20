//! Each VCO's waveshapers in real time, from its core (`vco_core::Core`): the buffer (Q1 or Q12, a
//! source follower with R14 or R60), the AC-coupled saw output (C1 or C12 into R13 or R61, with the
//! pulse comparator's inverting input), VCO 1's diode triangle shaper (D2, D3, IC2.b, R5 to R9) and
//! each pulse comparator (VCO 1's IC2.a against the PW reference R10, R11, VR9, R12, into R2 and
//! R1; VCO 2's IC6.a against R70 and R69, into R63 and R64).
//!
//! The follower is algebraic each sample: its JFET is always saturated, `id = beta (1 + lambda vds)
//! (vgs - vto)^2` with its ohmic contacts, and equals R14's (R60's) current plus the saw node's load;
//! Newton's method on the buffer's voltage, counted and capped. The saw node's load (its resistor,
//! the comparator's bias current, VCO 1's rectifier) and VCO 1's triangle are tables over the saw
//! voltage from the offline DC solve of their own parts. The coupling capacitor is one slow state,
//! advanced each sample by its current. The saw and triangle are shaped from the core's ideal ramp
//! at its undelayed instant and delayed as the core's output is (the comparator needs the coupling
//! capacitor at that instant), and each reset's jump in them is band-limited by its own step, as
//! the core's is (a shaper applied to the band-limited ramp would make a spike where the ramp's
//! band-limited jump crosses the triangle's kink).
//!
//! Each comparator follows its macromodel (`vco_prep`'s `Amp`): its internal node moves at
//! `imax tanh(gm vd / imax) / Cx` between its clamps, the output follows through `rout` into its
//! divider. `vd` is taken from the ideal ramp (`Core::segment`) through the follower linearised at
//! the switching point, so over each piece of the ramp it is a line in time and the internal node a
//! log-cosh in closed form: the edge's slow start at low pitch (the saw takes up to 0.2 ms to cross
//! the input stage's 55 mV) and its slew at 1 V/us are both kept, each crossing within the sample.
//! The output is the average over the two sample intervals either side of each output instant
//! (eight points each while it moves; a triangular prefilter centred on the instant), delayed by
//! the band-limiting's latency to stay aligned with the saw. Left out: IC2.b's slew at the rectifier's
//! kink, the JFETs' charges at the buffer, and a PW change while running (the reference is solved
//! when the shapers are built).

use super::vco_core::{Blamp, Blep, Core, Segment};
use super::vco_prep::Net;
use ms20_circuit::{
    Panel, Trims,
    circuit::{self, Build},
    devices as md,
    part::{Kind, Part, Section},
};

/// The saw-node tables' span and points.
const SAW_SPAN: (f64, f64) = (-10.0, 10.0);
const POINTS: usize = 801;
/// Newton's cap for the follower.
const CAP: usize = 20;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Outputs {
    pub buffer: f64,
    pub saw: f64,
    /// VCO 1 only (NaN for VCO 2).
    pub triangle: f64,
    pub pulse: f64,
}

#[derive(Debug, Clone)]
pub struct Shapers {
    h: f64,
    // The follower.
    beta: f64,
    vto: f64,
    lambda: f64,
    rd: f64,
    rs: f64,
    raw: f64,
    g_source: f64,
    // The saw node: its load current leaving the node and the triangle, over the saw voltage.
    load: Vec<f64>,
    triangle: Vec<f64>,
    c_couple: f64,
    // The comparator.
    reference: f64,
    a: f64,
    b: f64,
    x_hi: f64,
    x_lo: f64,
    /// Output per internal node volt (rout into its divider), and the divider's ratio.
    k_out: f64,
    k_pulse: f64,
    // State.
    vc: f64,
    vb: f64,
    x: f64,
    delay: [f64; Blep::LATENCY + 1],
    /// The buffer, saw and triangle as computed now (undelayed), delayed with `delay`.
    late: [[f64; 3]; Blep::LATENCY + 1],
    at: usize,
    saw_steps: Blep,
    triangle_steps: Blep,
    saw_kinks: Blamp,
    triangle_kinks: Blamp,
    pulse_kinks: Blamp,
    /// The triangle's kink (saw volts) and its slope below and above it.
    kink: f64,
    below: f64,
    above: f64,
    pub newton_caps: u64,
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

fn subset(parts: &[Part], names: &[&str]) -> Vec<Part> {
    parts
        .iter()
        .filter(|p| names.contains(&p.refdes.as_str()))
        .cloned()
        .collect()
}

#[inline]
fn lncosh(z: f64) -> f64 {
    let a = z.abs();
    a + libm::log1p(libm::exp(-2.0 * a)) - std::f64::consts::LN_2
}

impl Shapers {
    pub fn new(
        section: Section,
        panel: &Panel,
        trims: &Trims,
        build: Build,
        rate: f64,
    ) -> Result<Self, String> {
        let parts = circuit::section_with(section, panel, trims, build)?;
        let id = section.id();
        let (jfet, source, couple, comparator, divider) = match section {
            Section::Vco1 => ("Q1", "R14", "C1", "IC2.a", ["R2", "R1"]),
            Section::Vco2 => ("Q12", "R60", "C12", "IC6.a", ["R63", "R64"]),
            _ => return Err("shapers are VCO 1's or VCO 2's".into()),
        };
        let card = match find(&parts, jfet)?.kind {
            Kind::J(model) => md::JFETS
                .iter()
                .copied()
                .find(|m| m.name == model)
                .ok_or("JFET card")?,
            _ => return Err(format!("{jfet} is not a JFET")),
        };
        let ohmic = card.ohmic().map_or((0.0, 0.0), |o| (o.rd, o.rs));
        let c_couple = match find(&parts, couple)?.kind {
            Kind::C(v) | Kind::Ce(v) => v,
            _ => return Err(format!("{couple} is not a capacitor")),
        };
        let amp = match find(&parts, comparator)?.kind {
            Kind::OpAmp(model) => md::OPAMPS
                .iter()
                .copied()
                .find(|m| m.name == model)
                .ok_or("op-amp card")?,
            _ => return Err(format!("{comparator} is not an op-amp")),
        };
        let saw = format!("{id}_saw");
        // The saw node's load over its voltage: through a 1 ohm sense resistor from a held node,
        // tabulated on the solved saw voltage. VCO 1's includes the triangle shaper.
        let shaper: &[&str] = match section {
            Section::Vco1 => &["R13", "D2", "D3", "IC2.b", "R8", "R9", "R5", "R6", "R7"],
            _ => &["R61"],
        };
        let mut at_saw = Vec::with_capacity(POINTS);
        let mut current = Vec::with_capacity(POINTS);
        let mut tri = Vec::with_capacity(POINTS);
        let mut net = Net::of_parts(section, &subset(&parts, shaper))?;
        net.add_r("sense", &saw, 1.0)?;
        net.fix("sense", 0.0)?;
        // The comparator's inverting input: its bias current leaves the node towards V-.
        net.inject(&saw, amp.ib)?;
        let (ks, kn) = (
            net.index(&saw).ok_or("saw")?,
            net.index("sense").ok_or("sense")?,
        );
        let kt = net.index(&format!("{id}_triangle"));
        let mut guess: Vec<f64> = Vec::new();
        for k in 0..POINTS {
            let v = SAW_SPAN.0 + (SAW_SPAN.1 - SAW_SPAN.0) * k as f64 / (POINTS - 1) as f64;
            net.set_held(kn, v);
            let x = net.dc(&guess)?;
            at_saw.push(x[ks]);
            current.push(v - x[ks]);
            tri.push(kt.map_or(f64::NAN, |t| x[t]));
            guess = x;
        }
        // Resample onto an even grid of the saw voltage itself.
        let even = |ys: &[f64]| -> Vec<f64> {
            (0..POINTS)
                .map(|k| {
                    let v = SAW_SPAN.0 + (SAW_SPAN.1 - SAW_SPAN.0) * k as f64 / (POINTS - 1) as f64;
                    let j = at_saw.partition_point(|&s| s < v).clamp(1, POINTS - 1);
                    let f = (v - at_saw[j - 1]) / (at_saw[j] - at_saw[j - 1]);
                    ys[j - 1] + f * (ys[j] - ys[j - 1])
                })
                .collect()
        };
        let load = even(&current);
        let triangle = even(&tri);
        // The comparator's reference with its bias current, and its output's levels.
        let reference_parts: &[&str] = match section {
            Section::Vco1 => &["R10", "R11", "VR9", "R12"],
            _ => &["R70", "R69"],
        };
        let mut names: Vec<&str> = reference_parts.to_vec();
        names.extend([comparator, divider[0], divider[1]]);
        let mut levels = [0.0; 2];
        let mut reference = 0.0;
        let out_node = |p: &Part| p.nodes[2].clone();
        let out_name = {
            let p = find(&parts, comparator)?;
            let n = out_node(p);
            n.trim_start_matches('@').to_string()
        };
        let plus = find(&parts, comparator)?.nodes[0].clone();
        for (k, v) in [-10.0, 10.0].into_iter().enumerate() {
            let mut net = Net::of_parts(section, &subset(&parts, &names))?;
            net.fix(&saw, v)?;
            let x = net.dc(&[])?;
            let pick = |n: &str| {
                net.index(n)
                    .or_else(|| net.index(&format!("{id}_{n}")))
                    .map(|i| x[i])
                    .ok_or_else(|| format!("missing node {n}"))
            };
            levels[k] = pick(&out_name)?;
            reference = pick(plus.trim_start_matches('@'))?;
        }
        let (r_a, r_b) = (ohms(&parts, divider[0])?, ohms(&parts, divider[1])?);
        let k_out = (r_a + r_b) / (r_a + r_b + amp.rout);
        let gm = 1e-3;
        let cx = gm / (2.0 * std::f64::consts::PI * amp.gbw);
        let imax = amp.sr * cx * (1.0 + amp.rout / amp.sr_load);
        let mut s = Self {
            h: 1.0 / rate,
            beta: card.beta,
            vto: card.vto,
            lambda: card.lambda,
            rd: ohmic.0,
            rs: ohmic.1,
            raw: circuit::RAILS
                .iter()
                .find(|r| r.0 == "raw")
                .map_or(18.0, |r| r.1),
            g_source: 1.0 / ohms(&parts, source)?,
            load,
            triangle,
            c_couple,
            reference,
            a: imax / cx,
            b: gm / imax,
            x_hi: levels[0] / k_out,
            x_lo: levels[1] / k_out,
            k_out,
            k_pulse: r_b / (r_a + r_b),
            vc: 0.0,
            vb: 0.0,
            x: levels[0] / k_out,
            delay: [0.0; Blep::LATENCY + 1],
            late: [[0.0; 3]; Blep::LATENCY + 1],
            at: 0,
            saw_steps: Blep::new(),
            triangle_steps: Blep::new(),
            saw_kinks: Blamp::new(rate),
            triangle_kinks: Blamp::new(rate),
            pulse_kinks: Blamp::new(rate),
            kink: 0.0,
            below: 0.0,
            above: 0.0,
            newton_caps: 0,
        };
        s.delay = [s.x; Blep::LATENCY + 1];
        // VCO 1's triangle: its kink where the table bends most within a volt of zero, and its
        // slope either side.
        if section == Section::Vco1 {
            let step = (SAW_SPAN.1 - SAW_SPAN.0) / (POINTS - 1) as f64;
            let mut best = (0.0, 0usize);
            for k in 1..POINTS - 1 {
                let v = SAW_SPAN.0 + step * k as f64;
                let bend = (s.triangle[k + 1] - 2.0 * s.triangle[k] + s.triangle[k - 1]).abs();
                if v.abs() < 1.0 && bend > best.0 {
                    best = (bend, k);
                }
            }
            s.kink = SAW_SPAN.0 + step * best.1 as f64;
            s.below = s.triangle_slope(s.kink - 0.3);
            s.above = s.triangle_slope(s.kink + 0.3);
        }
        Ok(s)
    }

    /// Starts the coupling capacitor where the saw node's mean is near zero for a ramp around
    /// `ramp_mean` (its periodic state is reached over C1's or C12's 0.1 s).
    pub fn start(&mut self, ramp_mean: f64) {
        self.vc = 0.0;
        let vb = self.follow(ramp_mean, 0.0);
        self.vc = vb;
        self.vb = self.follow(ramp_mean, self.vc);
    }

    /// The comparator's reference (V), its internal node's clamps (V) and its output per internal
    /// volt (diagnostic).
    pub fn comparator_levels(&self) -> (f64, f64, f64, f64) {
        (
            self.reference,
            self.x_lo,
            self.x_hi,
            self.k_out * self.k_pulse,
        )
    }

    /// The saw node's load current (leaving it) and its slope at saw voltage `v`.
    #[inline]
    fn load_at(&self, v: f64) -> (f64, f64) {
        let step = (SAW_SPAN.1 - SAW_SPAN.0) / (POINTS - 1) as f64;
        let f = ((v - SAW_SPAN.0) / step).clamp(0.0, (POINTS - 1) as f64 - 1e-9);
        let k = f as usize;
        let slope = (self.load[k + 1] - self.load[k]) / step;
        (
            self.load[k] + (f - k as f64) * (self.load[k + 1] - self.load[k]),
            slope,
        )
    }

    /// The triangle's slope against the saw at `v` (the table's local difference).
    fn triangle_slope(&self, v: f64) -> f64 {
        let e = 0.05;
        (self.triangle_at(v + e) - self.triangle_at(v - e)) / (2.0 * e)
    }

    #[inline]
    fn triangle_at(&self, v: f64) -> f64 {
        let step = (SAW_SPAN.1 - SAW_SPAN.0) / (POINTS - 1) as f64;
        let f = ((v - SAW_SPAN.0) / step).clamp(0.0, (POINTS - 1) as f64 - 1e-9);
        let k = f as usize;
        self.triangle[k] + (f - k as f64) * (self.triangle[k + 1] - self.triangle[k])
    }

    /// The JFET's current at gate `vr` and outer source `vb` carrying `l`, and its derivatives
    /// in `vb` (through `l` with slope `dl`) and in `vr`.
    #[inline]
    fn drain(&self, vr: f64, vb: f64, l: f64, dl: f64) -> (f64, f64, f64) {
        let u = vr - vb - self.rs * l - self.vto;
        if u <= 0.0 {
            return (0.0, 0.0, 0.0);
        }
        let w = self.raw - self.rd * l - vb - self.rs * l;
        let du = -1.0 - self.rs * dl;
        let dw = -1.0 - (self.rd + self.rs) * dl;
        let p = 1.0 + self.lambda * w;
        let id = self.beta * p * u * u;
        let d_vb = self.beta * (self.lambda * dw * u * u + p * 2.0 * u * du);
        let d_vr = self.beta * p * 2.0 * u;
        (id, d_vb, d_vr)
    }

    /// The buffer's voltage at ramp `vr` with the coupling capacitor at `vc`.
    fn follow(&mut self, vr: f64, vc: f64) -> f64 {
        let mut vb = if self.vb.is_finite() && self.vb != 0.0 {
            self.vb
        } else {
            vr - self.vto - 1.0
        };
        for k in 0..CAP {
            let (ls, dls) = self.load_at(vb - vc);
            let l = vb * self.g_source + ls;
            let dl = self.g_source + dls;
            let (id, d_vb, _) = self.drain(vr, vb, l, dl);
            let f = id - l;
            let df = d_vb - dl;
            let step = -f / df;
            vb += step.clamp(-2.0, 2.0);
            if step.abs() < 1e-12 + 1e-12 * vb.abs() {
                return vb;
            }
            if k == CAP - 1 {
                self.newton_caps += 1;
            }
        }
        vb
    }

    /// The ramp voltage at which the saw is `saw`, and the follower's slope there.
    fn inverse(&self, saw: f64) -> (f64, f64) {
        let vb = saw + self.vc;
        let (ls, dls) = self.load_at(saw);
        let l = vb * self.g_source + ls;
        let dl = self.g_source + dls;
        let w = self.raw - self.rd * l - vb - self.rs * l;
        let u = (l / (self.beta * (1.0 + self.lambda * w))).max(0.0).sqrt();
        let vr = vb + self.rs * l + self.vto + u;
        let (_, d_vb, d_vr) = self.drain(vr, vb, l, dl);
        (vr, if d_vb != dl { -d_vr / (d_vb - dl) } else { 1.0 })
    }

    /// One sample after the core's: its outputs aligned with the core's.
    pub fn tick(&mut self, core: &Core) -> Outputs {
        let seg = *core.segment();
        let h = self.h;
        // Each reset: the saw's and triangle's jumps (steps), and their changes of slope there
        // (the follower's slope and the triangle's differ either side of the jump).
        let keep = self.vb;
        for k in 0..seg.count {
            let low = self.follow(seg.threshold, self.vc) - self.vc;
            let high = self.follow(seg.top, self.vc) - self.vc;
            let (_, g_low) = self.inverse(low);
            let (_, g_high) = self.inverse(high);
            let frac = seg.resets[k];
            self.saw_steps.step(high - low, frac);
            self.triangle_steps
                .step(self.triangle_at(high) - self.triangle_at(low), frac);
            let (before, after) = (-g_low * seg.slope, -g_high * seg.slope);
            self.saw_kinks.kink(after - before, frac);
            self.triangle_kinks.kink(
                self.triangle_slope(high) * after - self.triangle_slope(low) * before,
                frac,
            );
        }
        self.vb = keep;
        // The triangle's kink where the falling ideal saw crosses it.
        if !self.triangle[0].is_nan() {
            let (vr_kink, g) = self.inverse(self.kink);
            let mut t = 0.0;
            let mut v = seg.v0;
            for k in 0..=seg.count {
                let end = if k < seg.count { seg.resets[k] * h } else { h };
                let v_end = v - seg.slope * (end - t);
                if v > vr_kink && v_end <= vr_kink {
                    let at = t + (v - vr_kink) / seg.slope;
                    let ds = -g * seg.slope;
                    self.triangle_kinks
                        .kink((self.below - self.above) * ds, at / h);
                }
                t = end;
                v = seg.top;
            }
        }
        // Everything at the ideal ramp's undelayed instant (the comparator's input needs the
        // coupling capacitor at that instant), delayed for the output with the corrections.
        let vb = self.follow(core.ramp(), self.vc);
        self.vb = vb;
        let vs = vb - self.vc;
        let (i, _) = self.load_at(vs);
        self.vc += self.h * i / self.c_couple;
        self.late[self.at] = [vb, vs, self.triangle_at(vs)];
        let pulse = self.comparator(&seg);
        let [b, s, t] = self.late[self.at];
        Outputs {
            buffer: b,
            saw: s + self.saw_steps.take() + self.saw_kinks.take(),
            triangle: t + self.triangle_steps.take() + self.triangle_kinks.take(),
            pulse,
        }
    }

    /// The comparator over one sample of the ideal ramp; returns its output delayed.
    fn comparator(&mut self, seg: &Segment) -> f64 {
        let (vr_switch, gain) = self.inverse(self.reference);
        let h = self.h;
        let q = gain * seg.slope;
        let mut x = self.x;
        let mut t = 0.0;
        let mut v = seg.v0;
        let mut slope_before = self.slope_of(x, gain * (vr_switch - v));
        for k in 0..=seg.count {
            let end = if k < seg.count { seg.resets[k] * h } else { h };
            let d0 = gain * (vr_switch - v);
            // A reset's jump in vd: a hard change of the internal node's slope.
            let slope_now = self.slope_of(x, d0);
            if k > 0 && slope_now != slope_before {
                self.pulse_kinks.kink(slope_now - slope_before, t / h);
            }
            let (x1, s1) = self.run(x, d0, q, t, end - t);
            x = x1;
            slope_before = s1;
            t = end;
            v = seg.top;
        }
        self.x = x;
        self.delay[self.at] = x;
        self.at = (self.at + 1) % self.delay.len();
        (self.delay[self.at] + self.pulse_kinks.take()) * self.k_out * self.k_pulse
    }

    /// The internal node's slope at `x` with input `d` (zero while it is clamped and pushed
    /// outwards).
    fn slope_of(&self, x: f64, d: f64) -> f64 {
        let p = libm::tanh(self.b * d);
        if (x >= self.x_hi && p >= 0.0) || (x <= self.x_lo && p <= 0.0) {
            0.0
        } else {
            self.a * p
        }
    }

    /// The internal node from `x` over `len` from `t0` (s into the sample) with `vd = d0 + q
    /// tau` (`q > 0`), its changes of slope added as band-limited kinks; returns its end and its
    /// slope there.
    fn run(&mut self, mut x: f64, d0: f64, q: f64, t0: f64, len: f64) -> (f64, f64) {
        let (a, b, h) = (self.a, self.b, self.h);
        if len <= 0.0 || q <= 0.0 {
            return (x, self.slope_of(x, d0));
        }
        let d = |tau: f64| d0 + q * tau;
        let mut tau = 0.0;
        for _ in 0..4 {
            if tau >= len {
                break;
            }
            let p = libm::tanh(b * d(tau));
            let clamped = (x >= self.x_hi && p >= 0.0) || (x <= self.x_lo && p <= 0.0);
            if clamped {
                // Released when vd changes sign (smoothly: tanh starts from zero).
                let tz = -d0 / q;
                if tz <= tau || tz >= len {
                    return (x, 0.0);
                }
                tau = tz;
                continue;
            }
            // Free from tau: where it reaches a clamp, if within the piece.
            let ds = d(tau);
            let k = a / (b * q);
            let hit = |target: f64, sign: f64| -> Option<f64> {
                let l = lncosh(b * ds) + (target - x) / k;
                if l < 0.0 {
                    return None;
                }
                let z = libm::acosh(libm::exp(l)) / b;
                let dz = sign * z;
                let tc = (dz - d0) / q;
                (tc > tau && tc <= len).then_some(tc)
            };
            let down = if ds < 0.0 {
                // Moving down until vd crosses zero.
                let tz = (-d0 / q).min(len);
                hit(self.x_lo, -1.0).filter(|&tc| tc <= tz)
            } else {
                None
            };
            let (stop, target) = match down {
                Some(tc) => (tc, Some(self.x_lo)),
                None => match hit(self.x_hi, 1.0) {
                    Some(tc) => (tc, Some(self.x_hi)),
                    None => (len, None),
                },
            };
            self.soft(d0, q, tau, stop, t0);
            x = match target {
                Some(level) => level,
                None => {
                    (x + k * (lncosh(b * d(stop)) - lncosh(b * ds))).clamp(self.x_lo, self.x_hi)
                }
            };
            if target.is_some() {
                self.pulse_kinks
                    .kink(-a * libm::tanh(b * d(stop)), (t0 + stop) / h);
            }
            tau = stop;
        }
        (x, self.slope_of(x, d(len)))
    }

    /// The curvature of the free node between `ta` and `tb` (where the input stage is within
    /// four of its linear widths), as kinks an eighth of a sample apart; none when it is wider
    /// than eight samples (band-limited already).
    fn soft(&mut self, d0: f64, q: f64, ta: f64, tb: f64, t0: f64) {
        let (a, b, h) = (self.a, self.b, self.h);
        let edge = 4.0 / b;
        let lo = ((-edge - d0) / q).max(ta);
        let hi = ((edge - d0) / q).min(tb);
        if hi <= lo || hi - lo > 8.0 * h {
            return;
        }
        let n = (((hi - lo) / (h / 8.0)).ceil() as usize).clamp(1, 64);
        let w = (hi - lo) / n as f64;
        let mut prev = libm::tanh(b * (d0 + q * lo));
        for i in 0..n {
            let t1 = lo + w * (i + 1) as f64;
            let next = libm::tanh(b * (d0 + q * t1));
            self.pulse_kinks
                .kink(a * (next - prev), (t0 + t1 - 0.5 * w) / h);
            prev = next;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A slow sweep through the switching point: the node runs from one clamp to the other,
    /// finite throughout.
    #[test]
    fn comparator_crosses_a_slow_sweep() {
        let mut sh = Shapers::new(
            Section::Vco2,
            &Panel::default(),
            &Trims::REFERENCE_2026_11_06,
            Build::REFERENCE_2026_11_06,
            48_000.0,
        )
        .expect("shapers");
        let (h, q) = (sh.h, 380.0);
        let mut x = sh.x_lo;
        let mut d = -0.02;
        for _ in 0..12 {
            let (x1, _) = sh.run(x, d, q, 0.0, h);
            assert!(x1.is_finite() && x1 >= x - 1e-9);
            x = x1;
            d += q * h;
        }
        assert_eq!(x, sh.x_hi);
    }
}
