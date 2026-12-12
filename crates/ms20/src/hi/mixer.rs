//! The mixer at HI (KLM-127: SW-1 and SW-4, VCO 1 LEVEL and VCO 2 LEVEL, R75, R77, R90, R73,
//! R74 and IC8.a), with its load as the HI filter block sees it, written from its own equations.
//!
//! The network is linear: each selected waveform reaches its LEVEL pot through the source's own
//! resistance, each wiper drives R75 or R77 into IC8.a's summing node, R73 closes the loop, and
//! R90 (EXT SIGNAL IN, its jack's normal to ground) and R74 (the plus input to ground) complete it.
//! The op-amp is its macromodel's linear part (`models::opamp`): the input stage's `tanh` taken as
//! its slope `gm`, the internal node `x` with `Rx = a0 / gm` and `Cx = gm / (2 pi gbw)`, the unity
//! buffer and `rout` into the output, both inputs' bias currents; the clamps are left out (the
//! output stays far inside them at the voice's levels). The one capacitor `Cx` is the one state,
//! stepped by the trapezoidal rule (the bilinear transform of the network's own response), and
//! every other node is solved in closed form, so a panel change recomputes a handful of numbers
//! and allocates nothing. With J13 plugged, [`Mixer::external_signal`] adds the response
//! from the tip by superposition. For this branch the normal opens. The oscillator
//! terms retain its 0.1 ohm contact in series with R90 (a one ppm change in that
//! branch) so a silent patch leaves their samples unchanged.
//!
//! The sources. Where a source is a linear divider (VCO 1's and VCO 2's pulse outputs, R2 into R1
//! and R63 into R64 from the comparator's `rout`; VCO 1's triangle, R6 and R7; WHITE, R37 from
//! IC4.b), the mixer takes its open-circuit voltage and its Thevenin resistance from the parts.
//! Where it is not (each saw node, behind its JFET follower and coupling capacitor; the ring
//! modulator's output, behind its CMOS gate), the source's own model carries the mixer's load:
//! [`Mixer::source_loads`] gives the conductance each must add (`Shapers::set_saw_load`,
//! `Ring::set_load`), and the mixer takes that node's voltage as given.
//!
//! The load: on FILTER TYPE REV 1 the high-pass's input, R100 into R104 (C15 into the Korg35's
//! pin 5 is left out: R104 holds its end within millivolts of ground). The mixer's closed-loop
//! output impedance is a few ohms at most to 20 kHz, so the load moves `mixed` by about 1e-4 and
//! the mixer is solved apart from the high-pass, which takes `mixed` as its input
//! (`docs/work/rt-voice-audio-report.md` gives the figures). On REV 2 the KLM-307's C2 into its
//! high-pass core is left out (REV 2 has no HI filter model).

use crate::adapt::pot_halves;
use crate::calibration::Calibration;
use ms20_circuit::Panel;
use ms20_circuit::circuit::{self, Filters};
use ms20_circuit::devices as md;
use ms20_circuit::panel::{WaveformOne, WaveformTwo};
use ms20_circuit::part::{Kind, Part, Section};

/// The macromodel's input transconductance (`models::opamp`), S.
pub const OPAMP_GM: f64 = 1e-3;

/// How a source meets its LEVEL pot: through `ohms` from its open-circuit voltage, or as a node
/// whose own model carries the mixer's load (`carried`, through `ohms` of the mixer's own parts).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Source {
    pub ohms: f64,
    pub carried: bool,
}

/// The parts the mixer reads, each from the calibration's sections.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Parts {
    /// By `WaveformOne` (noise, pulse, saw, triangle) and `WaveformTwo` (ring, pulse, square, saw).
    pub one: [Source; 4],
    pub two: [Source; 4],
    pub vr13: f64,
    pub vr14: f64,
    pub r75: f64,
    pub r77: f64,
    /// R90 with its jack's normal contact.
    pub r90: f64,
    pub r73: f64,
    pub r74: f64,
    pub a0: f64,
    pub gbw: f64,
    pub rout: f64,
    pub ib: f64,
    pub sr: f64,
    pub sr_load: f64,
    /// The load at `mixed`, a conductance to ground (REV 1's R100 and R104; none on REV 2).
    pub g_load: f64,
}

fn find<'a>(parts: &'a [Part], name: &str) -> Result<&'a Part, String> {
    parts
        .iter()
        .find(|p| p.refdes == name)
        .ok_or_else(|| format!("missing {name}"))
}

