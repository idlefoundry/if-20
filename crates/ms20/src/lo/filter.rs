//! LO's filter + VCA path: REV 1 (Korg35 1-pole-plus-feedback high-pass and Sallen-Key style
//! low-pass, diode `tanh` clipping in the PEAK loop) and REV 2 (KLM-307: two LM13600 OTA-C
//! 2-pole state-variable sections, OTA `tanh` input saturation and an amplitude-limited
//! resonance), run at twice the host's rate between polyphase IIR half-band stages, then the
//! VCA, the VOLUME pot and the open path's fixed tone, each calibrated against HI on
//! `Calibration::REFERENCE_2026_11_23` (see `lo_calibrate` and `lo_hi_measure` in `examples/`).
//!
//! Everything here is plain arithmetic on fixed-size state: stepping allocates nothing.

use super::cal::{self, Law, RevParams};

/// Oversampling factor of the nonlinear filter core.
pub const OVERSAMPLE: usize = 2;

/// Topology-preserving (trapezoidal) one-pole state.
#[derive(Debug, Clone, Copy, Default)]
struct OnePole {
    s: f64,
}

impl OnePole {
    /// Low-pass output with `big_g = g / (1 + g)`.
    #[inline(always)]
    fn lp(&mut self, x: f64, big_g: f64) -> f64 {
        let v = (x - self.s) * big_g;
        let y = v + self.s;
        self.s = y + v;
        y
    }

    #[inline(always)]
    fn hp(&mut self, x: f64, big_g: f64) -> f64 {
        x - self.lp(x, big_g)
    }
}

/// Smooth diode / OTA clipper `vs tanh((u + a) / vs) - vs tanh(a / vs)` (odd when `a == 0`),
/// with a cheap rational `tanh` (max error 2e-4, monotone, exact limits).
#[inline(always)]
fn clip(u: f64, inv_vs: f64, vs: f64, a: f64, off: f64) -> f64 {
    vs * fast_tanh((u + a) * inv_vs) - off
}

/// Rational `tanh` (Padé 7/6 clamped at |x| = 4.97, where it reaches 1): smooth and monotone.
#[inline(always)]
pub fn fast_tanh(x: f64) -> f64 {
    let x = x.clamp(-4.97, 4.97);
    let x2 = x * x;
    let n = x * (135_135.0 + x2 * (17_325.0 + x2 * (378.0 + x2)));
    let d = 135_135.0 + x2 * (62_370.0 + x2 * (3_150.0 + x2 * 28.0));
    (n / d).clamp(-1.0, 1.0)
}

/// Korg35 low-pass (two one-poles, the PEAK loop through a high-pass one-pole).
#[derive(Debug, Clone, Copy, Default)]
struct K35Lp {
    lpf1: OnePole,
    lpf2: OnePole,
    hpf3: OnePole,
}

impl K35Lp {
    #[inline(always)]
    fn tick(&mut self, x: f64, c: &Coef, sat: &Sat) -> f64 {
        let y1 = self.lpf1.lp(x, c.big_g);
        let s35 = c.b2 * self.lpf2.s + c.b3 * self.hpf3.s;
        let u = clip(c.a0 * (y1 + s35), sat.inv_vs, sat.vs, sat.a, sat.off);
        let y = self.lpf2.lp(u, c.big_g);
        self.hpf3.hp(c.k * y, c.big_g);
        y
    }
}

/// Korg35 high-pass (a high-pass one-pole, the PEAK loop through high-pass + low-pass one-poles).
#[derive(Debug, Clone, Copy, Default)]
struct K35Hp {
    hpf1: OnePole,
    hpf2: OnePole,
    lpf3: OnePole,
}

impl K35Hp {
    #[inline(always)]
    fn tick(&mut self, x: f64, c: &Coef, sat: &Sat) -> f64 {
        let y1 = self.hpf1.hp(x, c.big_g);
        let s35 = c.b2 * self.hpf2.s + c.b3 * self.lpf3.s;
        let u = clip(c.a0 * (y1 + s35), sat.inv_vs, sat.vs, sat.a, sat.off);
        let h = self.hpf2.hp(c.k * u, c.big_g);
        self.lpf3.lp(h, c.big_g);
        u
    }
}

