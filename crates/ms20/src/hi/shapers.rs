//! Each VCO's waveshapers in real time, from its core (`vco_core::Core`): the buffer (Q1 or Q12, a
//! source follower with R14 or R60), the AC-coupled saw output (C1 or C12 into R13 or R61, with the
//! pulse comparator's inverting input), VCO 1's diode triangle shaper (D2, D3, IC2.b, R5 to R9) and
//! each pulse comparator (VCO 1's IC2.a against the PW reference, `pw::PARTS`: R10, R11, the PWM IN
//! normal where the build has the jack, VR9 and R12, into R2 and R1; VCO 2's IC6.a against R70 and
//! R69, into R63 and R64).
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
//!
//! For the voice: [`Shapers::set_saw_load`] adds the mixer's load to the saw node (its LEVEL pot
//! when the saw is selected, `hi::mixer::Mixer::source_loads`), and [`Shapers::watch`] records
//! the instants within each sample at which the comparator's output crosses up to two levels
//! (the ring modulator's thresholds), from the same closed form that moves it.

use std::sync::Arc;

use super::pw;
use super::rt_net::RtNet;
use super::vco_core::{Blamp, Blep, Core, CoreMap, Segment};
use super::vco_prep::{Net, SHAPE, SHAPE_POST, SHAPE_PRE};
use crate::calibration::Calibration;
use ms20_circuit::{
    Panel, circuit, devices as md,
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
    inv_h: f64,
    h_over_c: f64,
    // The follower.
    beta: f64,
    vto: f64,
    lambda: f64,
    rd: f64,
    rs: f64,
    raw: f64,
    g_source: f64,
    // The saw node: its load current leaving the node and the triangle, over the saw voltage.
    load: Arc<[f64; POINTS]>,
    triangle: Arc<[f64; POINTS]>,
    has_tri: bool,
    // The comparator.
    reference: f64,
    a: f64,
    b: f64,
    inv_b: f64,
    x_hi: f64,
    x_lo: f64,
    /// Output per internal node volt (rout into its divider), and the divider's ratio.
    k_out: f64,
    k_pulse: f64,
    k_out_pulse: f64,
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
    /// Time since the last reset at the start of the next sample, s.
    since_reset: f64,
    /// The per-sample follower's last ramp and slope (its predictor).
    last_vr: f64,
    last_gain: f64,
    /// This sample's curvature, as slope changes and their moments in time, positive and
    /// negative apart: (sum, sum times t, sum times t squared) each.
    curve: [(f64, f64, f64); 2],
    triangle_kinks: Blamp,
    pulse_kinks: Blamp,
    /// VCO 1's triangle: its glitch at each reset (IC2.b slewing while the saw sweeps through
    /// the kink), V s, at each of `CoreMap::currents`; empty until prepared.
    glitch: Vec<f64>,
    /// The first of those currents and ln of their ratio (so a lookup allocates nothing).
    glitch_i0: f64,
    glitch_step: f64,
    /// The triangle's kink (saw volts) and its slope below and above it.
    kink: f64,
    below: f64,
    above: f64,
    pub newton_caps: u64,
    /// The mixer's load on the saw node, S (0 unless the saw is selected).
    saw_load: f64,
    /// The comparator output's levels watched (NaN: none), and this sample's crossings of them.
    watch: [f64; 2],
    crossings: Crossings,
    /// VCO 1's PW reference divider constants for allocation-free `set_pw` (`None` for VCO 2).
    pw_div: Option<PwDivider>,
    /// VCO 2's comparator references `(open, grounded)` for `Pulse`/`Saw` vs `Square`/`Ring` (`None` for VCO 1).
    vco2_refs: Option<(f64, f64)>,
    /// Pre-cached `load_at(self.kink)` and `load_at(self.reference)` (refreshed on load/ref changes).
    kink_load: (f64, f64),
    ref_load: (f64, f64),
}

#[derive(Debug, Clone, Copy)]
struct PwDivider {
    v_top_src: f64,
    r_top_src: f64,
    vr9_r: f64,
    r12: f64,
    ib: f64,
}

impl PwDivider {
    fn threshold(&self, pulse_width: f64) -> Result<f64, String> {
        let (up, lo) = crate::adapt::pot_halves(self.vr9_r, pulse_width)?;
        let r_up = self.r_top_src + up;
        let r_lo = lo + self.r12;
        Ok((self.v_top_src / r_up - self.ib) / (1.0 / r_up + 1.0 / r_lo))
    }
}

/// The instants within one sample at which the comparator's output crossed a watched level, in
/// time order: each as (the share of the sample from its start, the level's index, rising), on
/// the undelayed time base (the outputs are a band-limiting latency later).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Crossings {
    pub count: usize,
    pub at: [f64; Crossings::CAPACITY],
    pub level: [u8; Crossings::CAPACITY],
    pub rising: [bool; Crossings::CAPACITY],
    /// Crossings beyond the capacity in this sample (none expected; counted).
    pub dropped: u64,
}

impl Crossings {
    pub const CAPACITY: usize = 8;