fn ohms(parts: &[Part], name: &str) -> Result<f64, String> {
    match find(parts, name)?.kind {
        Kind::R(v) | Kind::Link(v) => Ok(v),
        _ => Err(format!("{name} is not a resistor")),
    }
}

fn pot(parts: &[Part], name: &str) -> Result<f64, String> {
    match find(parts, name)?.kind {
        Kind::Pot { r, .. } => Ok(r),
        _ => Err(format!("{name} is not a pot")),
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

fn par(a: f64, b: f64) -> f64 {
    a * b / (a + b)
}

const ONES: [WaveformOne; 4] = [
    WaveformOne::Noise,
    WaveformOne::Pulse,
    WaveformOne::Saw,
    WaveformOne::Triangle,
];
const TWOS: [WaveformTwo; 4] = [
    WaveformTwo::Ring,
    WaveformTwo::Pulse,
    WaveformTwo::Square,
    WaveformTwo::Saw,
];

fn index_one(w: WaveformOne) -> usize {
    ONES.iter().position(|&x| x == w).unwrap_or(0)
}

fn index_two(w: WaveformTwo) -> usize {
    TWOS.iter().position(|&x| x == w).unwrap_or(0)
}

impl Parts {
    /// The parts of `cal`'s mixer, its sources and its load.
    pub fn of(cal: &Calibration) -> Result<Parts, String> {
        Self::with_external(cal).map(|(parts, _)| parts)
    }

    fn with_external(cal: &Calibration) -> Result<(Parts, f64), String> {
        let section =
            |s: Section, panel: &Panel| circuit::section_with(s, panel, &cal.trims, cal.build);
        let base = Panel::default();
        let vco1 = section(Section::Vco1, &base)?;
        let vco2 = section(Section::Vco2, &base)?;
        let noise = section(Section::Noise, &base)?;
        let amp1 = opamp(&vco1, "IC2.a")?;
        let amp2 = opamp(&vco2, "IC6.a")?;
        // Each waveform's switch contact (and, for VCO 2's saw, any series resistor the build
        // adds), read from the mixer section built with that waveform selected.
        let mut one = [Source {
            ohms: 0.0,
            carried: false,
        }; 4];
        for (k, w) in ONES.into_iter().enumerate() {
            let m = section(
                Section::Mixer,
                &Panel {
                    waveform_one: w,
                    ..base
                },
            )?;
            let contact = ohms(&m, "SW-1.signal")?;
            one[k] = match w {
                WaveformOne::Noise => Source {
                    ohms: contact + ohms(&noise, "R37")?,
                    carried: false,
                },
                WaveformOne::Pulse => Source {
                    ohms: contact + par(ohms(&vco1, "R2")? + amp1.rout, ohms(&vco1, "R1")?),
                    carried: false,
                },
                WaveformOne::Saw => Source {
                    ohms: contact + ohms(&vco1, "R4")?,
                    carried: true,
                },
                WaveformOne::Triangle => Source {
                    ohms: contact + par(ohms(&vco1, "R6")?, ohms(&vco1, "R7")?),
                    carried: false,
                },
            };
        }
        let mut two = one;
        let mut mixer = Vec::new();
        for (k, w) in TWOS.into_iter().enumerate() {
            let m = section(
                Section::Mixer,
                &Panel {
                    waveform_two: w,
                    ..base
                },
            )?;
            let contact = ohms(&m, "SW-4.signal")?;
            two[k] = match w {
                WaveformTwo::Ring => Source {
                    ohms: contact,
                    carried: true,
                },
                WaveformTwo::Pulse | WaveformTwo::Square => Source {
                    ohms: contact + par(ohms(&vco2, "R63")? + amp2.rout, ohms(&vco2, "R64")?),
                    carried: false,
                },
                WaveformTwo::Saw => Source {
                    ohms: contact + ohms(&m, "SAW2_SERIES_REFERENCE").unwrap_or(0.0),
                    carried: true,
                },
            };
            mixer = m;
        }
        let amp = opamp(&mixer, "IC8.a")?;
        let (g_load, _) = match cal.build.filters {
            Filters::Korg35 => {
                let hp = section(Section::HighPass, &base)?;
                (1.0 / (ohms(&hp, "R100")? + ohms(&hp, "R104")?), 0.0)
            }
            Filters::Klm307 => (0.0, 0.0),
        };
        let r90 = ohms(&mixer, "R90")?;
        let parts = Parts {
            one,
            two,
            vr13: pot(&mixer, "VR13")?,
            vr14: pot(&mixer, "VR14")?,
            r75: ohms(&mixer, "R75")?,
            r77: ohms(&mixer, "R77")?,
            r90: r90 + ohms(&mixer, "J13.normal")?,
            r73: ohms(&mixer, "R73")?,
            r74: ohms(&mixer, "R74")?,
            a0: amp.a0,
            gbw: amp.gbw,
            rout: amp.rout,
            ib: amp.ib,
            sr: amp.sr,
            sr_load: amp.sr_load,
            g_load,
        };
        Ok((parts, 1.0 / r90))
    }
}

/// The network's closed form at one panel: each wiper branch's transfer from its source into the
/// summing node, the summing node's conductance, and the output's divider.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Form {
    iu: [f64; 2],
    /// The summing node's conductance with R73's share through the output taken out.
    s: f64,
    /// The output from the internal node and the summing node: `o = alpha x + beta s`.
    alpha: f64,
    beta: f64,
    /// Each carried source's load conductance (0 where the mixer takes a Thevenin source).
    load: [f64; 2],
}

/// J13's contribution to IC8.a, by superposition. The LEVEL pots load the
/// summing node even when the oscillators are silent. Both rendering qualities
/// use the same tip voltage and the same history, including during a crossfade.
#[derive(Debug, Clone, Default)]
struct External {
    g90: f64,
    dc: f64,
    scale: f64,
    bilinear_pole: Option<f64>,
    history: [f64; 5],
    connected: bool,
}

impl External {
    fn prepare(&mut self, f: &Form, pt: &Parts, gm: f64, gx: f64, gc: f64, h: f64) {
        // The plug opens the ground contact. Replace the normalled branch
        // (R90 + contact) by R90 alone, driven by the voltage at the tip.
        let s = f.s - 1.0 / pt.r90 + self.g90;
        let beta = f.beta / s;
        let g = gx + gm * f.alpha / (pt.r73 * s);
        // H(s) = beta*g90 - b/(1 + s*Cx/g). d is the pole's time
        // constant in samples (gc = 2*rate*Cx).
        let b = f.alpha * (1.0 + beta / pt.r73) * gm * self.g90 / (s * g);
        self.dc = beta * self.g90 - b;
        let d = 0.5 * gc / g;
        // At 64 kHz and above the audio band ends at or below 5/8 of Nyquist.
        (self.scale, self.bilinear_pole) = if h <= 1.0 / 64_000.0 {
            (0.5 * b, Some((1.0 - 2.0 * d) / (1.0 + 2.0 * d)))
        } else {
            (b * d, None)
        };
    }

    #[inline]
    fn step(&mut self, tip: Option<f64>) -> Option<f64> {
        let Some(v) = tip else {
            if self.connected {
                self.history.fill(0.0);
                self.connected = false;
            }
            return None;
        };
        self.connected = true;
        let v = if v.is_finite() && v.abs() >= 1e-30 {
            v.clamp(-15.0, 15.0)
        } else {
            0.0
        };
        let y = if let Some(pole) = self.bilinear_pole {
            // Bilinear high-pass contribution b*d*2(1-z^-1) /
            // ((1+2d) + (1-2d)z^-1), written as a difference of all-pass outputs.
            let a = Self::all_pass(&mut self.history[0], v, pole);
            self.dc * v + self.scale * (v - a)
        } else {
            // Here the bilinear derivative bends sharply in the audible band.
            // Approximate j*w in the first-order term b*d*j*w. For q=exp(-j*w)
            // and A=(2/3+q)/(1+2q/3), these real weights minimise
            // integral |sum c[k]*(A^(k+1)-1) - j*w|^2 dw/w on [0,0.91*pi]
            // (4096 equal midpoint intervals). No circuit data enter this fit.
            // Differencing preserves DC exactly. All five poles are at -2/3.
            const C: [f64; 5] = [
                -7.93744651634,
                7.06939695512,
                -5.84269767672,
                3.22142298196,
                -0.97113315407,
            ];
            let (mut a, mut derivative) = (v, 0.0);
            for (state, c) in self.history.iter_mut().zip(C) {
                a = Self::all_pass(state, a, 2.0 / 3.0);
                derivative += c * (a - v);
            }
            self.dc * v + self.scale * derivative
        };
        // Keep the voice's existing limit on external drive into the filters,
        // including previous-sample feedback from SIGNAL OUT.
        Some(y.clamp(-5.0, 5.0))
    }

    #[inline]
    fn all_pass(state: &mut f64, x: f64, a: f64) -> f64 {
        let y = a * x + *state;
        let next = x - a * y;
        *state = if next.abs() < 1e-30 { 0.0 } else { next };
        y
    }
}

/// The mixer at HI.
#[derive(Debug, Clone)]
pub struct Mixer {
    pub parts: Parts,
    h: f64,
    gm: f64,
    gx: f64,
    cx: f64,
    /// Cx companion conductance, shared by all three input branches.
    gc: f64,
    /// The plus input's voltage (R74 carrying its bias current).
    p: f64,
    form: Form,
    /// `x = k[0] + k[1] u1 + k[2] u2 + k[3] hx`.
    k: [f64; 4],
    /// Cx's trapezoidal history.
    hx: f64,
    /// The last step's summing node (for [`Mixer::input_stage`]).
    last_s: f64,
    external: External,
}

/// A complex number as (re, im), for the responses.
pub type C = (f64, f64);
fn cdiv(a: C, b: C) -> C {
    let d = b.0 * b.0 + b.1 * b.1;
    ((a.0 * b.0 + a.1 * b.1) / d, (a.1 * b.0 - a.0 * b.1) / d)
}

impl Mixer {
    /// The mixer of `cal` at `panel` (electrical fractions), stepped at `rate`, at rest with both
    /// inputs at zero.
    pub fn new(cal: &Calibration, panel: &Panel, rate: f64) -> Result<Mixer, String> {
        if !rate.is_finite() || rate <= 0.0 {
            return Err("invalid rate".into());
        }
        let (parts, g90) = Parts::with_external(cal)?;
        let gm = OPAMP_GM;
        let h = 1.0 / rate;
        let cx = gm / (2.0 * std::f64::consts::PI * parts.gbw);
        let mut m = Mixer {
            parts,
            h,
            gm,
            gx: gm / parts.a0,
            cx,
            gc: 2.0 / h * cx,
            p: -parts.ib * parts.r74,
            form: Form::default(),
            k: [0.0; 4],
            hx: 0.0,
            last_s: 0.0,
            external: External {
                g90,
                ..External::default()
            },
        };
        m.set_panel(panel)?;
        m.rest(0.0, 0.0);
        Ok(m)
    }

    /// The closed form at `panel`.
    fn form(&self, panel: &Panel) -> Result<Form, String> {
        let pt = &self.parts;
        let one = pt.one[index_one(panel.waveform_one)];
        let two = pt.two[index_two(panel.waveform_two)];
        let (u1, l1) = pot_halves(pt.vr13, panel.mixer_one)?;
        let (u2, l2) = pot_halves(pt.vr14, panel.mixer_two)?;
        let branch = |src: Source, up: f64, low: f64, r: f64| {
            let ga = 1.0 / (src.ohms + up);
            let gl = 1.0 / low;
            let g = 1.0 / r;
            let d = ga + gl + g;
            // Its conductance from the summing node to ground, its transfer from the source,
            // and the conductance the source sees with the summing node at ground.
            (g * (ga + gl) / d, g * ga / d, ga * (gl + g) / d)
        };
        let (t1, i1, g1) = branch(one, u1, l1, pt.r75);
        let (t2, i2, g2) = branch(two, u2, l2, pt.r77);
        let gro = 1.0 / pt.rout;
        let g73 = 1.0 / pt.r73;
        let d_o = gro + g73 + pt.g_load;
        let (alpha, beta) = (gro / d_o, g73 / d_o);
        Ok(Form {
            iu: [i1, i2],
            s: t1 + t2 + 1.0 / pt.r90 + g73 * (1.0 - beta),
            alpha,
            beta,
            load: [
                if one.carried { g1 } else { 0.0 },
                if two.carried { g2 } else { 0.0 },
            ],
        })
    }

    /// Applies `panel`'s waveforms and LEVELs (electrical fractions) at once, the state kept;
    /// allocates nothing.
    pub fn set_panel(&mut self, panel: &Panel) -> Result<(), String> {
        let f = self.form(panel)?;
        let gc = self.gc;
        let (gm, g73, ib) = (self.gm, 1.0 / self.parts.r73, self.parts.ib);
        // The internal node: x (gx + gc) = gm (p - s) + hx, with
        // s = (iu1 u1 + iu2 u2 - ib + g73 alpha x) / S.
        let kk = self.gx + gc + gm * g73 * f.alpha / f.s;
        self.k = [
            (gm * self.p + gm * ib / f.s) / kk,
            -gm * f.iu[0] / f.s / kk,
            -gm * f.iu[1] / f.s / kk,
            1.0 / kk,
        ];
        self.external
            .prepare(&f, &self.parts, gm, self.gx, gc, self.h);
        self.form = f;
        Ok(())
    }

    /// The conductance each selected source's own model must carry at its node (the saw nodes'
    /// `Shapers::set_saw_load`, the ring's `Ring::set_load`): 0 where the mixer takes the source's
    /// Thevenin resistance itself. The summing node is taken as ground (it sits within a
    /// thousandth of the output's swing of it).
    pub fn source_loads(&self) -> [f64; 2] {
        self.form.load
    }

    #[inline]
    fn summing(&self, x: f64, u1: f64, u2: f64) -> f64 {
        let f = &self.form;
        (f.iu[0] * u1 + f.iu[1] * u2 - self.parts.ib + f.alpha * x / self.parts.r73) / f.s
    }

    #[inline]
    fn outputs(&self, x: f64, u1: f64, u2: f64) -> f64 {
        self.form.alpha * x + self.form.beta * self.summing(x, u1, u2)
    }

    /// J13's contribution in volts at IC8.a. Add it to [`Mixer::step`] before
    /// DRIVE. Call once per frame, passing `None` for an unplugged jack.
    #[inline]
    pub fn external_signal(&mut self, tip: Option<f64>) -> Option<f64> {
        self.external.step(tip)
    }

    /// One step: `one` and `two` are the selected sources' voltages (open-circuit, or the carried
    /// node's); returns `mixed`.
    #[inline]
    pub fn step(&mut self, one: f64, two: f64) -> f64 {
        let k = &self.k;
        let x = k[0] + k[1] * one + k[2] * two + k[3] * self.hx;
        self.hx = 2.0 * self.gc * x - self.hx;
        let sum = self.summing(x, one, two);
        self.last_s = sum;
        self.form.alpha * x + self.form.beta * sum
    }

    /// The steady state with `one` and `two` held: `mixed`, and the state set to it.
    pub fn rest(&mut self, one: f64, two: f64) -> f64 {
        self.external_signal(None);
        let x = self.dc_x(one, two);
        self.hx = self.gc * x;
        self.last_s = self.summing(x, one, two);
        self.outputs(x, one, two)
    }

    fn dc_x(&self, one: f64, two: f64) -> f64 {
        let f = &self.form;
        let (gm, g73, ib) = (self.gm, 1.0 / self.parts.r73, self.parts.ib);
        (gm * self.p - gm * (f.iu[0] * one + f.iu[1] * two - ib) / f.s)
            / (self.gx + gm * g73 * f.alpha / f.s)
    }

    /// `mixed` with `one` and `two` held (the DC transfer).
    pub fn dc(&self, one: f64, two: f64) -> f64 {
        self.outputs(self.dc_x(one, two), one, two)
    }

    /// The response at `hz` from source `input` (0 or 1) to `mixed`: the circuit's own
    /// (`discrete` false) or this model's at its rate (the trapezoidal rule's, `discrete` true).
    pub fn response(&self, input: usize, hz: f64, discrete: bool) -> C {
        let f = &self.form;
        let (gm, g73) = (self.gm, 1.0 / self.parts.r73);
        let w = if discrete {
            2.0 / self.h * (std::f64::consts::PI * hz * self.h).tan()
        } else {
            std::f64::consts::TAU * hz
        };
        // x = -gm iu / (S (gx + j w Cx + gm g73 alpha / S)).
        let den = (self.gx + gm * g73 * f.alpha / f.s, w * self.cx);
        let x = cdiv((-gm * f.iu[input] / f.s, 0.0), den);
        let b = f.beta / f.s;
        (
            f.alpha * x.0 + b * (f.iu[input] + g73 * f.alpha * x.0),
            f.alpha * x.1 + b * g73 * f.alpha * x.1,
        )
    }

    /// The op-amp's input stage at the last step, `gm vd / imax` (its `tanh` is taken as its
    /// slope; the tests require this to stay small).
    pub fn input_stage(&self) -> f64 {
        let pt = &self.parts;
        let imax = pt.sr * self.cx * (1.0 + pt.rout / pt.sr_load);
        self.gm * (self.p - self.last_s) / imax
    }
}
