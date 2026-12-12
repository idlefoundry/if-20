//! KLM-129, the external signal processor (service PDF page 6, `ms20_circuit::circuit::esp`), at
//! HI: one real-time model per drawn block. Every part value, track and device card is read from
//! the transcription's typed parts when the model is built, so a corrected value there moves it.
//!
//! - **SIGNAL LEVEL preamplifier and AMP OUT** (IC7.a, IC7.b): R51 and VR7's lower half into
//!   IC7.a's sum; R53 with C17, and VR7's upper half from the C16/C15 midpoint (T5), back from its
//!   output through C16; C15 and R50 into IC7.b (R49/R50, -22). One modified-nodal network of the
//!   three capacitors' trapezoidal companions. Each amplifier is a nullor while its output is
//!   inside the OA4558 card's rails; past a knee [`KNEE`] below each rail its output is held at
//!   the softly clamped value and its inverting input is solved as an ordinary node, so an
//!   overdriven SIGNAL LEVEL clips as the drawn feedback and coupling dictate. The four amplifier
//!   modes' inverses are formed when SIGNAL LEVEL moves. AMP OUT (J9) is R47/R46 of IC7.b.
//! - **Band pass** (VR6 LOW CUT, VR5 HIGH CUT): R55/R56 into IC6.a's unity Sallen-Key high-pass
//!   (C12, C10, R52 and R45 with two VR6 gangs), then IC6.b's and IC5.a's unity Sallen-Key
//!   low-passes (C8/C9 and C5/C7, R44/R42 and R43/R41 with four VR5 gangs); J17 is R39/R40.
//!   At 32 kHz and above, match the sampled poles of the three sections with the
//!   followers' finite gain and bandwidth to first order. At lower rates prewarp
//!   each ideal section. States carry through sweeps and the outputs clamp at the rails.
//! - **Envelope, trigger and indicators**: D4 and R48 charging C1 against R3 (a half-wave
//!   positive peak follower, as drawn), the diode's Shockley law with its series resistance
//!   solved in closed form (Wright omega) each sample; IC1.a's gain of 2 into R11/R35 (J29); TR5
//!   lighting the PEAK LED through R5/R6 and R7; IC1.b comparing the envelope with VR3's divider
//!   through R21, R19's hysteresis, the OA4558's slew between its rails, D1 into R9/R34 (J30,
//!   high at rest, ground when triggered) and the TRIG LED through R8.
//! - **Frequency-to-voltage converter**: IC2.a's zero-crossing comparator on IC5.a's output,
//!   R30/R29 hysteresis and the card's input bias through R33. Every edge of IC2.a, and of IC2.b
//!   after it, discharges C2 through C3/C4, D2/D3 and TR2 (held for the differentiator's
//!   conduction time); R16 and R23 recharge it, and IC2.c compares it with R17/R24/VR2/R25 on
//!   IC2.d's low reference. A comparator's output is the card's sink (vsat / isink when on), so
//!   for each output state the network is linear in C2's voltage: each pulse is a closed-form
//!   exponential timed to its sub-sample instant, and IC4's six inverters (0 to +15 V) deliver
//!   its exact area within each sample to IC3's unity Sallen-Key smoother (C11/C6, R37/R54 with
//!   VR6's other two gangs), then R36, VR4 CV ADJUST and R38 (J18). A cycle gives two pulses of
//!   fixed width, so CV OUT is proportional to frequency.
//!
//! Not modelled: the amplifiers' offsets and bias currents (except the zero-crossing
//! comparator's), IC3's null (VR1), slew outside IC1.b, the comparators' delays; the jacks are
//! unloaded. Building reads the parts (it allocates); `set_panel` and `step` allocate nothing.

// The small dense solves index rows and columns as their equations read.
#![allow(clippy::needless_range_loop)]

use crate::calibration::Calibration;
use ms20_circuit::Panel;
use ms20_circuit::circuit::{self, esp};
use ms20_circuit::devices as dv;
use ms20_circuit::part::{Kind, POT_MIN, Part};

pub use ms20_circuit::circuit::esp::C5;

/// Boltzmann's constant over the electron's charge, V/K.
const K_OVER_Q: f64 = 8.617_333_262e-5;
/// The width of the amplifiers' soft knee below each clamp, V: linear to 0.5 V short of the
/// OA4558 card's rail (`vp - vsat_pos`), asymptotic to it.
pub const KNEE: f64 = 0.5;

/// The processor's outputs for one sample: the jacks' voltages (unloaded) and the indicators.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct EspOutput {
    /// J9 AMP OUT, V: IC7.b's output through R47/R46.
    pub amp_out: f64,
    /// J17 band-pass OUT, V: IC5.a's output through R39/R40.
    pub bpf_out: f64,
    /// J29 ENV OUT, V: IC1.a's output through R11/R35.
    pub env_out: f64,
    /// J30 TRIG OUT, V: about +5 V at rest, ground while triggered.
    pub trig_out: f64,
    /// J18 F-V CV OUT, V: IC3's output through R36, VR4 and R38.
    pub cv_out: f64,
    /// The PEAK LED's current as a fraction of TR5's saturated current, 0 to 1.
    pub peak_led: f64,
    /// The TRIG LED's current as a fraction of its current with IC1.b at its low rail, 0 to 1.
    pub trig_led: f64,
}

/// Internal node voltages after the last sample, V (diagnostics and tests).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct EspNodes {
    /// IC7.a's output (`first`).
    pub first: f64,
    /// IC7.b's output (`amplifier`).
    pub amplifier: f64,
    /// The band-pass input actually used (the amplifier, or `step_with_bpf_in`'s source).
    pub bpf_in: f64,
    /// IC6.a's, IC6.b's and IC5.a's outputs.
    pub hp_out: f64,
    pub lp_one: f64,
    pub lp_two: f64,
    /// C1 (`peak`) and IC1.a's output (`envelope_raw`).
    pub peak: f64,
    pub envelope_raw: f64,
    /// IC1.b's output (`trigger_drive`).
    pub trigger_drive: f64,
    /// IC2.a's output (`zero_out`).
    pub zero_out: f64,
    /// C2 (`fv_storage`) at the end of the sample.
    pub fv_storage: f64,
    /// IC4's output averaged over the sample (`logic_12`).
    pub logic: f64,
    /// IC3's output (`cv_drive`).
    pub cv_drive: f64,
}

fn find<'a>(parts: &'a [Part], name: &str) -> Result<&'a Part, String> {
    parts
        .iter()
        .find(|p| p.refdes == name)
        .ok_or_else(|| format!("ESP part {name} is missing"))
}

fn ohms(parts: &[Part], name: &str) -> Result<f64, String> {
    match find(parts, name)?.kind {
        Kind::R(v) => Ok(v),
        _ => Err(format!("ESP part {name} is not a resistor")),
    }
}

fn farads(parts: &[Part], name: &str) -> Result<f64, String> {
    match find(parts, name)?.kind {
        Kind::C(v) | Kind::Ce(v) => Ok(v),
        _ => Err(format!("ESP part {name} is not a capacitor")),
    }
}

/// A pot's, trimmer's or variable track's total resistance.
fn track(parts: &[Part], name: &str) -> Result<f64, String> {
    match find(parts, name)?.kind {
        Kind::Pot { r, .. } | Kind::Trim { r, .. } | Kind::Rheostat { r, .. } => Ok(r),
        _ => Err(format!("ESP part {name} is not a track")),
    }
}

/// A variable track's resistance at the position the parts were built with (a trim's).
fn rheostat_setting(parts: &[Part], name: &str) -> Result<f64, String> {
    match find(parts, name)?.kind {
        Kind::Rheostat { r, pos, .. } => Ok(rheo(r, pos)),
        _ => Err(format!("ESP part {name} is not a variable track")),
    }
}

