//! SPICE-to-neural correction of the HI filters' and the ESP's real-time output
//! (`docs/spice-neural.md`): a bounded, causal, knob-conditioned residual trained against
//! ngspice 47 on the lab's own benches, the Rust twin of `scripts/spice-neural/corrector.py`'s
//! `reference` (float64, within 1e-6 sample for sample).
//!
//! ```text
//! y[n] = rt[n] + B isru(r[n] / B)
//! r[n] = sum_j a_j rt[n-j] + sum_j b_j x[n-L-j] + g sum_i w2_i (isru(W1 u + b1)_i - isru(b1_i))
//! u    = [rt[n] / 4, rt[n-1] / 4, x[n-L] / 2]          (each clamped to +-8)
//! ```
//!
//! `rt` is the model's output, `x` the block's input, `L` the model's latency. The taps and the
//! gain come from a hypernet of the block's four knobs, evaluated in [`Corrector::set_knobs`]
//! (when a knob moves), never per sample. Trained at 48 kHz only: [`NeuralPath`] corrects only
//! at a 48 kHz host and the HI rate whose latency the corrector was trained with, and is the
//! model itself otherwise. No allocation after construction.

#![deny(unsafe_code)]

use super::neural_weights as nw;
use super::rev1::{Controls, Options, Rate, Read};
use crate::calibration::Calibration;
use ms20_circuit::Panel;
use ms20_circuit::circuit::Filters;

pub const K: usize = 16;
pub const NL_H: usize = 8;
pub const HYP_H: usize = 16;
pub const KNOBS: usize = 4;
pub const P_OUT: usize = 2 * K + 1;
const CLAMP: f64 = 8.0;
const INPUT_LIMIT: f64 = 1e3;
/// The history of `x`: the largest latency (63 samples) plus the taps, rounded up.
const XH: usize = 128;

/// One corrector's trained weights (generated into `neural_weights.rs` by
/// `scripts/spice-neural/export_rust.py`).
#[derive(Debug)]
pub struct Weights {
    /// The block's latency at 48 kHz the corrector was trained with, samples.
    pub latency: usize,
    /// The correction's bound `B`, volts.
    pub bound: f64,
    pub w1: [[f64; KNOBS]; HYP_H],
    pub b1: [f64; HYP_H],
    pub w2: [[f64; HYP_H]; HYP_H],
    pub b2: [f64; HYP_H],
    pub w3: [[f64; HYP_H]; P_OUT],
    pub b3: [f64; P_OUT],
    pub nl_w1: [[f64; 3]; NL_H],
    pub nl_b1: [f64; NL_H],
    pub nl_w2: [f64; NL_H],
}

/// Which block a corrector serves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Block {
    /// FILTER TYPE REV 1 (Korg35), SIGNAL OUT.
    Rev1,
    /// FILTER TYPE REV 2 (LM13600), SIGNAL OUT.
    Rev2,
    /// The ESP's AMP OUT.
    EspAmp,
    /// The ESP's band-pass OUT.
    EspBpf,
}

impl Block {
    pub fn weights(self) -> &'static Weights {
        match self {
            Block::Rev1 => &nw::REV1,
            Block::Rev2 => &nw::REV2,
            Block::EspAmp => &nw::ESP_AMP,
            Block::EspBpf => &nw::ESP_BPF,
        }
    }
}

#[inline(always)]
fn isru(v: f64) -> f64 {
    v / (1.0 + v * v).sqrt()
}

#[inline(always)]
fn limit(v: f64) -> f64 {
    // NaN becomes 0: a corrector never passes a NaN on.
    if v.is_nan() {
        0.0
    } else {
        v.clamp(-INPUT_LIMIT, INPUT_LIMIT)
    }
}

/// The corrector's state: its taps for the current knobs and its histories.
#[derive(Debug, Clone)]
pub struct Corrector {
    w: &'static Weights,
    a: [f64; K],
    b: [f64; K],
    g: f64,
    w2_eff: [f64; NL_H],
    rest: f64,
    rt_h: [f64; K],
    x_h: [f64; XH],
    x_pos: usize,
}

impl Corrector {
    pub fn new(block: Block, knobs: [f64; KNOBS]) -> Corrector {
        let w = block.weights();
        let mut c = Corrector {
            w,
            a: [0.0; K],
            b: [0.0; K],
            g: 0.0,
            w2_eff: [0.0; NL_H],
            rest: 0.0,
            rt_h: [0.0; K],
            x_h: [0.0; XH],
            x_pos: 0,
        };
        c.set_knobs(knobs);
        c
    }