/// OTA-C state-variable section (Zavalishin's TPT SVF) with OTA input saturation and a
/// Van der Pol damping term that limits the resonance's amplitude above PEAK's threshold.
#[derive(Debug, Clone, Copy, Default)]
struct Svf {
    s1: f64,
    s2: f64,
    bp: f64,
}

impl Svf {
    /// Returns `(hp, lp)`.
    #[inline(always)]
    fn tick(&mut self, x: f64, c: &Coef, sat: &Sat) -> (f64, f64) {
        let x = sat.vs * fast_tanh(x * sat.inv_vs);
        let r = c.k + sat.vdp * self.bp * self.bp;
        let g = c.g;
        let hp = (x - (2.0 * r + g) * self.s1 - self.s2) / (1.0 + 2.0 * r * g + g * g);
        let v1 = g * hp;
        let bp = v1 + self.s1;
        self.s1 = bp + v1;
        let v2 = g * bp;
        let lp = v2 + self.s2;
        self.s2 = lp + v2;
        self.bp = bp;
        (hp, lp)
    }
}

/// One filter's coefficients at its present cutoff and PEAK.
#[derive(Debug, Clone, Copy)]
struct Coef {
    g: f64,
    big_g: f64,
    /// REV 1: the loop gain K; REV 2: the damping R.
    k: f64,
    b2: f64,
    b3: f64,
    a0: f64,
    /// Last cutoff the coefficients were made at (Hz) and the PEAK value.
    hz: f64,
    hp: bool,
}

impl Coef {
    fn new(hp: bool) -> Self {
        Coef {
            g: 0.0,
            big_g: 0.0,
            k: 0.0,
            b2: 0.0,
            b3: 0.0,
            a0: 1.0,
            hz: -1.0,
            hp,
        }
    }

    #[inline(always)]
    fn set(&mut self, hz: f64, k: f64, wd: f64, korg35: bool) {
        if hz == self.hz && k == self.k {
            return;
        }
        self.hz = hz;
        self.k = k;
        let g = tan_pi(hz * wd);
        self.g = g;
        if korg35 {
            let big_g = g / (1.0 + g);
            self.big_g = big_g;
            if self.hp {
                self.b2 = -big_g / (1.0 + g);
                self.b3 = 1.0 / (1.0 + g);
            } else {
                self.b2 = (k - k * big_g) / (1.0 + g);
                self.b3 = -1.0 / (1.0 + g);
            }
            self.a0 = 1.0 / (1.0 - k * big_g + k * big_g * big_g);
        }
    }
}

/// `tan(pi x)` for `x` in `[0, 0.49]`: a rational approximation of `tan` on the half-angle
/// (`tan 2t = 2 tan t / (1 - tan^2 t)`), relative error below 1e-7 over the range.
#[inline(always)]
fn tan_pi(x: f64) -> f64 {
    let t = 0.5 * std::f64::consts::PI * x.clamp(1e-7, 0.49);
    let t2 = t * t;
    // tan(t) for t <= 0.77 by its 7/6 continued-fraction (Lambert) approximant.
    let n = t * (135_135.0 - t2 * (17_325.0 - t2 * (378.0 - t2)));
    let d = 135_135.0 - t2 * (62_370.0 - t2 * (3_150.0 - 28.0 * t2));
    let h = n / d;
    2.0 * h / (1.0 - h * h)
}

/// The clipper's constants.
#[derive(Debug, Clone, Copy)]
struct Sat {
    vs: f64,
    inv_vs: f64,
    a: f64,
    off: f64,
    vdp: f64,
}

impl Sat {
    fn new(vs: f64, a: f64, vdp: f64) -> Sat {
        Sat {
            vs,
            inv_vs: 1.0 / vs,
            a,
            off: vs * fast_tanh(a / vs),
            vdp,
        }
    }
}