fn opamp(parts: &[Part], name: &str) -> Result<&'static dv::OpAmp, String> {
    match find(parts, name)?.kind {
        Kind::OpAmp(model) => dv::OPAMPS
            .iter()
            .copied()
            .find(|o| o.name == model)
            .ok_or_else(|| format!("no op-amp card {model}")),
        _ => Err(format!("ESP part {name} is not an op-amp")),
    }
}

fn comparator(parts: &[Part], name: &str) -> Result<&'static dv::Comparator, String> {
    match find(parts, name)?.kind {
        Kind::Comparator(model) => dv::COMPARATORS
            .iter()
            .copied()
            .find(|c| c.name == model)
            .ok_or_else(|| format!("no comparator card {model}")),
        _ => Err(format!("ESP part {name} is not a comparator")),
    }
}

fn diode(parts: &[Part], name: &str) -> Result<&'static dv::Diode, String> {
    match find(parts, name)?.kind {
        Kind::D(model) => dv::DIODES
            .iter()
            .copied()
            .find(|d| d.name == model)
            .ok_or_else(|| format!("no diode card {model}")),
        _ => Err(format!("ESP part {name} is not a diode")),
    }
}

fn bjt(parts: &[Part], name: &str) -> Result<&'static dv::Bjt, String> {
    match find(parts, name)?.kind {
        Kind::Q(model) => dv::BJTS
            .iter()
            .copied()
            .find(|q| q.name == model)
            .ok_or_else(|| format!("no transistor card {model}")),
        _ => Err(format!("ESP part {name} is not a transistor")),
    }
}

fn subcircuit(parts: &[Part], name: &str) -> Result<&'static str, String> {
    match find(parts, name)?.kind {
        Kind::Subcircuit { model, .. } => Ok(model),
        _ => Err(format!("ESP part {name} is not a subcircuit")),
    }
}

fn rail(name: &str) -> Result<f64, String> {
    circuit::RAILS
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, v)| *v)
        .ok_or_else(|| format!("no rail {name}"))
}

/// A two-terminal track at an electrical fraction (the netlist's end-stop floor).
fn rheo(r: f64, fraction: f64) -> f64 {
    (r * fraction).max(POT_MIN)
}

/// A pot's wiper-to-terminal-1 half at an electrical fraction (the netlist's `pot_halves`).
fn lower_half(r: f64, pos: f64) -> f64 {
    (r * pos).clamp(POT_MIN, r - POT_MIN)
}

fn positive(x: f64) -> bool {
    x.is_finite() && x > 0.0
}

/// An amplifier's output: linear to [`KNEE`] short of each clamp, then asymptotic to it.
fn clamp_soft(x: f64, lo: f64, hi: f64) -> f64 {
    let top = hi - KNEE;
    let bottom = lo + KNEE;
    if x > top {
        top + KNEE * ((x - top) / KNEE).tanh()
    } else if x < bottom {
        bottom + KNEE * ((x - bottom) / KNEE).tanh()
    } else {
        x
    }
}

/// Wright's omega, the `w` with `w + ln w = x` (W(e^x) without its overflow).
fn wright_omega(x: f64) -> f64 {
    let mut w = if x > 1.0 {
        x - x.ln()
    } else {
        let e = x.exp();
        e / (1.0 + e)
    };
    for _ in 0..4 {
        if w <= 0.0 {
            w = f64::MIN_POSITIVE;
        }
        w -= (w + w.ln() - x) * w / (1.0 + w);
    }
    w
}

/// Gauss-Jordan inverse with partial pivoting on a fixed array (no allocation).
fn invert<const N: usize>(mut a: [[f64; N]; N]) -> Option<[[f64; N]; N]> {
    let mut inv = [[0.0; N]; N];
    for i in 0..N {
        inv[i][i] = 1.0;
    }
    for col in 0..N {
        let mut pivot = col;
        let mut best = a[col][col].abs();
        for row in col + 1..N {
            if a[row][col].abs() > best {
                best = a[row][col].abs();
                pivot = row;
            }
        }
        if !positive(best) || best < 1e-300 {
            return None;
        }
        a.swap(col, pivot);
        inv.swap(col, pivot);
        let d = 1.0 / a[col][col];
        for j in 0..N {
            a[col][j] *= d;
            inv[col][j] *= d;
        }
        for row in 0..N {
            if row != col {
                let f = a[row][col];
                if f != 0.0 {
                    for j in 0..N {
                        a[row][j] -= f * a[col][j];
                        inv[row][j] -= f * inv[col][j];
                    }
                }
            }
        }
    }
    Some(inv)
}

/// A diode (Shockley, with its series resistance) in series with a resistor, driven by `v`.
#[derive(Debug, Clone, Copy)]
struct DiodeLoop {
    is: f64,
    nvt: f64,
    r: f64,
    /// ln(Is R / nVt), the Wright omega argument's offset.
    ln_a: f64,
}

impl DiodeLoop {
    fn new(d: &dv::Diode, vt: f64, r: f64) -> Self {
        let nvt = d.n * vt;
        let r = r + d.rs;
        Self {
            is: d.is,
            nvt,
            r,
            ln_a: (d.is * r / nvt).ln(),
        }
    }
    /// The loop's current, A: closed form (Wright omega) where the resistor's drop matters,
    /// the bare junction below six thermal voltages (under a microamp for these cards).
    fn current(&self, v: f64) -> f64 {
        if v < 6.0 * self.nvt {
            return self.is * ((v / self.nvt).exp() - 1.0);
        }
        let x = self.ln_a + (v + self.is * self.r) / self.nvt;
        self.nvt / self.r * wright_omega(x) - self.is
    }
    /// The junction's voltage at current `i` (its series resistance excluded).
    fn junction(&self, i: f64) -> f64 {
        self.nvt * (i / self.is + 1.0).ln()
    }
}

/// The drawn values, tracks and cards the model uses.
#[derive(Debug, Clone, Copy)]
struct Values {
    vp: f64,
    vn: f64,
    vt: f64,
    oa: &'static dv::OpAmp,
    // Preamplifier and AMP OUT.
    r51: f64,
    vr7: f64,
    r53: f64,
    c17: f64,
    c16: f64,
    c15: f64,
    r50: f64,
    r49: f64,
    r47: f64,
    r46: f64,
    // Low cut.
    r55: f64,
    r56: f64,
    c12: f64,
    c10: f64,
    r52: f64,
    r45: f64,
    vr6_hp_feedback: f64,
    vr6_hp_ground: f64,
    // High cut.
    r44: f64,
    r42: f64,
    c8: f64,
    c9: f64,
    r43: f64,
    r41: f64,
    c5: f64,
    c7: f64,
    vr5: [f64; 4],
    r39: f64,
    r40: f64,
    // Envelope, trigger and indicators.
    d4: &'static dv::Diode,
    d1: &'static dv::Diode,
    led_trigger: &'static dv::Diode,
    led_peak: &'static dv::Diode,
    tr5: &'static dv::Bjt,
    r48: f64,
    c1: f64,
    r3: f64,
    r4: f64,
    r2: f64,
    r11: f64,
    r35: f64,
    r20: f64,
    r1: f64,
    r21: f64,
    r19: f64,
    r9: f64,
    r34: f64,
    r8: f64,
    r7: f64,
    r5: f64,
    r6: f64,
    vr3: f64,
    // Frequency to voltage.
    cmp: &'static dv::Comparator,
    d2: &'static dv::Diode,
    tr2: &'static dv::Bjt,
    r33: f64,
    r30: f64,
    r29: f64,
    r28: f64,
    r31: f64,
    r13: f64,
    r15: f64,
    r12: f64,
    r14: f64,
    r10: f64,
    r16: f64,
    r23: f64,
    r17: f64,
    r24: f64,
    r25: f64,
    r26: f64,
    r27: f64,
    r32: f64,
    c3: f64,
    c4: f64,
    c2: f64,
    vr2: f64,
    logic_threshold: f64,
    // CV smoother and CV OUT.
    r37: f64,
    r54: f64,
    c11: f64,
    c6: f64,
    vr6_cv: [f64; 2],
    cv_amp: &'static dv::OpAmp,
    r36: f64,
    r38: f64,
    vr4: f64,
}