    /// The four knobs (filters: HP CUTOFF, HP PEAK, LP CUTOFF, LP PEAK; ESP: SIGNAL LEVEL, LOW
    /// CUT, HIGH CUT, unused), each 0 to 1 (clamped; NaN as 0). Real-time safe.
    pub fn set_knobs(&mut self, knobs: [f64; KNOBS]) {
        let w = self.w;
        let mut k = [0.0; KNOBS];
        for (d, s) in k.iter_mut().zip(knobs) {
            *d = if s.is_nan() { 0.0 } else { s.clamp(0.0, 1.0) };
        }
        let mut h1 = [0.0; HYP_H];
        for (i, h) in h1.iter_mut().enumerate() {
            let mut acc = w.b1[i];
            for (wij, xj) in w.w1[i].iter().zip(k.iter()) {
                acc += wij * xj;
            }
            *h = acc.tanh();
        }
        let mut h2 = [0.0; HYP_H];
        for (i, h) in h2.iter_mut().enumerate() {
            let mut acc = w.b2[i];
            for (wij, xj) in w.w2[i].iter().zip(h1.iter()) {
                acc += wij * xj;
            }
            *h = acc.tanh();
        }
        let mut raw = [0.0; P_OUT];
        for (i, r) in raw.iter_mut().enumerate() {
            let mut acc = w.b3[i];
            for (wij, xj) in w.w3[i].iter().zip(h2.iter()) {
                acc += wij * xj;
            }
            *r = 0.1 * acc;
        }
        self.a.copy_from_slice(&raw[..K]);
        self.b.copy_from_slice(&raw[K..2 * K]);
        self.g = raw[2 * K];
        let mut rest = 0.0;
        for i in 0..NL_H {
            self.w2_eff[i] = self.g * w.nl_w2[i];
            rest += self.w2_eff[i] * isru(w.nl_b1[i]);
        }
        self.rest = rest;
    }

    /// Clears the histories (as at rest with no input).
    pub fn reset(&mut self) {
        self.rt_h = [0.0; K];
        self.x_h = [0.0; XH];
        self.x_pos = 0;
    }

    pub fn latency(&self) -> usize {
        self.w.latency
    }

    /// The corrected output for the block's input `x` and the model's output `rt` this sample.
    #[inline]
    pub fn process(&mut self, x: f64, rt: f64) -> f64 {
        let w = self.w;
        let l = w.latency;
        for j in (1..K).rev() {
            self.rt_h[j] = self.rt_h[j - 1];
        }
        self.rt_h[0] = limit(rt);
        self.x_pos = (self.x_pos + XH - 1) % XH;
        self.x_h[self.x_pos] = limit(x);
        let xd = |j: usize| self.x_h[(self.x_pos + l + j) % XH];
        let mut lin = 0.0;
        for j in 0..K {
            lin += self.a[j] * self.rt_h[j];
        }
        for j in 0..K {
            lin += self.b[j] * xd(j);
        }
        let u0 = (self.rt_h[0] / 4.0).clamp(-CLAMP, CLAMP);
        let u1 = (self.rt_h[1] / 4.0).clamp(-CLAMP, CLAMP);
        let u2 = (xd(0) / 2.0).clamp(-CLAMP, CLAMP);
        let mut nl = -self.rest;
        for i in 0..NL_H {
            let pre = w.nl_w1[i][0] * u0 + w.nl_w1[i][1] * u1 + w.nl_w1[i][2] * u2 + w.nl_b1[i];
            nl += self.w2_eff[i] * isru(pre);
        }
        let q = (lin + nl) / w.bound;
        self.rt_h[0] + w.bound * isru(q)
    }
}

/// A HI filter path (REV 1 or REV 2, SIGNAL OUT) followed by its corrector, at a 48 kHz host.
#[derive(Debug)]
pub enum NeuralPath {
    Rev1(Box<super::rev1::Path>, Option<Corrector>),
    Rev2(Box<super::rev2::Path>, Option<Corrector>),
}

impl NeuralPath {
    /// The path for `cal`'s filter type with its corrector when the host is 48 kHz and the HI
    /// rate's latency is the corrector's; the path alone otherwise.
    pub fn on(
        cal: Calibration,
        host: f64,
        panel: &Panel,
        controls: Controls,
    ) -> Result<NeuralPath, String> {
        let knobs = [
            panel.high_pass.cutoff,
            panel.high_pass.peak,
            panel.low_pass.cutoff,
            panel.low_pass.peak,
        ];
        let make = |block: Block, latency: f64| {
            let c = Corrector::new(block, knobs);
            (host == 48_000.0 && latency == c.latency() as f64).then_some(c)
        };
        Ok(if cal.build.filters == Filters::Klm307 {
            let p = super::rev2::Path::on(
                cal,
                Read::SignalOut,
                host,
                Rate::Hi,
                panel,
                controls,
                Options::DEFAULT,
            )?;
            let c = make(Block::Rev2, p.latency());
            NeuralPath::Rev2(Box::new(p), c)
        } else {
            let p = super::rev1::Path::on(
                cal,
                Read::SignalOut,
                host,
                Rate::Hi,
                panel,
                controls,
                Options::DEFAULT,
            )?;
            let c = make(Block::Rev1, p.latency());
            NeuralPath::Rev1(Box::new(p), c)
        })
    }

    /// Whether the corrector is active (a 48 kHz host at the trained latency).
    pub fn corrected(&self) -> bool {
        match self {
            NeuralPath::Rev1(_, c) => c.is_some(),
            NeuralPath::Rev2(_, c) => c.is_some(),
        }
    }

    /// The path's latency, samples (the corrector adds none).
    pub fn latency(&self) -> f64 {
        match self {
            NeuralPath::Rev1(p, _) => p.latency(),
            NeuralPath::Rev2(p, _) => p.latency(),
        }
    }

    #[inline]
    pub fn process(&mut self, x: f64) -> f64 {
        match self {
            NeuralPath::Rev1(p, c) => {
                let y = p.process(x);
                c.as_mut().map_or(y, |c| c.process(x, y))
            }
            NeuralPath::Rev2(p, c) => {
                let y = p.process(x);
                c.as_mut().map_or(y, |c| c.process(x, y))
            }
        }
    }
}