/// An all-pass chain of two first-order sections at the low rate.
#[derive(Debug, Clone, Copy)]
struct Chain {
    a: [f64; 2],
    x1: [f64; 2],
    y1: [f64; 2],
}

impl Chain {
    const fn new(a: [f64; 2]) -> Chain {
        Chain {
            a,
            x1: [0.0; 2],
            y1: [0.0; 2],
        }
    }

    #[inline(always)]
    fn tick(&mut self, mut x: f64) -> f64 {
        for i in 0..2 {
            let y = self.a[i] * (x - self.y1[i]) + self.x1[i];
            self.x1[i] = x;
            self.y1[i] = y;
            x = y;
        }
        x
    }

    fn clear(&mut self) {
        self.x1 = [0.0; 2];
        self.y1 = [0.0; 2];
    }
}

/// The 8th-order polyphase IIR half-band (two paths of two all-pass sections; stop band
/// below -60 dB from 0.29 of the high rate).
const HB_A: [f64; 2] = [0.079_866_426_236_357_51, 0.545_353_651_071_132_2];
const HB_B: [f64; 2] = [0.283_829_344_874_109_93, 0.834_411_891_480_737_9];

/// Two-times interpolator: one host sample in, two high-rate samples out.
#[derive(Debug, Clone, Copy)]
pub struct Up2 {
    a: Chain,
    b: Chain,
}

impl Default for Up2 {
    fn default() -> Self {
        Up2 {
            a: Chain::new(HB_A),
            b: Chain::new(HB_B),
        }
    }
}

impl Up2 {
    #[inline(always)]
    pub fn tick(&mut self, x: f64) -> [f64; 2] {
        [self.a.tick(x), self.b.tick(x)]
    }

    pub fn clear(&mut self) {
        self.a.clear();
        self.b.clear();
    }
}

/// Two-times decimator: two high-rate samples in, one host sample out.
#[derive(Debug, Clone, Copy)]
pub struct Down2 {
    a: Chain,
    b: Chain,
    held: f64,
}

impl Default for Down2 {
    fn default() -> Self {
        Down2 {
            a: Chain::new(HB_A),
            b: Chain::new(HB_B),
            held: 0.0,
        }
    }
}

impl Down2 {
    #[inline(always)]
    pub fn tick(&mut self, x: [f64; 2]) -> f64 {
        let y = 0.5 * (self.a.tick(x[0]) + self.held);
        self.held = self.b.tick(x[1]);
        y
    }

    pub fn clear(&mut self) {
        self.a.clear();
        self.b.clear();
        self.held = 0.0;
    }
}

/// The open path's fixed tone (coupling high-pass, the low shelf, the top's 2-pole roll-off).
#[derive(Debug, Clone, Copy, Default)]
struct Tone {
    hp: OnePole,
    shelf: OnePole,
    s1: f64,
    s2: f64,
    g_hp: f64,
    g_shelf: f64,
    r_shelf: f64,
    one_m_r_shelf: f64,
    g_top: f64,
    top_2r_g: f64,
    top_den: f64,
}

impl Tone {
    fn new(p: &cal::ToneParams, rate: f64) -> Tone {
        let bg = |hz: f64| {
            let g = tan_pi((hz / rate).min(0.49));
            g / (1.0 + g)
        };
        let r_shelf = p.shelf_pole_hz / p.shelf_zero_hz;
        let g_top = tan_pi((p.top_hz / rate).min(0.45));
        let r_top = 0.5 / p.top_q;
        Tone {
            g_hp: bg(p.hp_hz),
            g_shelf: bg(p.shelf_pole_hz),
            r_shelf,
            one_m_r_shelf: 1.0 - r_shelf,
            g_top,
            top_2r_g: 2.0 * r_top + g_top,
            top_den: 1.0 + 2.0 * r_top * g_top + g_top * g_top,
            ..Tone::default()
        }
    }