impl Values {
    fn read(parts: &[Part]) -> Result<Self, String> {
        let r = |n: &str| ohms(parts, n);
        let c = |n: &str| farads(parts, n);
        let t = |n: &str| track(parts, n);
        let oa = opamp(parts, "IC7.a")?;
        for id in ["IC7.b", "IC6.a", "IC6.b", "IC5.a", "IC1.a", "IC1.b"] {
            if opamp(parts, id)?.name != oa.name {
                return Err(format!("ESP {id} is not IC7.a's card"));
            }
        }
        let cmp = comparator(parts, "IC2.a")?;
        for id in ["IC2.b", "IC2.c", "IC2.d"] {
            if comparator(parts, id)?.name != cmp.name {
                return Err(format!("ESP {id} is not IC2.a's card"));
            }
        }
        let d2 = diode(parts, "D2")?;
        if diode(parts, "D3")?.name != d2.name {
            return Err("ESP D3 is not D2's card".into());
        }
        let vp = rail("vp")?;
        let vn = rail("vn")?;
        // IC4: six inverters of one CD4069 on +15 V and ground; the card's two devices share
        // their threshold and transconductance, so each switches at half its supply.
        let mut logic_threshold = 0.0;
        for id in ["IC4.a", "IC4.b", "IC4.c", "IC4.d", "IC4.e", "IC4.f"] {
            let model = subcircuit(parts, id)?;
            let cmos = dv::CMOS
                .iter()
                .copied()
                .find(|m| m.name == model)
                .ok_or_else(|| format!("no CMOS card {model}"))?;
            if cmos.kind != dv::CmosKind::Inverter {
                return Err(format!("ESP {id} is not an inverter"));
            }
            logic_threshold = 0.5 * vp;
        }
        let ic3 = subcircuit(parts, "IC3")?;
        let cv_amp = dv::NULL_PORTS
            .iter()
            .copied()
            .find(|m| m.name == ic3)
            .ok_or_else(|| format!("no null-port card {ic3}"))?
            .opamp;
        Ok(Self {
            vp,
            vn,
            vt: K_OVER_Q * (dv::TEMP_C + 273.15),
            oa,
            r51: r("R51")?,
            vr7: t("VR7")?,
            r53: r("R53")?,
            c17: c("C17")?,
            c16: c("C16")?,
            c15: c("C15")?,
            r50: r("R50")?,
            r49: r("R49")?,
            r47: r("R47")?,
            r46: r("R46")?,
            r55: r("R55")?,
            r56: r("R56")?,
            c12: c("C12")?,
            c10: c("C10")?,
            r52: r("R52")?,
            r45: r("R45")?,
            vr6_hp_feedback: t("VR6.hp_feedback")?,
            vr6_hp_ground: t("VR6.hp_ground")?,
            r44: r("R44")?,
            r42: r("R42")?,
            c8: c("C8")?,
            c9: c("C9")?,
            r43: r("R43")?,
            r41: r("R41")?,
            c5: c("C5")?,
            c7: c("C7")?,
            vr5: [
                t("VR5.one_first")?,
                t("VR5.one_second")?,
                t("VR5.two_first")?,
                t("VR5.two_second")?,
            ],
            r39: r("R39")?,
            r40: r("R40")?,
            d4: diode(parts, "D4")?,
            d1: diode(parts, "D1")?,
            led_trigger: diode(parts, "LED.trigger")?,
            led_peak: diode(parts, "LED.peak")?,
            tr5: bjt(parts, "TR5")?,
            r48: r("R48")?,
            c1: c("C1")?,
            r3: r("R3")?,
            r4: r("R4")?,
            r2: r("R2")?,
            r11: r("R11")?,
            r35: r("R35")?,
            r20: r("R20")?,
            r1: r("R1")?,
            r21: r("R21")?,
            r19: r("R19")?,
            r9: r("R9")?,
            r34: r("R34")?,
            r8: r("R8")?,
            r7: r("R7")?,
            r5: r("R5")?,
            r6: r("R6")?,
            vr3: t("VR3")?,
            cmp,
            d2,
            tr2: bjt(parts, "TR2")?,
            r33: r("R33")?,
            r30: r("R30")?,
            r29: r("R29")?,
            r28: r("R28")?,
            r31: r("R31")?,
            r13: r("R13")?,
            r15: r("R15")?,
            r12: r("R12")?,
            r14: r("R14")?,
            r10: r("R10")?,
            r16: r("R16")?,
            r23: r("R23")?,
            r17: r("R17")?,
            r24: r("R24")?,
            r25: r("R25")?,
            r26: r("R26")?,
            r27: r("R27")?,
            r32: r("R32")?,
            c3: c("C3")?,
            c4: c("C4")?,
            c2: c("C2")?,
            vr2: rheostat_setting(parts, "VR2")?,
            logic_threshold,
            r37: r("R37")?,
            r54: r("R54")?,
            c11: c("C11")?,
            c6: c("C6")?,
            vr6_cv: [t("VR6.cv_first")?, t("VR6.cv_second")?],
            cv_amp,
            r36: r("R36")?,
            r38: r("R38")?,
            vr4: t("VR4")?,
        })
    }
    fn rails(&self) -> (f64, f64) {
        (self.vn + self.oa.vsat_neg, self.vp - self.oa.vsat_pos)
    }
}

// The preamplifier network's unknowns: node voltages, then the amplifiers' output currents.
const P_SUM1: usize = 0;
const P_MID: usize = 1;
const P_FEED2: usize = 2;
const P_SUM2: usize = 3;
const P_FIRST: usize = 4;
const P_AMP: usize = 5;
const P_IA: usize = 6;
const P_IB: usize = 7;
const PN: usize = 8;

/// IC7.a and IC7.b with VR7, R51, R53, C17, C16, C15, R50 and R49.
#[derive(Debug, Clone, Copy)]
struct Preamp {
    /// Trapezoidal companions of C17 (first to sum1), C16 (mid to first), C15 (mid to feed2).
    gc: [f64; 3],
    gin: f64,
    /// Inverses for the modes: bit 0 IC7.a clamped, bit 1 IC7.b clamped.
    inv: [[[f64; PN]; PN]; 4],
    /// The capacitors' trapezoidal states (voltage plus half a step of its slope).
    s: [f64; 3],
    lo: f64,
    hi: f64,
    first: f64,
    amplifier: f64,
}

fn stamp(m: &mut [[f64; PN]; PN], a: usize, b: Option<usize>, g: f64) {
    m[a][a] += g;
    if let Some(b) = b {
        m[b][b] += g;
        m[a][b] -= g;
        m[b][a] -= g;
    }
}