    fn push(&mut self, at: f64, level: usize, rising: bool) {
        if self.count == Self::CAPACITY {
            self.dropped += 1;
            return;
        }
        // Insert in time order.
        let mut k = self.count;
        while k > 0 && self.at[k - 1] > at {
            self.at[k] = self.at[k - 1];
            self.level[k] = self.level[k - 1];
            self.rising[k] = self.rising[k - 1];
            k -= 1;
        }
        self.at[k] = at;
        self.level[k] = level as u8;
        self.rising[k] = rising;
        self.count += 1;
    }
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

/// The ideal ramp at `t` into a sample of `h` s.
fn ideal(seg: &Segment, h: f64, t: f64) -> f64 {
    let mut v = seg.v0;
    let mut from = 0.0;
    for k in 0..seg.count {
        let tr = seg.resets[k] * h;
        if t < tr {
            break;
        }
        v = seg.top;
        from = tr;
    }
    v - seg.slope * (t - from)
}

#[inline]
fn lncosh(z: f64) -> f64 {
    let a = z.abs();
    // For a > 19, exp(-2a) < 3.1e-17 < f64::EPSILON / 2, so ln_1p(exp(-2a)) == 0.0 in f64.
    if a > 19.0 {
        a - std::f64::consts::LN_2
    } else {
        a + (-2.0 * a).exp().ln_1p() - std::f64::consts::LN_2
    }
}

#[inline]
fn acosh_exp(l: f64) -> f64 {
    // acosh(exp(l)) = l + ln(1 + sqrt(1 - exp(-2l))); for l > 19, exp(-2l) < eps/2.
    if l > 19.0 {
        l + std::f64::consts::LN_2
    } else {
        l.exp().acosh()
    }
}

#[inline]
fn fast_tanh(u: f64) -> f64 {
    if u.abs() > 19.0 {
        1.0_f64.copysign(u)
    } else {
        u.tanh()
    }
}

impl Shapers {
    pub fn new(
        section: Section,
        panel: &Panel,
        cal: &Calibration,
        rate: f64,
    ) -> Result<Self, String> {
        let parts = circuit::section_with(section, panel, &cal.trims, cal.build)?;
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
        let even = |ys: &[f64]| -> Arc<[f64; POINTS]> {
            let v: Vec<f64> = (0..POINTS)
                .map(|k| {
                    let v = SAW_SPAN.0 + (SAW_SPAN.1 - SAW_SPAN.0) * k as f64 / (POINTS - 1) as f64;
                    let j = at_saw.partition_point(|&s| s < v).clamp(1, POINTS - 1);
                    let f = (v - at_saw[j - 1]) / (at_saw[j] - at_saw[j - 1]);
                    ys[j - 1] + f * (ys[j] - ys[j - 1])
                })
                .collect();
            let boxed: Box<[f64; POINTS]> = v
                .into_boxed_slice()
                .try_into()
                .expect("exact POINTS length");
            Arc::from(boxed)
        };
        let load = even(&current);
        let triangle = even(&tri);
        let has_tri = !triangle[0].is_nan();
        // The comparator's reference with its bias current, and its output's levels. VCO 1's is
        // `pw::PARTS`, the PWM IN normal included where the build has the jack (without it, VR9's
        // top is cut from the divider on such a build).
        let reference_parts: Vec<&str> = match section {
            Section::Vco1 => pw::PARTS
                .into_iter()
                .filter(|&n| n != "PwmIn.normal" || cal.build.pwm_in.jack())
                .collect(),
            _ => vec!["R70", "R69"],
        };
        for name in &reference_parts {
            find(&parts, name)?;
        }
        let mut names: Vec<&str> = reference_parts;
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
        let pw_div = if section == Section::Vco1 {
            let vp = circuit::RAILS
                .iter()
                .find(|r| r.0 == "vp")
                .map_or(15.0, |r| r.1);
            let r10 = ohms(&parts, "R10")?;
            let r11 = ohms(&parts, "R11")?;
            let r_normal = if cal.build.pwm_in.jack() {
                match find(&parts, "PwmIn.normal")?.kind {
                    Kind::R(v) | Kind::Link(v) => v,
                    _ => return Err("PwmIn.normal is not resistive".into()),
                }
            } else {
                0.0
            };
            let vr9_r = match find(&parts, "VR9")?.kind {
                Kind::Pot { r, .. } => r,
                _ => return Err("VR9 is not a pot".into()),
            };
            let r12 = ohms(&parts, "R12")?;
            Some(PwDivider {
                v_top_src: vp * r11 / (r10 + r11),
                r_top_src: r10 * r11 / (r10 + r11) + r_normal,
                vr9_r,
                r12,
                ib: amp.ib,
            })
        } else {
            None
        };
        let vco2_refs = if section == Section::Vco2 {
            let vp = circuit::RAILS
                .iter()
                .find(|r| r.0 == "vp")
                .map_or(15.0, |r| r.1);
            let r70 = ohms(&parts, "R70")?;
            let r69 = ohms(&parts, "R69")?;
            // SW-4.reference grounds vco2_reference through a 0.1 ohm contact on Square and Ring.
            let grounded = (vp / r70 - amp.ib) / (1.0 / r70 + 1.0 / r69 + 1.0 / 0.1);
            Some((reference, grounded))
        } else {
            None
        };
        let h = 1.0 / rate;
        let b = gm / imax;
        let k_pulse = r_b / (r_a + r_b);
        let mut s = Self {
            h,
            inv_h: rate,
            h_over_c: h / c_couple,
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
            has_tri,
            reference,
            a: imax / cx,
            b,
            inv_b: 1.0 / b,
            x_hi: levels[0] / k_out,
            x_lo: levels[1] / k_out,
            k_out,
            k_pulse,
            k_out_pulse: k_out * k_pulse,
            vc: 0.0,
            vb: 0.0,
            x: levels[0] / k_out,
            delay: [0.0; Blep::LATENCY + 1],
            late: [[0.0; 3]; Blep::LATENCY + 1],
            at: 0,
            saw_steps: Blep::new(),
            triangle_steps: Blep::new(),
            saw_kinks: Blamp::new(rate),
            since_reset: f64::INFINITY,
            last_vr: f64::NAN,
            last_gain: 1.0,
            curve: [(0.0, 0.0, 0.0); 2],
            triangle_kinks: Blamp::new(rate),
            pulse_kinks: Blamp::new(rate),
            glitch: Vec::new(),
            glitch_i0: 1.0,
            glitch_step: 1.0,
            kink: 0.0,
            below: 0.0,
            above: 0.0,
            newton_caps: 0,
            saw_load: 0.0,
            watch: [f64::NAN; 2],
            crossings: Crossings::default(),
            pw_div,
            vco2_refs,
            kink_load: (0.0, 0.0),
            ref_load: (0.0, 0.0),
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
        s.refresh_cached_loads();
        Ok(s)
    }

    /// Starts the coupling capacitor where the saw is zero at `ramp_mean` (its periodic state is
    /// reached over C1's or C12's 0.1 s; [`Shapers::start_between`] starts nearer it).
    pub fn start(&mut self, ramp_mean: f64) {
        self.start_between(ramp_mean, ramp_mean);
    }

    /// Starts the coupling capacitor where the saw's mean is zero over a ramp falling evenly from
    /// `high` to `low` (the ideal sawtooth's period): a fixed point, the follower's load depending
    /// on it.
    pub fn start_between(&mut self, low: f64, high: f64) {
        const N: usize = 16;
        self.vc = 0.0;
        for _ in 0..60 {
            let mut mean = 0.0;
            for k in 0..N {
                let v = low + (high - low) * (k as f64 + 0.5) / N as f64;
                mean += self.follow(v, self.vc) - self.vc;
            }
            mean /= N as f64;
            self.vc += mean;
            if mean.abs() < 1e-12 {
                break;
            }
        }
        self.vb = self.follow(0.5 * (low + high), self.vc);
    }

    /// VCO 1's triangle glitch at each reset, from the device-level triangle shaper (D2, D3, IC2.b,
    /// R5 to R9) stepped at 10 ns through each map entry's recorded reset waveform: its area beyond
    /// the static table applied to the ideal saw, V s. Off the audio thread (a fraction of a
    /// second).
    pub fn prepare_glitch(
        &mut self,
        panel: &Panel,
        cal: &Calibration,
        map: &CoreMap,
    ) -> Result<(), String> {
        if map.section != Section::Vco1 || map.shapes.is_empty() {
            return Ok(());
        }
        let parts = circuit::section_with(Section::Vco1, panel, &cal.trims, cal.build)?;
        let names = ["D2", "D3", "IC2.b", "R8", "R9", "R5", "R6", "R7"];
        let fine = 1e-8;
        let mut glitch = Vec::new();
        for i in CoreMap::currents() {
            let e = map.at(i);
            let s = i / e.capacitance;
            let shape = map.shape_at(i);
            let top = map.end + s * e.event;
            let jump = top - e.threshold;
            let keep = (self.vc, self.vb);
            self.vb = 0.0;
            self.start_between(e.threshold, top);
            let vc = self.vc;
            let u = |tau: f64| {
                let f = ((tau + SHAPE_PRE) / (SHAPE_PRE + SHAPE_POST) * (SHAPE - 1) as f64)
                    .clamp(0.0, (SHAPE - 1) as f64);
                let j = (f as usize).min(SHAPE - 2);
                shape[j] + (f - j as f64) * (shape[j + 1] - shape[j])
            };
            let mut net = Net::of_parts(Section::Vco1, &subset(&parts, &names))?;
            let saw0 = self.follow(e.threshold + s * SHAPE_PRE, vc) - vc;
            net.fix("vco1_saw", saw0)?;
            let ks = net.index("vco1_saw").ok_or("saw")?;
            let kt = net.index("vco1_triangle").ok_or("triangle")?;
            let mut rt = RtNet::new(net, 1.0 / fine)?;
            let steps = ((SHAPE_PRE + 8e-6) / fine) as usize;
            let mut area = 0.0;
            for n in 1..=steps {
                let tau = -SHAPE_PRE + n as f64 * fine;
                let real = e.threshold - s * tau + u(tau);
                let ideal = e.threshold - s * tau + if tau >= 0.0 { jump } else { 0.0 };
                let saw_real = self.follow(real, vc) - vc;
                let saw_ideal = self.follow(ideal, vc) - vc;
                rt.set(ks, saw_real);
                if !rt.step() {
                    return Err("the triangle's reset solve failed".into());
                }
                area += (rt.v(kt) - self.triangle_at(saw_ideal)) * fine;
            }
            (self.vc, self.vb) = keep;
            if !area.is_finite() {
                return Err("the triangle's glitch is not finite".into());
            }
            glitch.push(area);
        }
        let currents = CoreMap::currents();
        self.glitch_i0 = currents[0];
        self.glitch_step = libm::log(currents[1] / currents[0]);
        self.glitch = glitch;
        Ok(())
    }

    /// The triangle's glitch at current `i` (linear in ln(i) between the map's currents).
    fn glitch_at(&self, i: f64) -> f64 {
        let n = self.glitch.len();
        if n < 2 {
            return 0.0;
        }
        let x = ((i / self.glitch_i0).ln() / self.glitch_step).clamp(0.0, (n - 1) as f64);
        let k = (x as usize).min(n - 2);
        let f = x - k as f64;
        self.glitch[k] * (1.0 - f) + self.glitch[k + 1] * f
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

    /// The saw node's load current (leaving it) and its slope at saw voltage `v`: its own parts'
    /// table, and the mixer's load where it is set.
    #[inline]
    fn load_at(&self, v: f64) -> (f64, f64) {
        const STEP: f64 = (SAW_SPAN.1 - SAW_SPAN.0) / (POINTS - 1) as f64;
        const INV_STEP: f64 = (POINTS - 1) as f64 / (SAW_SPAN.1 - SAW_SPAN.0);
        let vc = v.clamp(SAW_SPAN.0, SAW_SPAN.1);
        let f = (vc - SAW_SPAN.0) * INV_STEP;
        let k = (f as usize).min(POINTS - 2);
        let d = self.load[k + 1] - self.load[k];
        let slope = d * INV_STEP;
        let table = self.load[k] + (vc - (SAW_SPAN.0 + k as f64 * STEP)) * slope;
        if self.saw_load == 0.0 {
            (table, slope)
        } else {
            (table + self.saw_load * v, slope + self.saw_load)
        }
    }

    #[inline]
    fn refresh_cached_loads(&mut self) {
        self.kink_load = self.load_at(self.kink);
        self.ref_load = self.load_at(self.reference);
    }

    /// The mixer's load on the saw node, a conductance to ground, S (its LEVEL pot through R4 for
    /// VCO 1, straight for VCO 2, when the mixer selects the saw: `Mixer::source_loads`; 0 when
    /// it does not). Applied from the next sample; allocates nothing.
    pub fn set_saw_load(&mut self, siemens: f64) {
        if siemens.is_finite() && siemens >= 0.0 && siemens != self.saw_load {
            self.saw_load = siemens;
            self.refresh_cached_loads();
        }
    }

    /// Updates VCO 1's PW reference in closed form without allocation (no-op on VCO 2).
    pub fn set_pw(&mut self, pulse_width: f64) -> Result<(), String> {
        if !pulse_width.is_finite() || !(0.0..=1.0).contains(&pulse_width) {
            return Err("invalid pulse_width".into());
        }
        if let Some(div) = self.pw_div {
            let next = div.threshold(pulse_width)?;
            if next != self.reference {
                self.reference = next;
                self.ref_load = self.load_at(self.reference);
            }
        }
        Ok(())
    }

    /// Switches VCO 2's comparator reference between open (`Pulse`/`Saw`) and grounded by
    /// `SW-4.reference` (`Square`/`Ring`), allocating nothing (no-op on VCO 1).
    pub fn set_vco2_square(&mut self, grounded: bool) {
        if let Some((open, gnd)) = self.vco2_refs {
            let next = if grounded { gnd } else { open };
            if next != self.reference {
                self.reference = next;
                self.ref_load = self.load_at(self.reference);
            }
        }
    }

    /// Watches the comparator's output (its pin, before its divider) for crossings of `levels`,
    /// V (NaN for none): [`Shapers::crossings`] lists each sample's.
    pub fn watch(&mut self, levels: [f64; 2]) {
        self.watch = levels;
    }

    /// Disables comparator crossing watching (zero overhead when RING is not selected).
    pub fn clear_watch(&mut self) {
        self.watch = [f64::NAN; 2];
        self.crossings = Crossings::default();
    }

    /// The last sample's crossings of the watched levels.
    pub fn crossings(&self) -> &Crossings {
        &self.crossings
    }

    /// The comparator's output pin now (undelayed: at the end of the last sample, on the
    /// crossings' time base), V.
    pub fn comparator_output(&self) -> f64 {
        self.x * self.k_out
    }

    /// Records a crossing of watched level `j` (in the node's units, mirrored when `sign` is -1)
    /// at `t` s into the sample.
    #[inline]
    fn crossed(&mut self, t: f64, j: usize, rising_node: bool, sign: f64) {
        let at = (t / self.h).clamp(0.0, 1.0);
        self.crossings.push(at, j, rising_node == (sign > 0.0));
    }

    /// The watched levels in the node's units (mirrored when `sign` is -1).
    #[inline]
    fn targets(&self, sign: f64) -> [f64; 2] {
        [
            sign * self.watch[0] / self.k_out,
            sign * self.watch[1] / self.k_out,
        ]
    }

    /// The triangle's slope against the saw at `v` (the table's local difference).
    fn triangle_slope(&self, v: f64) -> f64 {
        let e = 0.05;
        (self.triangle_at(v + e) - self.triangle_at(v - e)) / (2.0 * e)
    }

    #[inline]
    fn triangle_at(&self, v: f64) -> f64 {
        const INV_STEP: f64 = (POINTS - 1) as f64 / (SAW_SPAN.1 - SAW_SPAN.0);
        const MAX_F: f64 = (POINTS - 1) as f64 - 1e-9;
        let f = ((v - SAW_SPAN.0) * INV_STEP).clamp(0.0, MAX_F);
        let k = (f as usize).min(POINTS - 2);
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

    /// The per-sample follower: from the last solution moved by its slope, one or two Newton
    /// steps (a step under a microvolt leaves an error of about its square). Returns `(vb, i_saw)`
    /// so the caller avoids a redundant `load_at(vb - vc)` lookup.
    fn follow_tracked(&mut self, vr: f64, vc: f64) -> (f64, f64) {
        let mut vb = if self.last_vr.is_finite() && self.vb.is_finite() {
            self.vb + self.last_gain * (vr - self.last_vr)
        } else {
            self.follow(vr, vc)
        };
        let mut last_ls = 0.0;
        let mut last_dls = 0.0;
        let mut last_step = 0.0;
        for k in 0..CAP {
            let (ls, dls) = self.load_at(vb - vc);
            last_ls = ls;
            last_dls = dls;
            let l = vb * self.g_source + ls;
            let dl = self.g_source + dls;
            let (id, d_vb, d_vr) = self.drain(vr, vb, l, dl);
            let df = d_vb - dl;
            let step = -(id - l) / df;
            let clamped = step.clamp(-2.0, 2.0);
            vb += clamped;
            last_step = clamped;
            if step.abs() < 1e-6 {
                self.last_gain = -d_vr / df;
                break;
            }
            if k == CAP - 1 {
                self.newton_caps += 1;
            }
        }
        self.last_vr = vr;
        (vb, last_ls + last_dls * last_step)
    }

    /// Ramp voltage at which the saw is `saw`, given precomputed `ls = load_at(saw).0`.
    #[inline]
    fn inverse_vr_only(&self, saw: f64, ls: f64) -> (f64, f64, f64) {
        let vb = saw + self.vc;
        let l = vb * self.g_source + ls;
        let w = self.raw - self.rd * l - vb - self.rs * l;
        let u = (l / (self.beta * (1.0 + self.lambda * w))).max(0.0).sqrt();
        let vr = vb + self.rs * l + self.vto + u;
        (vr, vb, l)
    }

    /// Follower slope at `(vr, vb, l)` returned by [`Shapers::inverse_vr_only`] and `dls = load_at(saw).1`.
    #[inline]
    fn inverse_gain(&self, vr: f64, vb: f64, l: f64, dls: f64) -> f64 {
        let dl = self.g_source + dls;
        let (_, d_vb, d_vr) = self.drain(vr, vb, l, dl);
        if d_vb != dl { -d_vr / (d_vb - dl) } else { 1.0 }
    }

    /// The ramp voltage at which the saw is `saw`, and the follower's slope there.
    #[inline]
    fn inverse(&self, saw: f64) -> (f64, f64) {
        let (ls, dls) = self.load_at(saw);
        let (vr, vb, l) = self.inverse_vr_only(saw, ls);
        (vr, self.inverse_gain(vr, vb, l, dls))
    }

    #[inline(never)]
    fn handle_resets(&mut self, seg: &Segment, current: f64) {
        let h = self.h;
        let inv_h = self.inv_h;
        let has_tri = self.has_tri;
        let keep = self.vb;
        for k in 0..seg.count {
            let low = self.follow(seg.reset_from[k], self.vc) - self.vc;
            let high = self.follow(seg.top, self.vc) - self.vc;
            let (_, g_low) = self.inverse(low);
            let (_, g_high) = self.inverse(high);
            let frac = seg.resets[k];
            self.saw_steps.step(high - low, frac);
            let (before, after) = (-g_low * seg.slope, -g_high * seg.slope);
            self.saw_kinks.kink(after - before, frac);
            if has_tri {
                // The triangle's glitch: a pulse of its area, a quarter of a microsecond wide.
                let area = self.glitch_at(current);
                if area != 0.0 {
                    let w = 0.25e-6 * inv_h;
                    let (a, b) = if frac + w <= 1.0 {
                        (frac, frac + w)
                    } else {
                        (frac - w, frac)
                    };
                    let height = area / (w * h);
                    self.triangle_steps.step(height, a.max(0.0));
                    self.triangle_steps.step(-height, b.min(1.0));
                }
                self.triangle_steps
                    .step(self.triangle_at(high) - self.triangle_at(low), frac);
                self.triangle_kinks.kink(
                    self.triangle_slope(high) * after - self.triangle_slope(low) * before,
                    frac,
                );
            }
        }
        self.vb = keep;
    }

    #[inline(never)]
    fn handle_kink_crossings(&mut self, seg: &Segment, vr_kink: f64, vb_kink: f64, l_kink: f64) {
        let h = self.h;
        let inv_h = self.inv_h;
        let mut t = 0.0;
        let mut v = seg.v0;
        for k in 0..=seg.count {
            let end = if k < seg.count { seg.resets[k] * h } else { h };
            let v_end = v - seg.slope * (end - t);
            if v > vr_kink && v_end <= vr_kink {
                let g = self.inverse_gain(vr_kink, vb_kink, l_kink, self.kink_load.1);
                let at = t + (v - vr_kink) / seg.slope;
                let ds = -g * seg.slope;
                self.triangle_kinks
                    .kink((self.below - self.above) * ds, at * inv_h);
            }
            t = end;
            v = seg.top;
        }
    }

    /// One sample after the core's: its outputs aligned with the core's.
    pub fn tick(&mut self, core: &Core) -> Outputs {
        let seg = *core.segment();
        let h = self.h;
        let has_tri = self.has_tri;
        // Each reset: the saw's and triangle's jumps (steps), and their changes of slope there
        // (the follower's slope and the triangle's differ either side of the jump).
        if seg.count > 0 {
            self.handle_resets(&seg, core.current());
        }
        // The triangle's kink where the falling ideal saw crosses it.
        if has_tri {
            let (vr_kink, vb_kink, l_kink) = self.inverse_vr_only(self.kink, self.kink_load.0);
            if seg.count > 0 || (seg.v0 > vr_kink && seg.v0 - seg.slope * h <= vr_kink) {
                self.handle_kink_crossings(&seg, vr_kink, vb_kink, l_kink);
            }
        }
        // Everything at the ideal ramp's undelayed instant (the comparator's input needs the
        // coupling capacitor at that instant), delayed for the output with the corrections.
        let (vb, i) = self.follow_tracked(core.ramp(), self.vc);
        self.vb = vb;
        let vs = vb - self.vc;
        self.vc += self.h_over_c * i;
        let tri_now = if has_tri {
            self.triangle_at(vs)
        } else {
            f64::NAN
        };
        let at = self.at.min(Blep::LATENCY);
        self.late[at] = [vb, vs, tri_now];
        let pulse = self.comparator_lazy(&seg, || core.shape_now());
        let [b, s, t] = self.late[self.at.min(Blep::LATENCY)];
        let triangle = if has_tri {
            t + self.triangle_steps.take() + self.triangle_kinks.take()
        } else {
            f64::NAN
        };
        Outputs {
            buffer: b,
            saw: s + self.saw_steps.take() + self.saw_kinks.take(),
            triangle,
            pulse,
        }
    }

    #[inline(never)]
    fn comparator_active_fast(
        &mut self,
        seg: &Segment,
        vr_switch: f64,
        vb_sw: f64,
        l_sw: f64,
    ) -> f64 {
        let h = self.h;
        let inv_h = self.inv_h;
        let gain = self.inverse_gain(vr_switch, vb_sw, l_sw, self.ref_load.1);
        let d0 = gain * (vr_switch - seg.v0);
        let q = gain * seg.slope;
        let (x1, _) = self.run_signed(self.x, d0, q, 0.0, h);
        for side in 0..2 {
            let (w, m1, m2) = self.curve[side];
            if w != 0.0 {
                let mean = m1 / w;
                let spread = (m2 / w - mean * mean).max(0.0).sqrt();
                for at in [mean - spread, mean + spread] {
                    self.pulse_kinks.kink(0.5 * w, (at * inv_h).clamp(0.0, 1.0));
                }
            }
        }
        self.curve = [(0.0, 0.0, 0.0); 2];
        self.x = x1;
        let at = self.at.min(Blep::LATENCY);
        self.delay[at] = x1;
        let next = if at >= Blep::LATENCY { 0 } else { at + 1 };
        self.at = next;
        (self.delay[next] + self.pulse_kinks.take()) * self.k_out_pulse
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn comparator_slow(
        &mut self,
        seg: &Segment,
        vr_switch: f64,
        vb_sw: f64,
        l_sw: f64,
        resets: &[f64; 6],
        n: usize,
        shape: [f64; SHAPE],
    ) -> f64 {
        let h = self.h;
        let inv_h = self.inv_h;
        let (lo, hi) = (self.x_lo, self.x_hi);
        let gain = self.inverse_gain(vr_switch, vb_sw, l_sw, self.ref_load.1);
        let outwards = |v: f64| {
            let d = gain * (vr_switch - v);
            (self.x >= hi && d > 0.0) || (self.x <= lo && d < 0.0)
        };

        let window = &resets[..n];
        // The ramp at `t` in the sample.
        let ramp = |t: f64| -> f64 {
            for &tr in window {
                let tau = t - tr;
                if (-SHAPE_PRE..=SHAPE_POST).contains(&tau) {
                    let f = (tau + SHAPE_PRE) / (SHAPE_PRE + SHAPE_POST) * (SHAPE - 1) as f64;
                    let j = (f as usize).min(SHAPE - 2);
                    let u = shape[j] + (f - j as f64) * (shape[j + 1] - shape[j]);
                    return seg.threshold - seg.slope * tau + u;
                }
            }
            ideal(seg, h, t)
        };
        // Breakpoints: the sample's ends, each window's grid and ends, each ideal jump.
        let mut cuts = [0.0f64; 160];
        let mut m = 1;
        let mut push = |x: f64| {
            if x > 0.0 && x < h && m < cuts.len() - 1 {
                cuts[m] = x;
                m += 1;
            }
        };
        for &tr in window {
            for j in 0..SHAPE {
                push(tr - SHAPE_PRE + (SHAPE_PRE + SHAPE_POST) * j as f64 / (SHAPE - 1) as f64);
            }
        }
        for k in 0..seg.count {
            push(seg.resets[k] * h);
        }
        cuts[m] = h;
        m += 1;
        let cuts = &mut cuts[..m];
        cuts.sort_unstable_by(f64::total_cmp);
        // Clamped and pushed outwards at every cut (and so between them, the input being a line
        // between cuts): nothing moves this sample.
        if outwards(ramp(0.0))
            && cuts
                .iter()
                .skip(1)
                .all(|&c| outwards(ramp(c - 1e-15 * h)) && outwards(ramp(c)))
        {
            self.since_reset = if seg.count > 0 {
                h - seg.resets[seg.count - 1] * h
            } else {
                self.since_reset + h
            };
            let at = self.at.min(Blep::LATENCY);
            self.delay[at] = self.x;
            let next = if at >= Blep::LATENCY { 0 } else { at + 1 };
            self.at = next;
            return (self.delay[next] + self.pulse_kinks.take()) * self.k_out_pulse;
        }
        let mut x = self.x;
        let mut prev = cuts[0];
        let mut v_prev = ramp(0.0);
        for &c in cuts.iter().skip(1) {
            if c <= prev {
                continue;
            }
            // Just before the cut (an ideal jump outside a window is a discontinuity).
            let v_end = ramp(c - 1e-15 * h);
            let d0 = gain * (vr_switch - v_prev);
            let q = -gain * (v_end - v_prev) / (c - prev);
            let (x1, _) = self.run_signed(x, d0, q, prev, c - prev);
            x = x1;
            let v_next = ramp(c);
            if (v_next - v_end).abs() > 1e-6 {
                // A jump in the input: a hard change of the node's slope.
                let d_old = gain * (vr_switch - v_end);
                let d_new = gain * (vr_switch - v_next);
                let change = self.slope_of(x, d_new, 1.0) - self.slope_of(x, d_old, 1.0);
                if change != 0.0 {
                    self.pulse_kinks.kink(change, c * inv_h);
                }
            }
            prev = c;
            v_prev = v_next;
        }
        self.since_reset = if seg.count > 0 {
            h - seg.resets[seg.count - 1] * h
        } else {
            self.since_reset + h
        };
        // This sample's curvature, each sign as two kinks at its centroid less and more its
        // spread (keeping its first three moments).
        for side in 0..2 {
            let (w, m1, m2) = self.curve[side];
            if w != 0.0 {
                let mean = m1 / w;
                let spread = (m2 / w - mean * mean).max(0.0).sqrt();
                for at in [mean - spread, mean + spread] {
                    self.pulse_kinks.kink(0.5 * w, (at * inv_h).clamp(0.0, 1.0));
                }
            }
        }
        self.curve = [(0.0, 0.0, 0.0); 2];
        self.x = x;
        let at = self.at.min(Blep::LATENCY);
        self.delay[at] = x;
        let next = if at >= Blep::LATENCY { 0 } else { at + 1 };
        self.at = next;
        (self.delay[next] + self.pulse_kinks.take()) * self.k_out_pulse
    }

    /// The comparator over one sample; returns its output delayed.
    #[cfg(test)]
    fn comparator(&mut self, seg: &Segment, shape: &[f64; SHAPE]) -> f64 {
        self.comparator_lazy(seg, || *shape)
    }

    /// The comparator over one sample; returns its output delayed. Its input follows the ideal
    /// ramp, and through each reset (from `SHAPE_PRE` before the ideal jump to `SHAPE_POST` after
    /// it) the real ramp: the falling line plus the reset's recorded rise. A reset due within
    /// `SHAPE_PRE` after the sample is predicted at the present slope.
    #[inline]
    fn comparator_lazy(&mut self, seg: &Segment, get_shape: impl FnOnce() -> [f64; SHAPE]) -> f64 {
        self.crossings.count = 0;
        let (vr_switch, vb_sw, l_sw) = self.inverse_vr_only(self.reference, self.ref_load.0);
        let h = self.h;
        // Resets whose windows touch this sample, as times from the sample's start.
        let mut resets = [f64::NAN; 6];
        let mut n = 0;
        if self.since_reset.is_finite() && self.since_reset < SHAPE_POST {
            resets[n] = -self.since_reset;
            n += 1;
        }
        for k in 0..seg.count {
            resets[n] = seg.resets[k] * h;
            n += 1;
        }
        let v_end = if seg.count == 0 {
            seg.v0 - seg.slope * h
        } else {
            ideal(seg, h, h)
        };
        if seg.slope > 0.0 && v_end - seg.threshold < SHAPE_PRE * seg.slope && n < resets.len() {
            resets[n] = h + (v_end - seg.threshold) / seg.slope;
            n += 1;
        }
        // Fast path (>95% of all samples): no reset and no reset window touches this sample, so
        // the ramp is a single straight line from `seg.v0` to `v_end` across `[0, h]`.
        // Follower gain is strictly positive, so `outwards(v)` depends only on `vr_switch - v`.
        if n == 0 && seg.count == 0 {
            self.since_reset += h;
            let clamped_out = (self.x >= self.x_hi && vr_switch > seg.v0 && vr_switch > v_end)
                || (self.x <= self.x_lo && vr_switch < seg.v0 && vr_switch < v_end);
            if clamped_out {
                let at = self.at.min(Blep::LATENCY);
                self.delay[at] = self.x;
                let next = if at >= Blep::LATENCY { 0 } else { at + 1 };
                self.at = next;
                return (self.delay[next] + self.pulse_kinks.take()) * self.k_out_pulse;
            }
            return self.comparator_active_fast(seg, vr_switch, vb_sw, l_sw);
        }

        let shape = get_shape();
        self.comparator_slow(seg, vr_switch, vb_sw, l_sw, &resets, n, shape)
    }

    /// The node's slope at `x` with input `d` (zero while it is clamped and pushed outwards);
    /// `sign` -1 for the mirrored node.
    #[inline]
    fn slope_of(&self, x: f64, d: f64, sign: f64) -> f64 {
        let (lo, hi) = self.clamps(sign);
        if (x >= hi && d >= 0.0) || (x <= lo && d <= 0.0) {
            0.0
        } else {
            self.a * fast_tanh(self.b * d)
        }
    }

    fn clamps(&self, sign: f64) -> (f64, f64) {
        if sign > 0.0 {
            (self.x_lo, self.x_hi)
        } else {
            (-self.x_hi, -self.x_lo)
        }
    }

    /// As [`Shapers::run`] for either sign of `q` (a falling input mirrors the node).
    fn run_signed(&mut self, x: f64, d0: f64, q: f64, t0: f64, len: f64) -> (f64, f64) {
        if q >= 0.0 {
            self.run(x, d0, q, t0, len, 1.0)
        } else {
            let (x1, s1) = self.run(-x, -d0, -q, t0, len, -1.0);
            (-x1, -s1)
        }
    }

    /// The node (mirrored when `sign` is -1) from `x` over `len` from `t0` (s into the sample)
    /// with `vd = d0 + q tau`, `q >= 0`; its changes of slope added as band-limited kinks (in the
    /// unmirrored node). Returns its end and its slope there.
    fn run(&mut self, mut x: f64, d0: f64, q: f64, t0: f64, len: f64, sign: f64) -> (f64, f64) {
        let (a, b, inv_b, inv_h) = (self.a, self.b, self.inv_b, self.inv_h);
        let (lo, hi) = self.clamps(sign);
        if len <= 0.0 {
            return (x, self.slope_of(x, d0, sign));
        }
        if q <= 0.0 {
            // A still input: a constant slope until a clamp.
            let s = self.slope_of(x, d0, sign);
            if s == 0.0 {
                return (x, 0.0);
            }
            let target = if s > 0.0 { hi } else { lo };
            let tc = (target - x) / s;
            let end = tc.min(len);
            for (j, level) in self.targets(sign).into_iter().enumerate() {
                let tl = (level - x) / s;
                if tl > 0.0 && tl <= end {
                    self.crossed(t0 + tl, j, s > 0.0, sign);
                }
            }
            if tc < len {
                self.pulse_kinks.kink(-sign * s, (t0 + tc) * inv_h);
                return (target, 0.0);
            }
            return (x + s * len, s);
        }
        let d = |tau: f64| d0 + q * tau;
        let inv_q = 1.0 / q;
        let tz_zero = -d0 * inv_q;
        let inv_k = (b * q) / a;
        let k = 1.0 / inv_k;
        let watching = self.watch[0].is_finite() || self.watch[1].is_finite();
        let mut tau = 0.0;
        let mut released = false;
        for _ in 0..6 {
            if tau >= len {
                break;
            }
            let ds = d(tau);
            // At the instant of release the input stage gives nothing yet; the node is free.
            // `b > 0`, so `tanh(b * ds)` has the exact sign of `ds`.
            let clamped = !released && ((x >= hi && ds >= 0.0) || (x <= lo && ds <= 0.0));
            released = false;
            if clamped {
                if tz_zero <= tau || tz_zero >= len {
                    return (x, 0.0);
                }
                tau = tz_zero;
                released = true;
                continue;
            }
            let l_ds = lncosh(b * ds);
            let hit = |target: f64, s: f64| -> Option<f64> {
                let l = l_ds + (target - x) * inv_k;
                if l < 0.0 {
                    return None;
                }
                let z = acosh_exp(l) * inv_b;
                let tc = (s * z - d0) * inv_q;
                (tc > tau && tc <= len).then_some(tc)
            };
            let down = if ds < 0.0 {
                let tz = tz_zero.min(len);
                hit(lo, -1.0).filter(|&tc| tc <= tz)
            } else {
                None
            };
            let (stop, target) = match down {
                Some(tc) => (tc, Some(lo)),
                None => match hit(hi, 1.0) {
                    Some(tc) => (tc, Some(hi)),
                    None => (len, None),
                },
            };
            let end_x = match target {
                Some(level) => level,
                None => (x + k * (lncosh(b * d(stop)) - l_ds)).clamp(lo, hi),
            };
            // The watched levels crossed in this piece: the same closed form, either side of
            // the input's zero (the node falls while it is negative, rises after), solved only for
            // a level within the piece's span (its ends and, where the input crosses zero in
            // it, its turning point).
            if watching {
                let turn = if tz_zero > tau && tz_zero < stop {
                    x - k * l_ds
                } else {
                    x
                };
                let span_lo = x.min(end_x).min(turn);
                let span_hi = x.max(end_x).max(turn);
                for (j, level) in self.targets(sign).into_iter().enumerate() {
                    if !(level >= span_lo && level <= span_hi) {
                        continue;
                    }
                    let l = l_ds + (level - x) * inv_k;
                    if l < 0.0 {
                        continue;
                    }
                    let z = acosh_exp(l) * inv_b;
                    for s in [-1.0, 1.0] {
                        let tc = (s * z - d0) * inv_q;
                        if tc > tau && tc <= stop {
                            self.crossed(t0 + tc, j, s > 0.0, sign);
                        }
                    }
                }
            }
            self.soft(d0, q, tau, stop, t0, sign);
            x = end_x;
            if target.is_some() {
                self.pulse_kinks
                    .kink(-sign * a * fast_tanh(b * d(stop)), (t0 + stop) * inv_h);
            }
            tau = stop;
        }
        (x, self.slope_of(x, d(len), sign))
    }

    /// The curvature of the free node between `ta` and `tb` where the input stage is within four
    /// of its linear widths, on a sixteenth-of-a-sample grid (in the unmirrored node), gathered
    /// into the sample's two kinks; none when it is wider than eight samples (band-limited
    /// already).
    fn soft(&mut self, d0: f64, q: f64, ta: f64, tb: f64, t0: f64, sign: f64) {
        let (a, b, h) = (self.a, self.b, self.h);
        let edge = 4.0 * self.inv_b;
        let inv_q = 1.0 / q;
        let lo = ((-edge - d0) * inv_q).max(ta);
        let hi = ((edge - d0) * inv_q).min(tb);
        if hi <= lo || hi - lo > 8.0 * h {
            return;
        }
        // On a fixed grid of sixteenths of the sample (so a split piece places the same kinks),
        // each cell's change of slope at the middle of its part within [lo, hi].
        let cell = h * (1.0 / 16.0);
        let inv_cell = 16.0 * self.inv_h;
        let mut c = ((t0 + lo) * inv_cell).floor() * cell - t0;
        let mut prev = (b * (d0 + q * lo)).tanh();
        let mut from = lo;
        for _ in 0..200 {
            if from >= hi {
                break;
            }
            let to = (c + cell).min(hi);
            if to > from {
                let next = (b * (d0 + q * to)).tanh();
                let w = sign * a * (next - prev);
                let at = t0 + 0.5 * (from + to);
                let side = usize::from(w < 0.0);
                self.curve[side].0 += w;
                self.curve[side].1 += w * at;
                self.curve[side].2 += w * at * at;
                prev = next;
                from = to;
            }
            c += cell;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// VCO 1's comparator reference is `pw::reference`'s threshold on both hardware references'
    /// calibrations, at PW 0, 0.5 and 0.9: on 2026-11-23 VCO 1's divider is the PWM IN normal
    /// (R10 402 kohm, the jack's contact), so VR9's top sits near 2.77 V, not 3.49 V.
    #[test]
    fn the_pw_reference_is_the_builds() {
        for cal in [
            Calibration::REFERENCE_2026_11_06,
            Calibration::REFERENCE_2026_11_23,
        ] {
            for pw_fraction in [0.0, 0.5, 0.9] {
                let panel = Panel {
                    pulse_width: pw_fraction,
                    ..Panel::default()
                };
                let sh = Shapers::new(Section::Vco1, &panel, &cal, 48_000.0).expect("shapers");
                let want = pw::reference(&cal, &panel).expect("reference");
                let (got, ..) = sh.comparator_levels();
                let off = (got - want.threshold).abs();
                eprintln!(
                    "R10 {}: PW {pw_fraction}: shapers {got:.9} V, pw::reference {:.9} V (top {:.6} V), {off:.2e} V",
                    cal.build.pwm_in.r10_ohms(),
                    want.threshold,
                    want.top
                );
                assert!(got.is_finite() && off < 1e-9, "{off} V");
            }
        }
    }

    /// A slow sweep through the switching point: the node runs from one clamp to the other,
    /// finite throughout.
    #[test]
    fn comparator_crosses_a_slow_sweep() {
        let mut sh = Shapers::new(
            Section::Vco2,
            &Panel::default(),
            &Calibration::REFERENCE_2026_11_06,
            48_000.0,
        )
        .expect("shapers");
        let (h, q) = (sh.h, 380.0);
        let mut x = sh.x_lo;
        let mut d = -0.02;
        for _ in 0..12 {
            let (x1, _) = sh.run(x, d, q, 0.0, h, 1.0);
            assert!(x1.is_finite() && x1 >= x - 1e-9);
            x = x1;
            d += q * h;
        }
        assert_eq!(x, sh.x_hi);
    }

    /// A synthetic sawtooth's comparator output per period at 48 kHz and at 16 times that rate
    /// (nearly the continuous output): `(areas at 48 kHz, areas at 768 kHz)`.
    fn sawtooth_areas(shape: &[f64; SHAPE]) -> (Vec<f64>, Vec<f64>) {
        let mut out = (Vec::new(), Vec::new());
        for (over, areas) in [(1usize, &mut out.0), (16, &mut out.1)] {
            let rate = 48_000.0 * over as f64;
            let mut sh = Shapers::new(
                Section::Vco2,
                &Panel::default(),
                &Calibration::REFERENCE_2026_11_06,
                rate,
            )
            .expect("shapers");
            sh.vc = 9.2;
            let h = sh.h;
            let period = 45.9 / 48_000.0;
            let (top, threshold) = (13.35, 7.5);
            let slope = (top - threshold) / period;
            let mut v = top;
            let (mut area, mut since) = (0.0, 0.0);
            let n = (200.0 * period / h) as usize;
            for _ in 0..n {
                let mut seg = Segment {
                    v0: v,
                    slope,
                    threshold,
                    top,
                    ..Segment::default()
                };
                let mut left = h;
                while v - slope * left <= threshold {
                    let to = (v - threshold) / slope;
                    seg.resets[seg.count] = (h - left + to) / h;
                    seg.count += 1;
                    left -= to;
                    v = top;
                }
                v -= slope * left;
                area += sh.comparator(&seg, shape) * h;
                since += h;
                if since >= period {
                    since -= period;
                    areas.push(area);
                    area = 0.0;
                }
            }
        }
        out
    }

    /// With the reset as a recorded rise and the resets at every phase of the sample: the pulse's
    /// mean over many periods at 48 kHz is the nearly continuous output's (a sample-period window
    /// holds 45 or 46 samples and cuts the corrections' tails, so single periods vary).
    #[test]
    fn the_band_limited_pulse_keeps_its_mean() {
        let mut shape = [0.0; SHAPE];
        for (j, u) in shape.iter_mut().enumerate() {
            let tau = -SHAPE_PRE + (SHAPE_PRE + SHAPE_POST) * j as f64 / (SHAPE - 1) as f64;
            *u = 5.85 * ((tau + 0.25e-6) / 1.25e-6).clamp(0.0, 1.0);
        }
        let (a, b) = sawtooth_areas(&shape);
        let range = |v: &[f64]| {
            let v = &v[10..v.len() - 2];
            let (lo, hi) = v
                .iter()
                .fold((f64::MAX, f64::MIN), |(l, u), &x| (l.min(x), u.max(x)));
            (lo, hi, v.iter().sum::<f64>() / v.len() as f64)
        };
        let (ra, rb) = (range(&a), range(&b));
        eprintln!("48 kHz {ra:?}; 768 kHz {rb:?}");
        assert!((ra.2 - rb.2).abs() < 1e-3 * rb.2.abs(), "48 kHz mean off");
    }

    /// Splitting a piece in two changes neither the node's end nor its corrections.
    #[test]
    fn a_split_piece_is_the_same_piece() {
        let base = Shapers::new(
            Section::Vco2,
            &Panel::default(),
            &Calibration::REFERENCE_2026_11_06,
            48_000.0,
        )
        .expect("shapers");
        let h = base.h;
        for (x0, d0, q) in [
            (base.x_lo, -0.01, 400.0),
            (base.x_lo, -0.01, 5000.0),
            (base.x_hi, 0.3, -2e5),
            (base.x_hi, 0.01, -5000.0),
            (0.0, -0.3, 5000.0),
        ] {
            let mut one = base.clone();
            let (x1, _) = one.run_signed(x0, d0, q, 0.0, h);
            let mut two = base.clone();
            let cut = 0.37 * h;
            let (xa, _) = two.run_signed(x0, d0, q, 0.0, cut);
            let (x2, _) = two.run_signed(xa, d0 + q * cut, q, cut, h - cut);
            let (c1, c2): (Vec<f64>, Vec<f64>) = (0..64)
                .map(|_| (one.pulse_kinks.take(), two.pulse_kinks.take()))
                .unzip();
            let dc = c1
                .iter()
                .zip(&c2)
                .map(|(a, b)| (a - b).abs())
                .fold(0.0, f64::max);
            eprintln!("x0 {x0} d0 {d0} q {q}: ends {x1} {x2}, corrections differ by {dc:e}");
            assert!(
                (x1 - x2).abs() < 1e-9 && dc < 1e-2,
                "split changes the piece"
            );
        }
    }

    /// With the mixer's saw load set, `load_at`'s slope and the follower's Newton derivative
    /// match central differences.
    #[test]
    fn saw_load_jacobian_matches_central_differences() {
        for cal in [
            Calibration::REFERENCE_2026_11_23,
            Calibration::REFERENCE_2026_11_06,
        ] {
            for section in [Section::Vco1, Section::Vco2] {
                let mut sh =
                    Shapers::new(section, &Panel::default(), &cal, 48_000.0).expect("shapers");
                sh.set_saw_load(6.6667e-6);
                let eps = 1e-6;
                let step = (SAW_SPAN.1 - SAW_SPAN.0) / (POINTS - 1) as f64;
                let vc = 0.0;
                for idx in [POINTS / 4, POINTS / 2, 3 * POINTS / 4] {
                    // Midpoint between table knots so piecewise-linear slope is smooth.
                    let vb = SAW_SPAN.0 + (idx as f64 + 0.5) * step;
                    let (_, dls) = sh.load_at(vb - vc);
                    let num_dls =
                        (sh.load_at(vb - vc + eps).0 - sh.load_at(vb - vc - eps).0) / (2.0 * eps);
                    assert!(
                        (dls - num_dls).abs() <= 1e-9 * dls.abs().max(1e-9),
                        "load_at slope {dls:e} vs {num_dls:e}"
                    );
                    let vr = vb + 1.5;
                    let f = |v: f64| {
                        let (ls, dls) = sh.load_at(v - vc);
                        let l = v * sh.g_source + ls;
                        let dl = sh.g_source + dls;
                        let (id, d_vb, _) = sh.drain(vr, v, l, dl);
                        (id - l, d_vb - dl)
                    };
                    let (_, df) = f(vb);
                    let num_df = (f(vb + eps).0 - f(vb - eps).0) / (2.0 * eps);
                    assert!(
                        (df - num_df).abs() <= 1e-7 * df.abs().max(1e-9),
                        "follower derivative {df:e} vs {num_df:e}"
                    );
                }
            }
        }
    }

    #[test]
    fn set_pw_matches_pw_reference_across_builds() {
        for cal in [
            crate::calibration::DEFAULT,
            Calibration::REFERENCE_2026_11_23,
        ] {
            let mut panel = Panel::default();
            let mut sh = Shapers::new(Section::Vco1, &panel, &cal, 48_000.0).unwrap();
            for pw_frac in [0.0, 0.1, 0.5, 0.8, 1.0] {
                panel.pulse_width = pw_frac;
                sh.set_pw(pw_frac).unwrap();
                let expected = pw::reference(&cal, &panel).unwrap().threshold;
                assert!(
                    (sh.reference - expected).abs() < 1e-9,
                    "pw={pw_frac}: got {} vs {}",
                    sh.reference,
                    expected
                );
            }
        }
    }
}