    #[inline(always)]
    fn tick(&mut self, x: f64) -> f64 {
        let x = self.hp.hp(x, self.g_hp);
        let lp = self.shelf.lp(x, self.g_shelf);
        let x = self.r_shelf * x + self.one_m_r_shelf * lp;
        // Linear TPT SVF low-pass at the top's corner.
        let g = self.g_top;
        let hp = (x - self.top_2r_g * self.s1 - self.s2) / self.top_den;
        let v1 = g * hp;
        let bp = v1 + self.s1;
        self.s1 = bp + v1;
        let v2 = g * bp;
        let lp = v2 + self.s2;
        self.s2 = lp + v2;
        lp
    }

    fn clear(&mut self) {
        self.hp.s = 0.0;
        self.shelf.s = 0.0;
        self.s1 = 0.0;
        self.s2 = 0.0;
    }
}

/// Which circuit the LO path models.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Revision {
    /// REV 1, Korg35.
    Korg35,
    /// REV 2, KLM-307 (LM13600 OTAs).
    Klm307,
}

/// Each filter's control-voltage law at the present pots: `u = k[0] + k[1] eg + k[2] to_vcf`
/// (REV 1: IC12's outputs; REV 2: the cutoff sums' Thevenin voltages), read from HI's model.
pub type ControlLaw = [[f64; 3]; 2];

/// LO's filter + VCA path for one revision. Zero allocations after construction.
#[derive(Debug, Clone)]
pub struct LoFilter {
    rev: Revision,
    p: RevParams,
    /// `1 / (OVERSAMPLE rate)`.
    wd: f64,
    up: Up2,
    down: Down2,
    k35: (K35Hp, K35Lp),
    svf: (Svf, Svf),
    coef: [Coef; 2],
    sat: [Sat; 2],
    tone: Tone,
    /// PEAK's loop gain (REV 1) or damping (REV 2) for each filter at the panel, and its
    /// cutoff multiplier.
    peak: [f64; 2],
    tune: [f64; 2],
    in_sat: f64,
    inv_in_sat: f64,
    law: ControlLaw,
    vol: f64,
    /// Highest cutoff the high rate takes, Hz.
    hz_max: f64,
}

impl LoFilter {
    /// The path for `rev` at host `rate` with the calibrated parameters.
    pub fn new(rev: Revision, rate: f64) -> LoFilter {
        let p = match rev {
            Revision::Korg35 => cal::REV1,
            Revision::Klm307 => cal::REV2,
        };
        LoFilter::with_params(rev, rate, p)
    }

    /// The path with explicit parameters (calibration studies).
    pub fn with_params(rev: Revision, rate: f64, p: RevParams) -> LoFilter {
        let os = rate * OVERSAMPLE as f64;
        let sat = [
            Sat::new(p.sat_v[0], p.sat_asym[0], p.vdp[0]),
            Sat::new(p.sat_v[1], p.sat_asym[1], p.vdp[1]),
        ];
        LoFilter {
            rev,
            wd: 1.0 / os,
            up: Up2::default(),
            down: Down2::default(),
            k35: (K35Hp::default(), K35Lp::default()),
            svf: (Svf::default(), Svf::default()),
            coef: [Coef::new(true), Coef::new(false)],
            sat,
            tone: Tone::new(&p.tone, rate),
            peak: [0.0; 2],
            tune: [1.0; 2],
            in_sat: p.in_sat,
            inv_in_sat: 1.0 / p.in_sat,
            law: [[0.0; 3]; 2],
            vol: 1.0,
            hz_max: 0.45 * os,
            p,
        }
    }

    pub fn revision(&self) -> Revision {
        self.rev
    }