impl Preamp {
    fn new(v: &Values, dt: f64) -> Self {
        let (lo, hi) = v.rails();
        Self {
            gc: [2.0 * v.c17 / dt, 2.0 * v.c16 / dt, 2.0 * v.c15 / dt],
            gin: 0.0,
            inv: [[[0.0; PN]; PN]; 4],
            s: [0.0; 3],
            lo,
            hi,
            first: 0.0,
            amplifier: 0.0,
        }
    }
    /// SIGNAL LEVEL at electrical fraction `gain`: VR7's wiper towards its upper end (`pos` is
    /// 1 - gain in the transcription).
    fn design(&mut self, v: &Values, gain: f64) -> Result<(), String> {
        let lower = lower_half(v.vr7, 1.0 - gain);
        let upper = v.vr7 - lower;
        self.gin = 1.0 / (v.r51 + lower);
        let mut base = [[0.0; PN]; PN];
        stamp(&mut base, P_SUM1, None, self.gin);
        stamp(&mut base, P_FIRST, Some(P_SUM1), 1.0 / v.r53 + self.gc[0]);
        stamp(&mut base, P_MID, Some(P_SUM1), 1.0 / upper);
        stamp(&mut base, P_MID, Some(P_FIRST), self.gc[1]);
        stamp(&mut base, P_MID, Some(P_FEED2), self.gc[2]);
        stamp(&mut base, P_FEED2, Some(P_SUM2), 1.0 / v.r50);
        stamp(&mut base, P_AMP, Some(P_SUM2), 1.0 / v.r49);
        base[P_FIRST][P_IA] = -1.0;
        base[P_AMP][P_IB] = -1.0;
        for mode in 0..4 {
            let mut m = base;
            if mode & 1 == 0 {
                m[P_IA][P_SUM1] = 1.0;
            } else {
                m[P_IA][P_FIRST] = 1.0;
            }
            if mode & 2 == 0 {
                m[P_IB][P_SUM2] = 1.0;
            } else {
                m[P_IB][P_AMP] = 1.0;
            }
            self.inv[mode] = invert(m).ok_or("ESP preamplifier network is singular")?;
        }
        Ok(())
    }
    fn solve(&self, mode: usize, input: f64, first: f64, amp: f64) -> [f64; 6] {
        let [g17, g16, g15] = self.gc;
        let [s17, s16, s15] = self.s;
        let mut rhs = [0.0; PN];
        rhs[P_SUM1] = self.gin * input - g17 * s17;
        rhs[P_MID] = g16 * s16 + g15 * s15;
        rhs[P_FEED2] = -g15 * s15;
        rhs[P_FIRST] = g17 * s17 - g16 * s16;
        rhs[P_IA] = first;
        rhs[P_IB] = amp;
        let inv = &self.inv[mode];
        let mut x = [0.0; 6];
        for r in 0..6 {
            let row = &inv[r];
            x[r] = row[P_SUM1] * rhs[P_SUM1]
                + row[P_MID] * rhs[P_MID]
                + row[P_FEED2] * rhs[P_FEED2]
                + row[P_FIRST] * rhs[P_FIRST]
                + row[P_IA] * rhs[P_IA]
                + row[P_IB] * rhs[P_IB];
        }
        x
    }
    fn outside(&self, x: f64) -> bool {
        x > self.hi - KNEE || x < self.lo + KNEE
    }
    fn step(&mut self, input: f64) -> f64 {
        let mut mode = 0;
        let mut first = 0.0;
        let mut amp = 0.0;
        let mut x = self.solve(0, input, 0.0, 0.0);
        if self.outside(x[P_FIRST]) {
            first = clamp_soft(x[P_FIRST], self.lo, self.hi);
            mode |= 1;
            x = self.solve(mode, input, first, amp);
        }
        if self.outside(x[P_AMP]) {
            amp = clamp_soft(x[P_AMP], self.lo, self.hi);
            mode |= 2;
            x = self.solve(mode, input, first, amp);
        }
        let v17 = x[P_FIRST] - x[P_SUM1];
        let v16 = x[P_MID] - x[P_FIRST];
        let v15 = x[P_MID] - x[P_FEED2];
        self.s = [
            2.0 * v17 - self.s[0],
            2.0 * v16 - self.s[1],
            2.0 * v15 - self.s[2],
        ];
        self.first = x[P_FIRST];
        self.amplifier = x[P_AMP];
        self.amplifier
    }
    fn reset(&mut self) {
        self.s = [0.0; 3];
        self.first = 0.0;
        self.amplifier = 0.0;
    }
}

/// A denominator 1 + d1 s + d2 s², mapped to two trapezoidal integrators. Match both
/// sampled poles, including a repeated real pole, without subtracting nearly equal roots.
struct PolePair {
    g: f64,
    k: f64,
    linear: f64,
    quadratic: f64,
}

impl PolePair {
    fn new(d1: f64, d2: f64, dt: f64) -> Self {
        // Continuous poles in samples are p = -a +/- sqrt(a² - b). Equating the
        // denominator to (1 - exp(p1) z^-1)(1 - exp(p2) z^-1) fixes g² and g k.
        let a = 0.5 * d1 * dt / d2;
        let b = dt * dt / d2;
        let delta = a * a - b;
        let u = a.cosh();
        let v = if delta >= 0.0 {
            delta.sqrt().cosh()
        } else {
            (-delta).sqrt().cos()
        };
        let g = ((u - v) / (u + v)).sqrt();
        let k = 2.0 * a.sinh() / ((u + v) * g);

        // First two coefficients of log(sinhc((x-p)/2)) summed over the pair,
        // x = s dt. Use the power sums of p so no complex arithmetic is needed.
        let s1 = -2.0 * a;
        let s2 = s1 * s1 - 2.0 * b;
        let s3 = s1 * s2 - b * s1;
        let s4 = s1 * s3 - b * s2;
        let s5 = s1 * s4 - b * s3;
        Self {
            g,
            k,
            linear: -s1 / 12.0 + s3 / 720.0 - s5 / 30240.0,
            quadratic: -s2 / 480.0 + s4 / 12096.0,
        }
    }

    /// The two integrators hold band-pass and low-pass state. Read a weighted sum
    /// of low, band and high, with high = input - k band - low.
    fn install(&self, section: &mut Section, omega: f64, low: f64, band: f64, high: f64) {
        let (g, k) = (self.g, self.k);
        let m = 1.0 / (1.0 + g * (k + g));
        section.m = [[m, -g * m], [g * m, 1.0 - g * g * m]];
        section.bk = [g, 0.0];
        section.c = [band - k * high, low - high];
        section.d = high;
        section.omega = omega;
    }
}

/// A two-integrator section with fixed-size state. The CV smoother and low sample
/// rates use the capacitor voltages with a single prewarp per section.
#[derive(Debug, Clone, Copy, Default)]
struct Section {
    /// (I - A / K)^-1.
    m: [[f64; 2]; 2],
    /// B / K.
    bk: [f64; 2],
    c: [f64; 2],
    d: f64,
    /// The integrators' states.
    s: [f64; 2],
    /// The natural frequency, rad/s.
    omega: f64,
}

impl Section {
    fn design(
        &mut self,
        a: [[f64; 2]; 2],
        b: [f64; 2],
        out: ([f64; 2], f64),
        high_pass: bool,
        dt: f64,
    ) -> Result<(), String> {
        let det = a[0][0] * a[1][1] - a[0][1] * a[1][0];
        let damping = -(a[0][0] + a[1][1]);
        if !positive(det) || !positive(damping) {
            return Err("ESP section is not a stable second-order network".into());
        }
        let omega = det.sqrt();
        // The section's -3 dB frequency over its natural one: (1 - x^2)^2 + (x / Q)^2 = 2 for
        // the low-pass, its reciprocal for the high-pass (a double zero at DC).
        let q = omega / damping;
        let span = 2.0 - 1.0 / (q * q);
        let x3 = (0.5 * (span + (span * span + 4.0).sqrt())).sqrt();
        let ratio = if high_pass { 1.0 / x3 } else { x3 };
        let warp = omega * ratio.sqrt();
        // K = warp / tan(warp dt / 2), held finite where a corner would near Nyquist.
        let half = (0.5 * warp * dt).min(1.4);
        let k = 2.0 / dt * (half / half.tan());
        let e = [
            [1.0 - a[0][0] / k, -a[0][1] / k],
            [-a[1][0] / k, 1.0 - a[1][1] / k],
        ];
        let de = e[0][0] * e[1][1] - e[0][1] * e[1][0];
        if !de.is_finite() || de == 0.0 {
            return Err("ESP section's step matrix is singular".into());
        }
        self.m = [[e[1][1] / de, -e[0][1] / de], [-e[1][0] / de, e[0][0] / de]];
        self.bk = [b[0] / k, b[1] / k];
        self.c = out.0;
        self.d = out.1;
        self.omega = omega;
        Ok(())
    }
    /// A unity Sallen-Key low-pass: input through `r1` to the middle, `r2` to the follower's
    /// plus input, `cf` from the middle to its output, `cg` from its plus input to ground.
    fn low_pass(&mut self, r1: f64, r2: f64, cf: f64, cg: f64, dt: f64) -> Result<(), String> {
        // States: Cf's voltage (middle minus output) and Cg's (the output).
        let a = [
            [-(1.0 / r1 + 1.0 / r2) / cf, -1.0 / (r1 * cf)],
            [1.0 / (r2 * cg), 0.0],
        ];
        self.design(a, [1.0 / (r1 * cf), 0.0], ([0.0, 1.0], 0.0), false, dt)
    }
    /// A silent audio tail must come to rest before it enters the subnormal range.
    fn audio(&mut self, input: f64, lo: f64, hi: f64) -> f64 {
        let y = self.step(if input.abs() < 1e-100 { 0.0 } else { input });
        if self.s[0].abs() < 1e-100 && self.s[1].abs() < 1e-100 {
            self.s = [0.0; 2];
        }
        clamp_soft(y, lo, hi)
    }

    fn step(&mut self, u: f64) -> f64 {
        let r0 = self.s[0] + self.bk[0] * u;
        let r1 = self.s[1] + self.bk[1] * u;
        let x0 = self.m[0][0] * r0 + self.m[0][1] * r1;
        let x1 = self.m[1][0] * r0 + self.m[1][1] * r1;
        self.s = [2.0 * x0 - self.s[0], 2.0 * x1 - self.s[1]];
        self.c[0] * x0 + self.c[1] * x1 + self.d * u
    }
}

/// D4/R48/C1/R3, IC1.a, TR5 and the PEAK LED, IC1.b with VR3, D1 and the TRIG LED.
#[derive(Debug, Clone, Copy)]
struct Envelope {
    gc1: f64,
    g3: f64,
    d4: DiodeLoop,
    gain: f64,
    k_env: f64,
    lo: f64,
    hi: f64,
    // TR5: base Thevenin from the envelope (k5) and the negative rail.
    k5: f64,
    vb_off: f64,
    rb: f64,
    vbe: f64,
    bf: f64,
    ic_sat: f64,
    // IC1.b's threshold: VR3's wiper Thevenin through R21, against R19 from its output.
    vw: f64,
    g21: f64,
    g19: f64,
    slew: f64,
    trig: DiodeLoop,
    k_trig: f64,
    led: DiodeLoop,
    led_full: f64,
    vp: f64,
    // State.
    s1: f64,
    peak: f64,
    raw: f64,
    drive: f64,
    last_drive: f64,
    trig_out: f64,
    trig_led: f64,
    peak_led: f64,
}

impl Envelope {
    fn new(v: &Values, dt: f64) -> Result<Self, String> {
        let (lo, hi) = v.rails();
        let gc1 = 2.0 * v.c1 / dt;
        let g3 = 1.0 / v.r3;
        let vt = v.vt;
        // The PEAK LED's saturated current: R7 from the LED to TR5 at its zero-current
        // saturation (Ebers-Moll, Vt ln(1 + 1/br)).
        let led_p = DiodeLoop::new(v.led_peak, vt, v.r7);
        let vce_sat = vt * (1.0 + 1.0 / v.tr5.br).ln();
        let mut ic_sat = 5e-3;
        for _ in 0..8 {
            ic_sat = (v.vp - led_p.junction(ic_sat) - vce_sat) / led_p.r;
        }
        if !positive(ic_sat) {
            return Err("ESP PEAK LED cannot conduct".into());
        }
        let led = DiodeLoop::new(v.led_trigger, vt, v.r8 + v.oa.rout);
        let led_full = led.current(v.vp - lo);
        if !positive(led_full) {
            return Err("ESP TRIG LED cannot conduct".into());
        }
        let mut e = Self {
            gc1,
            g3,
            d4: DiodeLoop::new(v.d4, vt, v.r48 + 1.0 / (gc1 + g3)),
            gain: 1.0 + v.r4 / v.r2,
            k_env: v.r35 / (v.r11 + v.r35),
            lo,
            hi,
            k5: v.r6 / (v.r5 + v.r6),
            vb_off: v.vn * v.r5 / (v.r5 + v.r6),
            rb: v.r5 * v.r6 / (v.r5 + v.r6),
            // TR5's base-emitter voltage at half its saturated current.
            vbe: vt * (0.5 * ic_sat / v.tr5.is + 1.0).ln(),
            bf: v.tr5.bf,
            ic_sat,
            vw: 0.0,
            g21: 1.0,
            g19: 1.0 / v.r19,
            slew: v.oa.sr * dt,
            trig: DiodeLoop::new(v.d1, vt, v.oa.rout + v.r9 + v.r34),
            k_trig: v.r34,
            led,
            led_full,
            vp: v.vp,
            s1: 0.0,
            peak: 0.0,
            raw: 0.0,
            drive: hi,
            last_drive: f64::NAN,
            trig_out: 0.0,
            trig_led: 0.0,
            peak_led: 0.0,
        };
        e.reset();
        Ok(e)
    }
    /// THRESHOLD at electrical fraction `pos` (VR3's wiper towards terminal 3, R20's end).
    fn set_threshold(&mut self, v: &Values, pos: f64) {
        let lower = lower_half(v.vr3, pos);
        let upper = v.vr3 - lower;
        let top = v.r20 + upper;
        let bottom = lower + v.r1;
        self.vw = v.vp * bottom / (top + bottom);
        self.g21 = 1.0 / (top * bottom / (top + bottom) + v.r21);
    }
    fn threshold(&self, drive: f64) -> f64 {
        (self.vw * self.g21 + drive * self.g19) / (self.g21 + self.g19)
    }
    fn outputs(&mut self) {
        if self.drive.to_bits() != self.last_drive.to_bits() {
            self.last_drive = self.drive;
            self.trig_out = self.trig.current(self.drive) * self.k_trig;
            self.trig_led =
                (self.led.current(self.vp - self.drive) / self.led_full).clamp(0.0, 1.0);
        }
    }
    fn step(&mut self, amplifier: f64) {
        let gt = self.gc1 + self.g3;
        let open = self.gc1 * self.s1 / gt;
        let i = self.d4.current(amplifier - open);
        let peak = open + i / gt;
        self.s1 = 2.0 * peak - self.s1;
        self.peak = peak;
        self.raw = clamp_soft(self.gain * peak, self.lo, self.hi);
        let ib = (self.raw * self.k5 + self.vb_off - self.vbe) / self.rb;
        self.peak_led = (self.bf * ib.max(0.0) / self.ic_sat).min(1.0);
        let target = if self.threshold(self.drive) > self.raw {
            self.hi
        } else {
            self.lo
        };
        self.drive += (target - self.drive).clamp(-self.slew, self.slew);
        self.outputs();
    }
    fn reset(&mut self) {
        self.s1 = 0.0;
        self.peak = 0.0;
        self.raw = 0.0;
        self.peak_led = 0.0;
        self.drive = self.hi;
        self.last_drive = f64::NAN;
        self.outputs();
    }
}