    /// New pots: PEAKs (`0..=1`), VOLUME (`0..=1`) and each filter's control law (from HI's
    /// model at the same panel). Zero allocations.
    pub fn set_pots(&mut self, hp_peak: f64, lp_peak: f64, volume: f64, law: ControlLaw) {
        let pk = [hp_peak.clamp(0.0, 1.0), lp_peak.clamp(0.0, 1.0)];
        self.peak = [self.p.peak[0].at(pk[0]), self.p.peak[1].at(pk[1])];
        self.tune = [self.p.tune[0].at(pk[0]), self.p.tune[1].at(pk[1])];
        self.vol = cal::VOLUME.at(volume.clamp(0.0, 1.0));
        self.law = law;
    }

    /// Sets each filter's PEAK loop gain (REV 1) or damping (REV 2) directly, bypassing the
    /// PEAK tables (calibration studies).
    pub fn set_peak_raw(&mut self, hp: f64, lp: f64) {
        self.peak = [hp, lp];
    }

    /// The parameters in use.
    pub fn params(&self) -> &RevParams {
        &self.p
    }

    /// Each filter's cutoff (Hz) at control voltages `(hp_eg, lp_eg, to_vcf)`.
    #[inline]
    pub fn cutoffs(&self, hp_eg: f64, lp_eg: f64, to_vcf: f64) -> [f64; 2] {
        let l = &self.law;
        let u = [
            l[0][0] + l[0][1] * hp_eg + l[0][2] * to_vcf,
            l[1][0] + l[1][1] * lp_eg + l[1][2] * to_vcf,
        ];
        [
            (self.p.law[0].hz(u[0]) * self.tune[0]).clamp(5.0, self.hz_max),
            (self.p.law[1].hz(u[1]) * self.tune[1]).clamp(5.0, self.hz_max),
        ]
    }

    /// Clears the filters' states (switching into LO starts them from rest).
    pub fn clear(&mut self) {
        self.up.clear();
        self.down.clear();
        self.k35 = (K35Hp::default(), K35Lp::default());
        self.svf = (Svf::default(), Svf::default());
        self.tone.clear();
    }

    /// One host sample: `mixed` at the high-pass's input, the filters' controls, EG2's VCA
    /// control; returns SIGNAL OUT (V, before any REV 2 level match).
    #[inline]
    pub fn process(
        &mut self,
        mixed: f64,
        hp_eg: f64,
        lp_eg: f64,
        to_vcf: f64,
        eg2_vca: f64,
    ) -> f64 {
        if self.rev == Revision::Korg35 {
            self.process_korg35(mixed, hp_eg, lp_eg, to_vcf, eg2_vca)
        } else {
            self.process_klm307(mixed, hp_eg, lp_eg, to_vcf, eg2_vca)
        }
    }

    /// Specialised REV 1 (Korg35) sample step (no runtime revision branch).
    #[inline]
    pub(crate) fn process_korg35(
        &mut self,
        mixed: f64,
        hp_eg: f64,
        lp_eg: f64,
        to_vcf: f64,
        eg2_vca: f64,
    ) -> f64 {
        let [hz_hp, hz_lp] = self.cutoffs(hp_eg, lp_eg, to_vcf);
        self.coef[0].set(hz_hp, self.peak[0], self.wd, true);
        self.coef[1].set(hz_lp, self.peak[1], self.wd, true);
        let x = self.up.tick(mixed * self.p.in_gain);
        let xi0 = self.in_sat * fast_tanh(x[0] * self.inv_in_sat);
        let h0 = self.k35.0.tick(xi0, &self.coef[0], &self.sat[0]);
        let y0 = self.k35.1.tick(h0, &self.coef[1], &self.sat[1]);
        let xi1 = self.in_sat * fast_tanh(x[1] * self.inv_in_sat);
        let h1 = self.k35.0.tick(xi1, &self.coef[0], &self.sat[0]);
        let y1 = self.k35.1.tick(h1, &self.coef[1], &self.sat[1]);
        let lp = self.down.tick([y0, y1]);
        let vca = if eg2_vca > 1e-4 {
            cal::VCA.at(eg2_vca)
        } else {
            0.0
        };
        self.tone.tick(lp * vca * self.vol * self.p.out_gain)
    }