/// IC2's comparators, the C2 timing node, IC4 and the pulse train's area each sample.
#[derive(Debug, Clone, Copy)]
struct Fv {
    /// Per IC2.c state (0 on: sinking, logic low; 1 off: the pulse): C2's asymptote, V, its
    /// time constant, s, its decay over a whole sample, and the C2 voltage where IC2.c changes.
    s_inf: [f64; 2],
    tau: [f64; 2],
    decay: [f64; 2],
    s_switch: [f64; 2],
    /// C2 while TR2 holds it.
    v_reset: f64,
    /// TR2's hold after a rising (IC2.a, D2) and a falling (IC2.b, D3) edge of IC2.a, s.
    hold: [f64; 2],
    /// IC5.a's output at which IC2.a goes low (from high) and high (from low).
    th_fall: f64,
    th_rise: f64,
    zero_levels: [f64; 2],
    vdd: f64,
    dt: f64,
    // State.
    on: bool,
    s: f64,
    hold_left: f64,
    zero_high: bool,
    last: f64,
}

impl Fv {
    /// fv_pulse and fv_threshold for C2 at `s`, IC2.c on or off.
    fn network(v: &Values, on: bool, s: f64) -> Result<(f64, f64), String> {
        let gon = v.cmp.isink / v.cmp.vsat;
        let g23 = 1.0 / v.r23;
        let g24 = 1.0 / v.r24;
        let gl = 1.0 / (v.r27 + v.r32);
        let g17 = 1.0 / v.r17;
        let gvr = 1.0 / (v.vr2 + v.r25);
        let g26 = 1.0 / v.r26;
        let gp = if on { gon } else { 0.0 };
        let a = [
            [g23 + g24 + gl + gp, -g24, 0.0],
            [-g24, g17 + g24 + gvr, -gvr],
            [0.0, -gvr, g26 + gon + gvr],
        ];
        let b = [
            g23 * s + gl * v.vp + gp * v.vn,
            g17 * v.vp,
            g26 * v.vp + gon * v.vn,
        ];
        let inv = invert(a).ok_or("ESP converter network is singular")?;
        let x = |r: usize| inv[r][0] * b[0] + inv[r][1] * b[1] + inv[r][2] * b[2];
        Ok((x(0), x(1)))
    }
    fn new(v: &Values, dt: f64) -> Result<Self, String> {
        let gon = v.cmp.isink / v.cmp.vsat;
        let g16 = 1.0 / v.r16;
        let g23 = 1.0 / v.r23;
        let logic = |p: f64| (p * v.r32 + v.vp * v.r27) / (v.r27 + v.r32);
        let mut s_inf = [0.0; 2];
        let mut tau = [0.0; 2];
        let mut s_switch = [0.0; 2];
        let mut logic_at = [[0.0; 2]; 2];
        for k in 0..2 {
            let on = k == 0;
            let (p0, t0) = Self::network(v, on, 0.0)?;
            let (p1, t1) = Self::network(v, on, 1.0)?;
            let (p1, t1) = (p1 - p0, t1 - t0);
            let beta = g16 + g23 * (1.0 - p1);
            if !positive(beta) || !positive(1.0 - t1) {
                return Err("ESP converter timing node has no stable charge".into());
            }
            s_inf[k] = (g16 * v.vp + g23 * p0) / beta;
            tau[k] = v.c2 / beta;
            // IC2.c is off while its threshold (plus) exceeds C2 (minus): T(S) = t0 + t1 S.
            s_switch[k] = t0 / (1.0 - t1);
            logic_at[k] = [p0, p1];
        }
        let v_reset = v.vn + v.vt * (1.0 + 1.0 / v.tr2.br).ln();
        // IC4 must read the pulse as high from the reset to the switch, and IC2.c's on state
        // as low from the switch to its asymptote.
        let level = |k: usize, s: f64| logic(logic_at[k][0] + logic_at[k][1] * s);
        let on_lo = s_switch[1].min(s_inf[0]);
        let on_hi = s_switch[1].max(s_inf[0]);
        if level(1, v_reset) <= v.logic_threshold
            || level(1, s_switch[1]) <= v.logic_threshold
            || level(0, on_lo) >= v.logic_threshold
            || level(0, on_hi) >= v.logic_threshold
        {
            return Err("ESP converter's logic levels do not cross IC4's threshold".into());
        }
        // The edges: TR2 conducts while the differentiator's node, falling with its time
        // constant, holds its base current above the recharge current at the reset over beta.
        let i_release = (s_inf[1] - v_reset) * v.c2 / tau[1];
        let vbe = v.vt * (i_release / v.tr2.is + 1.0).ln();
        let i12 = vbe / v.r10 + i_release / v.tr2.bf;
        let d2 = DiodeLoop::new(v.d2, v.vt, v.r12);
        let v_on = d2.junction(i12) + vbe + i12 * d2.r;
        let sink = |pull: f64, load: f64| {
            (v.vn * gon + v.vp / pull)
                / (gon + 1.0 / pull + if load > 0.0 { 1.0 / load } else { 0.0 })
        };
        let feedback = v.r29 + v.r30;
        let zero_high = v.vp * feedback / (v.r28 + feedback);
        let zero_low = sink(v.r28, feedback);
        let inverted_high = v.vp;
        let inverted_low = sink(v.r31, 0.0);
        let hold = |swing: f64, source: f64, load: f64, c: f64| {
            let peak = swing * load / (source + load);
            if peak > v_on {
                c * (source + load) * (peak / v_on).ln()
            } else {
                0.0
            }
        };
        let par = |a: f64, b: f64| a * b / (a + b);
        let hold = [
            hold(
                zero_high - zero_low,
                par(v.r28, feedback),
                par(v.r13, v.r12),
                v.c3,
            ),
            hold(inverted_high - inverted_low, v.r31, par(v.r15, v.r14), v.c4),
        ];
        // IC2.a: plus is R30/R29 of its output, minus is IC5.a through R33; each pin's outward
        // bias current (`ib`, into the node) shifts it.
        let k30 = v.r30 / feedback;
        let bias = v.cmp.ib * par(v.r29, v.r30) - v.cmp.ib * v.r33;
        let mut f = Self {
            s_inf,
            tau,
            decay: [(-dt / tau[0]).exp(), (-dt / tau[1]).exp()],
            s_switch,
            v_reset,
            hold,
            th_fall: zero_high * k30 + bias,
            th_rise: zero_low * k30 + bias,
            zero_levels: [zero_low, zero_high],
            vdd: v.vp,
            dt,
            on: true,
            s: 0.0,
            hold_left: 0.0,
            zero_high: true,
            last: 0.0,
        };
        f.reset();
        Ok(f)
    }
    fn reset(&mut self) {
        self.on = true;
        self.s = self.s_inf[0];
        self.hold_left = 0.0;
        self.zero_high = true;
        self.last = 0.0;
    }
    /// Advance C2 and IC2.c by `dt`; the time IC4's output is high.
    fn advance(&mut self, mut dt: f64) -> f64 {
        let mut high = 0.0;
        for _ in 0..8 {
            if dt <= 0.0 {
                break;
            }
            if self.hold_left > 0.0 {
                let h = self.hold_left.min(dt);
                self.hold_left -= h;
                dt -= h;
                self.s = self.v_reset;
                if !self.on {
                    high += h;
                }
                continue;
            }
            let k = usize::from(!self.on);
            let (asymptote, sw) = (self.s_inf[k], self.s_switch[k]);
            let reached = if self.on { self.s <= sw } else { self.s >= sw };
            if reached {
                self.on = !self.on;
                continue;
            }
            let decay = if dt == self.dt {
                self.decay[k]
            } else {
                (-dt / self.tau[k]).exp()
            };
            let next = asymptote + (self.s - asymptote) * decay;
            let crosses = if self.on { next <= sw } else { next >= sw };
            if crosses {
                let t =
                    (self.tau[k] * ((self.s - asymptote) / (sw - asymptote)).ln()).clamp(0.0, dt);
                if !self.on {
                    high += t;
                }
                self.s = sw;
                dt -= t;
                self.on = !self.on;
            } else {
                if !self.on {
                    high += dt;
                }
                self.s = next;
                dt = 0.0;
            }
        }
        high
    }
    /// An edge of IC2.a: TR2 empties C2 and holds it.
    fn edge(&mut self, rising: bool) {
        self.s = self.v_reset;
        self.hold_left = self.hold_left.max(self.hold[usize::from(!rising)]);
        if self.on && self.v_reset < self.s_switch[0] {
            self.on = false;
        }
    }
    /// One sample of IC5.a's output; IC4's output averaged over the sample, V.
    fn step(&mut self, lp_two: f64) -> f64 {
        let th = if self.zero_high {
            self.th_fall
        } else {
            self.th_rise
        };
        let crossed = if self.zero_high {
            lp_two > th
        } else {
            lp_two < th
        };
        let high = if crossed {
            let span = lp_two - self.last;
            let frac = if span != 0.0 {
                ((th - self.last) / span).clamp(0.0, 1.0)
            } else {
                1.0
            };
            let early = self.advance(frac * self.dt);
            self.zero_high = !self.zero_high;
            self.edge(self.zero_high);
            early + self.advance((1.0 - frac) * self.dt)
        } else {
            self.advance(self.dt)
        };
        self.last = lp_two;
        self.vdd * high / self.dt
    }
    /// The pulse from an edge while IC2.c rests: TR2's hold plus C2's charge to the switch, s.
    fn pulse(&self, rising: bool) -> f64 {
        let (asymptote, sw) = (self.s_inf[1], self.s_switch[1]);
        let charge = if asymptote > sw && self.v_reset < sw {
            self.tau[1] * ((asymptote - self.v_reset) / (asymptote - sw)).ln()
        } else {
            0.0
        };
        self.hold[usize::from(!rising)] + charge
    }
}

/// The KLM-129 external signal processor at one sample rate.
#[derive(Debug, Clone)]
pub struct Esp {
    v: Values,
    rate: f64,
    dt: f64,
    c5: C5,
    /// SIGNAL LEVEL, LOW CUT, HIGH CUT, CV ADJUST and THRESHOLD as applied.
    knobs: [f64; 5],
    pre: Preamp,
    hp: Section,
    lp_one: Section,
    lp_two: Section,
    smoother: Section,
    env: Envelope,
    fv: Fv,
    k_amp: f64,
    k_bpf: f64,
    cv_scale: f64,
    cv_lo: f64,
    cv_hi: f64,
    nodes: EspNodes,
}

fn knobs(panel: &Panel) -> Result<[f64; 5], String> {
    let k = [
        panel.esp_gain,
        panel.esp_low_cut,
        panel.esp_high_cut,
        panel.esp_cv_adjust,
        panel.esp_threshold,
    ];
    for x in k {
        if !x.is_finite() || !(0.0..=1.0).contains(&x) {
            return Err("ESP controls must be finite electrical fractions in 0..=1".into());
        }
    }
    Ok(k)
}

impl Esp {
    /// The processor as drawn (C5 the printed 150 nF) at `panel`'s electrical fractions, with
    /// `cal`'s trims (VR2's frequency trim), at `rate` Hz.
    pub fn new(panel: &Panel, cal: &Calibration, rate: f64) -> Result<Self, String> {
        Self::with_c5(panel, cal, rate, C5::Drawing)
    }

    /// As [`Esp::new`] with C5 chosen (the printed value or the named 15 nF alternative).
    pub fn with_c5(panel: &Panel, cal: &Calibration, rate: f64, c5: C5) -> Result<Self, String> {
        if !(super::MIN_SAMPLE_RATE..=super::MAX_SAMPLE_RATE).contains(&rate) {
            return Err(format!("unsupported ESP sample rate {rate} Hz"));
        }
        let k = knobs(panel)?;
        let trim = cal.trims.esp_frequency;
        if !trim.is_finite() || !(0.0..=1.0).contains(&trim) {
            return Err("ESP frequency trim must be a fraction in 0..=1".into());
        }
        let parts = esp::parts(panel, &cal.trims, c5);
        let v = Values::read(&parts)?;
        let dt = 1.0 / rate;
        let (cv_lo, cv_hi) = (v.vn + v.cv_amp.vsat_neg, v.vp - v.cv_amp.vsat_pos);
        let mut e = Self {
            v,
            rate,
            dt,
            c5,
            knobs: k,
            pre: Preamp::new(&v, dt),
            hp: Section::default(),
            lp_one: Section::default(),
            lp_two: Section::default(),
            smoother: Section::default(),
            env: Envelope::new(&v, dt)?,
            fv: Fv::new(&v, dt)?,
            k_amp: v.r46 / (v.r47 + v.r46),
            k_bpf: v.r40 / (v.r39 + v.r40),
            cv_scale: 0.0,
            cv_lo,
            cv_hi,
            nodes: EspNodes::default(),
        };
        e.apply(k, true)?;
        e.reset();
        Ok(e)
    }

    /// Move the processor's five controls to `panel`'s electrical fractions (other fields are
    /// ignored). Only the blocks whose controls changed are redesigned; the integrator states
    /// carry over. Allocates nothing unless it returns an error.
    pub fn set_panel(&mut self, panel: &Panel) -> Result<(), String> {
        let k = knobs(panel)?;
        self.apply(k, false)
    }

    /// The three followers share a numerator correction, so a turn of either cut
    /// updates the cascade as a unit. No state is reset on a knob change.
    fn design_band_pass(&mut self, low: f64, high: f64) {
        let v = &self.v;
        let dt = self.dt;
        let eps = 1.0 / v.oa.a0;
        let tau = 1.0 / (std::f64::consts::TAU * v.oa.gbw);
        let gain = 1.0 - eps;

        // IC6.a. The divider has a finite source resistance. With follower
        // F(s) ≈ 1 - eps - tau s, the denominator gains
        // (1-F) s Rg C10 (1 + s Rth C12). Factor the fast pole out to first order.
        let rf = v.r52 + rheo(v.vr6_hp_feedback, low);
        let rg = v.r45 + rheo(v.vr6_hp_ground, low);
        let divider = v.r56 / (v.r55 + v.r56);
        let rth = v.r55 * divider;
        let rc = rg * v.c10;
        let source = rth * v.c12;
        let d1 = rf * (v.c10 + v.c12) + source;
        let d2 = rf * (rg + rth) * v.c10 * v.c12;
        let fast = tau * rc * source / d2;
        let hp = PolePair::new(
            d1 + eps * rc - fast,
            d2 + rc * (tau + eps * source) - fast * d1,
            dt,
        );
        // Match the leading s² coefficient, preserving both DC zeros.
        let scale = gain * divider * rf * v.c12 * rc * (2.0 * hp.g / dt).powi(2);
        hp.install(&mut self.hp, 1.0 / d2.sqrt(), 0.0, 0.0, scale);

        // IC6.b and IC5.a. Each low-pass gains (1-F) s R1 Cf.
        let lp = |i: usize, r1: f64, r2: f64, cf: f64, cg: f64| {
            let r1 = r1 + rheo(v.vr5[i], high);
            let r2 = r2 + rheo(v.vr5[i + 1], high);
            let d2 = r1 * r2 * cf * cg;
            let pair = PolePair::new((r1 + r2) * cg + eps * r1 * cf, d2 + tau * r1 * cf, dt);
            (pair, 1.0 / d2.sqrt())
        };
        let (one, w1) = lp(0, v.r44, v.r42, v.c8, v.c9);
        let (two, w2) = lp(2, v.r43, v.r41, v.c5, v.c7);

        // After matching the poles the remaining numerator, centred on a two-sample
        // delay, is 1 + a x + b x² near DC. The two DC zeros remove two of the six
        // x²/24 terms. For q = z^-1, low - g² high gives the numerator 4 g² q.
        // On the final stage multiply this by 1 + a (q^-1 - q)/2 + b (q^-1 - 2 + q),
        // using the same two states. The resulting filter is causal.
        let a = hp.linear + one.linear + two.linear - (3.0 * tau + fast) / dt;
        let b = 1.0 / 6.0 + hp.quadratic + one.quadratic + two.quadratic + 0.5 * a * a;
        one.install(&mut self.lp_one, w1, gain, 0.0, -gain * one.g * one.g);
        two.install(
            &mut self.lp_two,
            w2,
            gain,
            2.0 * gain * a * two.g,
            gain * (4.0 * b - 1.0) * two.g * two.g,
        );
    }