    /// Specialised REV 2 (KLM-307 SVF) sample step (no runtime revision branch).
    #[inline]
    pub(crate) fn process_klm307(
        &mut self,
        mixed: f64,
        hp_eg: f64,
        lp_eg: f64,
        to_vcf: f64,
        eg2_vca: f64,
    ) -> f64 {
        let [hz_hp, hz_lp] = self.cutoffs(hp_eg, lp_eg, to_vcf);
        self.coef[0].set(hz_hp, self.peak[0], self.wd, false);
        self.coef[1].set(hz_lp, self.peak[1], self.wd, false);
        let x = self.up.tick(mixed * self.p.in_gain);
        let (h0, _) = self.svf.0.tick(x[0], &self.coef[0], &self.sat[0]);
        let (_, y0) = self.svf.1.tick(h0, &self.coef[1], &self.sat[1]);
        let (h1, _) = self.svf.0.tick(x[1], &self.coef[0], &self.sat[0]);
        let (_, y1) = self.svf.1.tick(h1, &self.coef[1], &self.sat[1]);
        let lp = self.down.tick([y0, y1]);
        let vca = if eg2_vca > 1e-4 {
            cal::VCA.at(eg2_vca)
        } else {
            0.0
        };
        self.tone.tick(lp * vca * self.vol * self.p.out_gain)
    }

    /// Group delay of the half-bands at low frequencies, host samples.
    pub fn latency(&self) -> f64 {
        1.0
    }
}

impl Law {
    /// Hz at control voltage `u`: the cubic in `u` inside `[lo, hi]`, its end tangents outside.
    #[inline(always)]
    pub fn hz(&self, u: f64) -> f64 {
        let c = &self.c;
        let poly = |x: f64| c[0] + x * (c[1] + x * (c[2] + x * c[3]));
        let slope = |x: f64| c[1] + x * (2.0 * c[2] + 3.0 * x * c[3]);
        let ln = if u < self.lo {
            poly(self.lo) + (u - self.lo) * slope(self.lo)
        } else if u > self.hi {
            poly(self.hi) + (u - self.hi) * slope(self.hi)
        } else {
            poly(u)
        };
        fast_exp(ln)
    }
}