    fn apply(&mut self, k: [f64; 5], force: bool) -> Result<(), String> {
        let old = self.knobs;
        let changed = |i: usize| force || k[i].to_bits() != old[i].to_bits();
        let v = self.v;
        let dt = self.dt;
        if changed(0) {
            self.pre.design(&v, k[0])?;
        }
        if changed(1) {
            let x = 1.0 - k[1];
            self.smoother.low_pass(
                v.r37 + rheo(v.vr6_cv[0], x),
                rheo(v.vr6_cv[1], x) + v.r54,
                v.c11,
                v.c6,
                dt,
            )?;
        }
        // The small-argument expansion assumes poles within about one radian
        // per sample. Keep the original prewarp below the audio rates.
        if self.rate >= 32_000.0 {
            if changed(1) || changed(2) {
                self.design_band_pass(1.0 - k[1], 1.0 - k[2]);
            }
        } else {
            if changed(1) {
                let x = 1.0 - k[1];
                // Low cut: R55/R56's Thevenin source into C12; R52 + VR6 from the middle to the
                // follower's output, R45 + VR6 from its plus input to ground. States: C12's voltage
                // (feed minus middle) and C10's (middle minus output).
                let rf = v.r52 + rheo(v.vr6_hp_feedback, x);
                let rg = v.r45 + rheo(v.vr6_hp_ground, x);
                let g = v.r56 / (v.r55 + v.r56);
                let rth = v.r55 * v.r56 / (v.r55 + v.r56);
                let d = rg + rth;
                let kf = 1.0 + rth / rf;
                let a = [
                    [-1.0 / (d * v.c12), (1.0 / rf - kf / d) / v.c12],
                    [-1.0 / (d * v.c10), -kf / (d * v.c10)],
                ];
                let b = [g / (d * v.c12), g / (d * v.c10)];
                let out = ([-rg / d, -rg * kf / d], rg * g / d);
                self.hp.design(a, b, out, true, dt)?;
            }
            if changed(2) {
                let x = 1.0 - k[2];
                self.lp_one.low_pass(
                    v.r44 + rheo(v.vr5[0], x),
                    rheo(v.vr5[1], x) + v.r42,
                    v.c8,
                    v.c9,
                    dt,
                )?;
                self.lp_two.low_pass(
                    v.r43 + rheo(v.vr5[2], x),
                    rheo(v.vr5[3], x) + v.r41,
                    v.c5,
                    v.c7,
                    dt,
                )?;
            }
        }
        if changed(3) {
            // VR4: R36 to terminal 3, R38 from terminal 1; CV OUT on the wiper, unloaded.
            let lower = lower_half(v.vr4, k[3]);
            self.cv_scale = (v.r38 + lower) / (v.r36 + v.vr4 + v.r38);
        }
        if changed(4) {
            self.env.set_threshold(&v, k[4]);
        }
        self.knobs = k;
        Ok(())
    }

    /// Return every capacitor, comparator and indicator to rest (no signal for a long time).
    pub fn reset(&mut self) {
        self.pre.reset();
        self.hp.s = [0.0; 2];
        self.lp_one.s = [0.0; 2];
        self.lp_two.s = [0.0; 2];
        self.smoother.s = [0.0; 2];
        self.env.reset();
        self.fv.reset();
        self.nodes = EspNodes {
            trigger_drive: self.env.drive,
            zero_out: self.fv.zero_levels[1],
            fv_storage: self.fv.s,
            ..EspNodes::default()
        };
    }

    /// One sample of J8 SIGNAL IN, V.
    pub fn step(&mut self, input_v: f64) -> EspOutput {
        self.step_with_bpf_in(input_v, None)
    }

    /// One sample, with the band-pass filter's input (R55's end, normally IC7.b's output)
    /// optionally driven by an external source instead. The drawing has no such jack (J9 has
    /// no normal contact, T7/D18); this is a patching and measurement hook. The envelope
    /// follower stays on IC7.b's output; the converter follows the filter. Non-finite inputs
    /// read as 0 V.
    pub fn step_with_bpf_in(&mut self, esp_in: f64, bpf_in: Option<f64>) -> EspOutput {
        let input = if esp_in.is_finite() { esp_in } else { 0.0 };
        let amplifier = self.pre.step(input);
        let feed = match bpf_in {
            Some(u) if u.is_finite() => u,
            Some(_) => 0.0,
            None => amplifier,
        };
        let (lo, hi) = (self.pre.lo, self.pre.hi);
        let hp = self.hp.audio(feed, lo, hi);
        let lp_one = self.lp_one.audio(hp, lo, hi);
        let lp_two = self.lp_two.audio(lp_one, lo, hi);
        self.env.step(amplifier);
        let logic = self.fv.step(lp_two);
        let cv_drive = clamp_soft(self.smoother.step(logic), self.cv_lo, self.cv_hi);
        self.nodes = EspNodes {
            first: self.pre.first,
            amplifier,
            bpf_in: feed,
            hp_out: hp,
            lp_one,
            lp_two,
            peak: self.env.peak,
            envelope_raw: self.env.raw,
            trigger_drive: self.env.drive,
            zero_out: self.fv.zero_levels[usize::from(self.fv.zero_high)],
            fv_storage: self.fv.s,
            logic,
            cv_drive,
        };
        EspOutput {
            amp_out: amplifier * self.k_amp,
            bpf_out: lp_two * self.k_bpf,
            env_out: self.env.raw * self.env.k_env,
            trig_out: self.env.trig_out,
            cv_out: cv_drive * self.cv_scale,
            peak_led: self.env.peak_led,
            trig_led: self.env.trig_led,
        }
    }

    /// The internal node voltages after the last sample.
    pub fn nodes(&self) -> EspNodes {
        self.nodes
    }

    pub fn rate(&self) -> f64 {
        self.rate
    }

    pub fn c5(&self) -> C5 {
        self.c5
    }

    /// The ENV OUT voltages at which TRIG OUT fires (IC1.b high) and releases (IC1.b low).
    pub fn trigger_levels(&self) -> [f64; 2] {
        let k = self.env.k_env;
        [
            self.env.threshold(self.env.hi) * k,
            self.env.threshold(self.env.lo) * k,
        ]
    }

    /// The converter's pulse after a rising and a falling edge of IC2.a from rest, s (TR2's
    /// hold plus C2's recharge to IC2.c's switch): CV OUT is 15 V times this, times the edges
    /// a second, through the smoother's unity gain and the CV ADJUST divider.
    pub fn fv_pulse_seconds(&self) -> [f64; 2] {
        [self.fv.pulse(true), self.fv.pulse(false)]
    }

    /// The natural frequencies of the low cut, the two high cut sections and the CV smoother, Hz.
    pub fn section_frequencies(&self) -> [f64; 4] {
        let hz = |s: &Section| s.omega / std::f64::consts::TAU;
        [
            hz(&self.hp),
            hz(&self.lp_one),
            hz(&self.lp_two),
            hz(&self.smoother),
        ]
    }
}