/// `e^x` for the cutoff law (relative error below 3e-7 for |x| < 30).
#[inline(always)]
pub fn fast_exp(x: f64) -> f64 {
    let x = x.clamp(-30.0, 30.0);
    // e^x = 2^(x log2 e) = 2^k 2^f.
    let t = x * std::f64::consts::LOG2_E;
    let k = t.floor();
    let f = t - k;
    // 2^f on [0, 1): degree-6 minimax-like Taylor in f ln 2.
    let z = f * std::f64::consts::LN_2;
    let p = 1.0
        + z * (1.0
            + z * (0.5
                + z * (1.0 / 6.0
                    + z * (1.0 / 24.0
                        + z * (1.0 / 120.0
                            + z * (1.0 / 720.0 + z * (1.0 / 5040.0 + z / 40_320.0)))))));
    p * f64::from_bits(((k as i64 + 1023) as u64) << 52)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fast_functions_are_accurate() {
        for i in -400..=400 {
            let x = i as f64 * 0.0125;
            assert!((fast_tanh(x) - x.tanh()).abs() < 2e-4, "tanh {x}");
        }
        for i in 1..=490 {
            let x = i as f64 * 0.001;
            let t = (std::f64::consts::PI * x).tan();
            assert!(
                ((tan_pi(x) - t) / t).abs() < 1e-6,
                "tan {x}: {} {t}",
                tan_pi(x)
            );
        }
        for i in -600..=600 {
            let x = i as f64 * 0.05;
            assert!(((fast_exp(x) - x.exp()) / x.exp()).abs() < 3e-7, "exp {x}");
        }
    }

    /// A steady sine's gain through the half-band pair (up then down), and the decimator's
    /// rejection of what would alias.
    #[test]
    fn half_band_pair_passes_audio_and_rejects_images() {
        let rate = 48_000.0;
        let tone = |y: &[f64], w: f64| {
            let (mut re, mut im) = (0.0, 0.0);
            for (k, v) in y.iter().enumerate() {
                re += v * (w * k as f64).sin();
                im += v * (w * k as f64).cos();
            }
            2.0 * (re * re + im * im).sqrt() / y.len() as f64
        };
        for hz in [100.0, 1000.0, 5000.0, 10_000.0, 15_000.0] {
            let (mut up, mut down) = (Up2::default(), Down2::default());
            let w = std::f64::consts::TAU * hz / rate;
            let y: Vec<f64> = (0..48_000)
                .map(|k| down.tick(up.tick((w * k as f64).sin())))
                .skip(4_800)
                .collect();
            let g = tone(&y, w);
            assert!(
                (g - 1.0).abs() < 0.02,
                "{hz} Hz through the half-bands: {g}"
            );
        }
        for hz in [30_000.0, 36_000.0, 42_000.0] {
            let mut down = Down2::default();
            let w = std::f64::consts::TAU * hz / (2.0 * rate);
            let y: Vec<f64> = (0..48_000)
                .map(|k| down.tick([(w * (2 * k) as f64).sin(), (w * (2 * k + 1) as f64).sin()]))
                .skip(4_800)
                .collect();
            let alias = std::f64::consts::TAU * (hz - rate).abs() / rate;
            let g = tone(&y, alias);
            assert!(
                g < 2e-3,
                "{hz} Hz at the high rate leaks {g} into the host band"
            );
        }
    }

    #[test]
    fn vca_table_is_monotonic_and_zero_at_closed_gate() {
        assert_eq!(cal::VCA.x[0], 0.0);
        assert_eq!(cal::VCA.y[0], 0.0);
        assert_eq!(cal::VCA.at(0.0), 0.0);
        assert_eq!(cal::VCA.at(-1.0), 0.0);
        assert_eq!(cal::VCA.at(f64::NAN), 0.0);
        assert!((cal::VCA.at(5.07) - 1.0).abs() < 1e-12);
        for w in cal::VCA.y.windows(2) {
            assert!(
                w[1] > w[0],
                "VCA table must be strictly monotonic: {} -> {}",
                w[0],
                w[1]
            );
        }
    }

    #[test]
    fn lo_filter_mutes_cleanly_at_closed_gate_while_preserving_active_gain() {
        let rate = 48_000.0;
        let law = [[0.0, 0.0, 0.0], [0.0, 0.0, 0.0]];
        for rev in [Revision::Korg35, Revision::Klm307] {
            let mut f = LoFilter::new(rev, rate);
            f.set_pots(0.0, 1.0, 1.0, law);
            // Drive with full-scale audio and open VCA first.
            let mut active_sq = 0.0;
            for k in 0..4_800 {
                let x = 2.0 * (std::f64::consts::TAU * 220.0 * k as f64 / rate).sin();
                let y = f.process(x, 0.0, 0.0, 0.0, 5.07);
                if k >= 2_400 {
                    active_sq += y * y;
                }
            }
            let active_rms = (active_sq / 2_400.0).sqrt();
            assert!(
                active_rms > 0.1,
                "{rev:?} active note attenuated: {active_rms}"
            );
            // Close gate (<= 1e-4 V, including NaN): tone tail settles well below -100 dBFS.
            for gate in [0.0, 5e-5, 1e-4, f64::NAN] {
                let mut peak = 0.0f64;
                for k in 0..9_600 {
                    let x = 2.0 * (std::f64::consts::TAU * 220.0 * k as f64 / rate).sin();
                    let y = f.process(x, 0.0, 0.0, 0.0, gate);
                    if k >= 4_800 {
                        peak = peak.max(y.abs());
                    }
                }
                assert!(
                    peak < 1e-6,
                    "{rev:?} closed-gate ({gate}) bleed peak was {peak}"
                );
            }
        }
    }
}
