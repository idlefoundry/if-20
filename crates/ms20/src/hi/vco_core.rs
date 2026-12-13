//! A VCO core in real time (D116): the ramp in closed form between resets, its threshold's
//! crossing found within the sample, and the reset as an event read from a prepared map.
//!
//! Between resets the converter's current `i` charges the ramp's capacitance (C2 or C11 with
//! the junctions on the ramp node), so the ramp falls at `i / c` exactly. When it reaches the
//! map's threshold the reset happens at once in time: the ramp jumps to where the circuit's
//! ramp returns to its linear fall (`end`) less what it has fallen in the event's duration. The
//! map ([`CoreMap`]) gives the threshold, the event's duration and the effective capacitance at
//! each current, from the offline device-level solve of the reset network
//! ([`super::vco_prep`]); its jump instant is placed so the ideal sawtooth's area over the
//! reset equals the circuit's, so the reset's sub-microsecond shape is represented by its timing
//! and its area (as the CA-72's core represents its own).
//!
//! The jump is band-limited at the output rate by a windowed-sinc step ([`Blep`]) placed at its
//! exact instant, with no oversampling; the output is delayed by [`Blep::LATENCY`] samples
//! (32, 0.67 ms at 48 kHz).
//!
//! The map holds for a steady current; under a current that changes the floating nodes' slow
//! recovery (Q3's base, Q4's base) is that of the current at the crossing. No solve of the reset
//! network runs while playing; nothing here allocates after construction.

use super::vco_prep::{self, Boundary, Net, Tolerance};
use crate::calibration::Calibration;
use ms20_circuit::part::Section;
use std::sync::{Arc, Mutex, OnceLock};

/// The map's currents, A: from about 2.7 Hz to about 10.5 kHz of the core's pitch (the offline
/// solve's core stops, latched, at 650 uA).
pub const I_MIN: f64 = 0.1e-6;
pub const I_MAX: f64 = 4e-4;
/// Map entries an octave of current.
pub const PER_OCTAVE: usize = 3;

/// One entry of the map at a current.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Entry {
    /// The ideal jump's threshold, V.
    pub threshold: f64,
    /// From the ideal jump to the ramp's return to its linear fall at [`vco_prep::EVENT_OUT`], s.
    pub event: f64,
    /// The ramp's effective capacitance between resets, F.
    pub capacitance: f64,
}

/// The prepared reset map of one core, over ln(current).
#[derive(Debug, Clone, PartialEq)]
pub struct CoreMap {
    pub section: Section,
    pub boundary: Boundary,
    ln_i0: f64,
    step: f64,
    pub entries: Vec<Entry>,
    /// Each entry's event charge (its duration times its current), C: what is interpolated.
    charges: Vec<f64>,
    /// The voltage at which the ramp returns to its linear fall, V.
    pub end: f64,
    /// Each entry's reset waveform (`vco_prep::Cycle::shape`), when prepared.
    pub shapes: Vec<[f64; vco_prep::SHAPE]>,
}

/// The offline solve's settings for the map: the convergence study's tolerance (a tenth of
/// [`Tolerance::DEFAULT`]), periods agreeing within 1e-9, at most 16 cycles.
pub const MAP_TOLERANCE: Tolerance = Tolerance {
    abs: 1e-7,
    rel: 1e-7,
    max_share: 1.0 / 4000.0,
};

type CoreMapCache = Mutex<Vec<((Section, Calibration, Boundary), Arc<CoreMap>)>>;

impl CoreMap {
    /// The currents of the map's entries.
    pub fn currents() -> Vec<f64> {
        let n = (libm::log2(I_MAX / I_MIN) * PER_OCTAVE as f64).ceil() as usize;
        (0..=n)
            .map(|k| I_MIN * libm::exp2(k as f64 / PER_OCTAVE as f64))
            .collect()
    }

    /// Solves the reset network at every entry's current (off the audio thread; a few seconds,
    /// on as many threads as the machine offers).
    pub fn prepare(section: Section, cal: &Calibration) -> Result<Self, String> {
        Self::prepare_at(section, cal, Boundary::Reset)
    }

    /// As [`CoreMap::prepare`], the network at `boundary`.
    pub fn prepare_at(
        section: Section,
        cal: &Calibration,
        boundary: Boundary,
    ) -> Result<Self, String> {
        let net = Net::at(section, cal, boundary)?;
        let currents = Self::currents();
        let cycles: Vec<Result<vco_prep::Cycle, String>> = {
            let next = Mutex::new(0usize);
            let out = Mutex::new(vec![None; currents.len()]);
            let threads = std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(1)
                .clamp(1, 8);
            std::thread::scope(|s| {
                for _ in 0..threads {
                    s.spawn(|| {
                        loop {
                            let k = {
                                let mut n = next.lock().expect("map lock");
                                let k = *n;
                                *n += 1;
                                k
                            };
                            if k >= currents.len() {
                                break;
                            }
                            let c = vco_prep::cycle(&net, currents[k], MAP_TOLERANCE, 1e-9, 16);
                            out.lock().expect("map lock")[k] = Some(c);
                        }
                    });
                }
            });
            out.into_inner()
                .map_err(|_| "map lock poisoned")?
                .into_iter()
                .map(|c| c.unwrap_or_else(|| Err("missing map entry".into())))
                .collect()
        };
        let mut entries = Vec::with_capacity(cycles.len());
        let mut shapes = Vec::with_capacity(cycles.len());
        for c in cycles {
            let c = c?;
            if c.stats.capped != 0 {
                return Err("a map solve capped".into());
            }
            entries.push(Entry {
                threshold: c.threshold,
                event: c.event,
                capacitance: c.capacitance,
            });
            shapes.push(c.shape);
        }
        if shapes.iter().flatten().any(|v| !v.is_finite()) {
            return Err("a reset waveform is not finite".into());
        }
        let mut map = Self::from_entries(section, boundary, entries)?;
        map.shapes = shapes;
        Ok(map)
    }

    /// A map from its entries at [`CoreMap::currents`] (as [`CoreMap::prepare`] makes them).
    pub fn from_entries(
        section: Section,
        boundary: Boundary,
        entries: Vec<Entry>,
    ) -> Result<Self, String> {
        if entries.len() != Self::currents().len()
            || entries.iter().any(|e| {
                !(e.threshold.is_finite()
                    && e.event.is_finite()
                    && e.capacitance.is_finite()
                    && e.capacitance > 0.0
                    && e.threshold < vco_prep::EVENT_IN)
            })
        {
            return Err("invalid core map".into());
        }
        let (ln_i0, step) = (libm::log(I_MIN), std::f64::consts::LN_2 / PER_OCTAVE as f64);
        let charges = entries
            .iter()
            .enumerate()
            .map(|(n, e)| e.event * libm::exp(ln_i0 + n as f64 * step))
            .collect();
        Ok(Self {
            section,
            boundary,
            ln_i0,
            step,
            entries,
            charges,
            end: vco_prep::EVENT_OUT,
            shapes: Vec::new(),
        })
    }

    /// One map per section and calibration a process, prepared on first use (at [`Boundary::Reset`]).
    pub fn shared(section: Section, cal: &Calibration) -> Result<Arc<CoreMap>, String> {
        Self::shared_at(section, cal, Boundary::Reset)
    }

    fn shared_cache() -> &'static CoreMapCache {
        static MAPS: OnceLock<CoreMapCache> = OnceLock::new();
        MAPS.get_or_init(|| Mutex::new(Vec::new()))
    }

    /// Installs a precomputed core map into the process-wide cache.
    pub(super) fn install_shared_at(
        section: Section,
        cal: &Calibration,
        boundary: Boundary,
        m: Arc<CoreMap>,
    ) -> Result<(), String> {
        let mut maps = Self::shared_cache()
            .lock()
            .map_err(|_| "core maps poisoned")?;
        let key = (section, *cal, boundary);
        if let Some(entry) = maps.iter_mut().find(|(k, _)| *k == key) {
            entry.1 = m;
        } else {
            maps.push((key, m));
        }
        Ok(())
    }

    pub(super) fn encode(&self, out: &mut Vec<u8>) {
        use super::precomputed as pc;
        pc::put_f64(out, self.ln_i0);
        pc::put_f64(out, self.step);
        pc::put_f64(out, self.end);
        pc::put_u32(out, self.entries.len() as u32);
        for e in &self.entries {
            pc::put_f64(out, e.threshold);
            pc::put_f64(out, e.event);
            pc::put_f64(out, e.capacitance);
        }
        pc::put_f64_slice(out, &self.charges);
        pc::put_u32(out, self.shapes.len() as u32);
        for sh in &self.shapes {
            for &v in sh {
                pc::put_f64(out, v);
            }
        }
    }

    pub(super) fn decode(
        section: Section,
        boundary: Boundary,
        cur: &mut &[u8],
    ) -> Result<Self, String> {
        use super::precomputed as pc;
        let ln_i0 = pc::get_f64(cur)?;
        let step = pc::get_f64(cur)?;
        let end = pc::get_f64(cur)?;
        let n_entries = pc::get_u32(cur)? as usize;
        let mut entries = Vec::with_capacity(n_entries);
        for _ in 0..n_entries {
            entries.push(Entry {
                threshold: pc::get_f64(cur)?,
                event: pc::get_f64(cur)?,
                capacitance: pc::get_f64(cur)?,
            });
        }
        let charges = pc::get_f64_vec(cur)?;
        let n_shapes = pc::get_u32(cur)? as usize;
        let mut shapes = Vec::with_capacity(n_shapes);
        for _ in 0..n_shapes {
            let mut sh = [0.0; vco_prep::SHAPE];
            for v in &mut sh {
                *v = pc::get_f64(cur)?;
            }
            shapes.push(sh);
        }
        Ok(Self {
            section,
            boundary,
            ln_i0,
            step,
            entries,
            charges,
            end,
            shapes,
        })
    }

    /// As [`CoreMap::shared`], the network at `boundary`.
    pub fn shared_at(
        section: Section,
        cal: &Calibration,
        boundary: Boundary,
    ) -> Result<Arc<CoreMap>, String> {
        let mut maps = Self::shared_cache()
            .lock()
            .map_err(|_| "core maps poisoned")?;
        let key = (section, *cal, boundary);
        if let Some((_, m)) = maps.iter().find(|(k, _)| *k == key) {
            return Ok(m.clone());
        }
        let m = Arc::new(CoreMap::prepare_at(section, cal, boundary)?);
        maps.push((key, m.clone()));
        Ok(m)
    }

    /// The entry at current `i`: Catmull-Rom in ln(i) of the threshold, the capacitance and the
    /// event's charge (its duration times the current, nearly constant where the duration goes
    /// as 1 / i); held at the ends.
    #[inline]
    pub fn at(&self, i: f64) -> Entry {
        let i = i.clamp(I_MIN, I_MAX);
        self.at_ln(i, i.ln())
    }

    /// As [`CoreMap::at`], using a caller-supplied `ln_i = ln(i)` when `i` is in `[I_MIN, I_MAX]`
    /// to avoid a redundant `ln()` right after `vco_expo::Table`'s `exp()`.
    #[inline]
    pub(crate) fn at_ln(&self, i: f64, ln_i: f64) -> Entry {
        let e = &self.entries;
        let len = e.len();
        let (i, ln_i) = if i < I_MIN {
            (I_MIN, self.ln_i0)
        } else if i > I_MAX {
            (I_MAX, I_MAX.ln())
        } else {
            (i, ln_i)
        };
        let x = ((ln_i - self.ln_i0) / self.step).clamp(0.0, (len - 1) as f64);
        let k = (x as usize).min(len - 2);
        let f = x - k as f64;
        let (e0, e1, e2, e3, q0, q1, q2, q3) = if k >= 1 && k + 2 < len {
            let q = &self.charges;
            (
                e[k - 1],
                e[k],
                e[k + 1],
                e[k + 2],
                q[k - 1],
                q[k],
                q[k + 1],
                q[k + 2],
            )
        } else {
            let idx = |j: isize| (k as isize + j).clamp(0, len as isize - 1) as usize;
            let (i0, i1, i2, i3) = (idx(-1), idx(0), idx(1), idx(2));
            let q = &self.charges;
            (e[i0], e[i1], e[i2], e[i3], q[i0], q[i1], q[i2], q[i3])
        };
        Entry {
            threshold: catmull_rom(e0.threshold, e1.threshold, e2.threshold, e3.threshold, f),
            event: catmull_rom(q0, q1, q2, q3, f) / i,
            capacitance: catmull_rom(
                e0.capacitance,
                e1.capacitance,
                e2.capacitance,
                e3.capacitance,
                f,
            ),
        }
    }

    /// The reset waveform at current `i` (linear in ln(i) between entries; zeros when the map
    /// has none).
    pub fn shape_at(&self, i: f64) -> [f64; vco_prep::SHAPE] {
        let n = self.shapes.len();
        if n < 2 {
            return [0.0; vco_prep::SHAPE];
        }
        let i = i.clamp(I_MIN, I_MAX);
        let x = ((i.ln() - self.ln_i0) / self.step).clamp(0.0, (n - 1) as f64);
        let k = (x as usize).min(n - 2);
        let f = x - k as f64;
        let mut out = [0.0; vco_prep::SHAPE];
        for (j, o) in out.iter_mut().enumerate() {
            *o = self.shapes[k][j] * (1.0 - f) + self.shapes[k + 1][j] * f;
        }
        out
    }

    /// The core's period at a steady current, s.
    pub fn period(&self, i: f64) -> f64 {
        let e = self.at(i);
        (self.end - e.threshold) * e.capacitance / i + e.event
    }
}

type TransposedTable = [[f64; Blep::TAPS]; Blep::PHASES + 1];

#[inline(always)]
fn blep_add_slice(
    acc: &mut [f64],
    t0: &[f64],
    t1: &[f64],
    w1: f64,
    w: f64,
    height: f64,
    sub_one: bool,
) {
    if sub_one {
        for ((a, &x0), &x1) in acc.iter_mut().zip(t0).zip(t1) {
            *a += height * (x0 * w1 + x1 * w - 1.0);
        }
    } else {
        for ((a, &x0), &x1) in acc.iter_mut().zip(t0).zip(t1) {
            *a += height * (x0 * w1 + x1 * w);
        }
    }
}

#[inline(always)]
fn blamp_add_first(acc: &mut [f64], t0: &[f64], t1: &[f64], w1: f64, w: f64, scale: f64) {
    for ((a, &x0), &x1) in acc.iter_mut().zip(t0).zip(t1) {
        *a += scale * (x0 * w1 + x1 * w);
    }
}

#[inline(always)]
#[allow(clippy::too_many_arguments)]
fn blamp_add_second(
    acc: &mut [f64],
    t0: &[f64],
    t1: &[f64],
    base_k: usize,
    d: f64,
    half: f64,
    w1: f64,
    w: f64,
    scale: f64,
) {
    for (i, ((a, &x0), &x1)) in acc.iter_mut().zip(t0).zip(t1).enumerate() {
        let b = x0 * w1 + x1 * w;
        let r = b - ((base_k + i) as f64 + d - half);
        *a += scale * r;
    }
}

/// A band-limited step: a Kaiser-windowed sinc integrated, tabulated at [`Blep::PHASES`] phases a
/// sample and interpolated linearly between them; the ideal step is subtracted exactly at each
/// sample (interpolating the residual itself across its jump at the instant left spurs at -59 dB).
#[derive(Debug, Clone)]
pub struct Blep {
    /// Phase-major transposed table `[phase][tap]` so each step reads two contiguous 64-tap rows.
    table: Arc<TransposedTable>,
    acc: [f64; Blep::TAPS],
    at: usize,
}

impl Blep {
    pub const TAPS: usize = 64;
    pub const LATENCY: usize = Self::TAPS / 2;
    pub const PHASES: usize = 256;
    /// The sinc's cutoff as a share of the sample rate, and the window's Kaiser beta: flat to
    /// 20 kHz at 48 kHz (0.000 dB), -99 dB from 26 kHz, so what folds below 20 kHz is at most
    /// -104 dB. The first choice (32 taps, 0.45, 9) fell 0.18 dB at 18.8 kHz and 1.07 dB at
    /// 19.9 kHz.
    pub const CUTOFF: f64 = 0.49;
    pub const BETA: f64 = 10.0;

    fn table() -> Arc<Vec<f64>> {
        static TABLE: OnceLock<Arc<Vec<f64>>> = OnceLock::new();
        TABLE
            .get_or_init(|| {
                let n = Self::TAPS * Self::PHASES;
                let bessel = |x: f64| {
                    let (mut s, mut t) = (1.0, 1.0);
                    for k in 1..40 {
                        t *= (x / (2.0 * k as f64)) * (x / (2.0 * k as f64));
                        s += t;
                    }
                    s
                };
                let half = (Self::TAPS / 2) as f64;
                let mut impulse = vec![0.0; n + 1];
                for (j, v) in impulse.iter_mut().enumerate() {
                    let t = j as f64 / Self::PHASES as f64 - half;
                    let r = t / half;
                    let w = if r.abs() <= 1.0 {
                        bessel(Self::BETA * (1.0 - r * r).sqrt()) / bessel(Self::BETA)
                    } else {
                        0.0
                    };
                    let x = 2.0 * Self::CUTOFF * t;
                    let sinc = if x == 0.0 {
                        1.0
                    } else {
                        libm::sin(std::f64::consts::PI * x) / (std::f64::consts::PI * x)
                    };
                    *v = 2.0 * Self::CUTOFF * sinc * w;
                }
                // Integrate (trapezoid) and normalise to a unit step.
                let mut step = vec![0.0; n + 1];
                for j in 1..=n {
                    step[j] =
                        step[j - 1] + 0.5 * (impulse[j] + impulse[j - 1]) / Self::PHASES as f64;
                }
                let total = step[n];
                step.iter_mut().for_each(|v| *v /= total);
                Arc::new(step)
            })
            .clone()
    }

    fn transposed_table() -> Arc<TransposedTable> {
        static TRANSPOSED: OnceLock<Arc<TransposedTable>> = OnceLock::new();
        TRANSPOSED
            .get_or_init(|| {
                let flat = Self::table();
                let mut rows = vec![[0.0; Self::TAPS]; Self::PHASES + 1];
                for p in 0..=Self::PHASES {
                    for k in 0..Self::TAPS {
                        rows[p][k] = flat[k * Self::PHASES + p];
                    }
                }
                let boxed: Box<TransposedTable> = rows
                    .into_boxed_slice()
                    .try_into()
                    .expect("exact PHASES + 1 length");
                Arc::from(boxed)
            })
            .clone()
    }

    pub fn new() -> Self {
        Self {
            table: Self::transposed_table(),
            acc: [0.0; Self::TAPS],
            at: 0,
        }
    }

    /// A step of `height` at `frac` of the sample now being made (0 its start, 1 its end;
    /// the sample is the value at its end).
    #[inline]
    pub fn step(&mut self, height: f64, frac: f64) {
        self.step_fast(height, frac);
    }

    /// As [`Blep::step`], the table's phase found once for all the taps (the ring modulator's
    /// edges): the same table and interpolation, equal to within rounding.
    #[inline]
    pub fn step_fast(&mut self, height: f64, frac: f64) {
        let d = (1.0 - frac).clamp(0.0, 1.0);
        let base = d * Self::PHASES as f64;
        let (j0, w) = if base >= Self::PHASES as f64 {
            (Self::PHASES - 1, 1.0)
        } else {
            let j0 = base as usize;
            (j0, base - j0 as f64)
        };
        let w1 = 1.0 - w;
        let t0 = &self.table[j0];
        let t1 = &self.table[j0 + 1];
        let at = self.at & (Self::TAPS - 1);
        let (lo, hi) = self.acc.split_at_mut(at);
        let split = Self::TAPS - at;
        if split >= Self::LATENCY {
            blep_add_slice(
                &mut hi[..Self::LATENCY],
                &t0[..Self::LATENCY],
                &t1[..Self::LATENCY],
                w1,
                w,
                height,
                false,
            );
            blep_add_slice(
                &mut hi[Self::LATENCY..],
                &t0[Self::LATENCY..split],
                &t1[Self::LATENCY..split],
                w1,
                w,
                height,
                true,
            );
            blep_add_slice(lo, &t0[split..], &t1[split..], w1, w, height, true);
        } else {
            let rem = Self::LATENCY - split;
            blep_add_slice(hi, &t0[..split], &t1[..split], w1, w, height, false);
            blep_add_slice(
                &mut lo[..rem],
                &t0[split..Self::LATENCY],
                &t1[split..Self::LATENCY],
                w1,
                w,
                height,
                false,
            );
            blep_add_slice(
                &mut lo[rem..],
                &t0[Self::LATENCY..],
                &t1[Self::LATENCY..],
                w1,
                w,
                height,
                true,
            );
        }
    }

    /// The correction for the sample now made; advances to the next.
    #[inline]
    pub fn take(&mut self) -> f64 {
        let at = self.at & (Self::TAPS - 1);
        let v = self.acc[at];
        self.acc[at] = 0.0;
        self.at = (at + 1) & (Self::TAPS - 1);
        v
    }

    pub fn clear(&mut self) {
        self.acc = [0.0; Self::TAPS];
    }
}

impl Default for Blep {
    fn default() -> Self {
        Self::new()
    }
}

/// A band-limited ramp (a change of slope): [`Blep`]'s step integrated, with the same taps,
/// latency and phases, its ideal kink subtracted exactly at each sample.
#[derive(Debug, Clone)]
pub struct Blamp {
    table: Arc<TransposedTable>,
    acc: [f64; Blep::TAPS],
    at: usize,
    dt: f64,
}

impl Blamp {
    fn table() -> Arc<TransposedTable> {
        static TABLE: OnceLock<Arc<TransposedTable>> = OnceLock::new();
        TABLE
            .get_or_init(|| {
                let step = Blep::table();
                // The running integral in samples (trapezoid).
                let mut ramp = vec![0.0; step.len()];
                for j in 1..step.len() {
                    ramp[j] = ramp[j - 1] + 0.5 * (step[j] + step[j - 1]) / Blep::PHASES as f64;
                }
                let mut rows = vec![[0.0; Blep::TAPS]; Blep::PHASES + 1];
                for p in 0..=Blep::PHASES {
                    for k in 0..Blep::TAPS {
                        rows[p][k] = ramp[k * Blep::PHASES + p];
                    }
                }
                let boxed: Box<TransposedTable> = rows
                    .into_boxed_slice()
                    .try_into()
                    .expect("exact PHASES + 1 length");
                Arc::from(boxed)
            })
            .clone()
    }

    /// At `rate` (the slope is per second).
    pub fn new(rate: f64) -> Self {
        Self {
            table: Self::table(),
            acc: [0.0; Blep::TAPS],
            at: 0,
            dt: 1.0 / rate,
        }
    }

    /// A change of slope of `slope` (V/s) at `frac` of the sample now being made.
    #[inline]
    pub fn kink(&mut self, slope: f64, frac: f64) {
        let d = (1.0 - frac).clamp(0.0, 1.0);
        let half = Blep::LATENCY as f64;
        let scale = slope * self.dt;
        let base = d * Blep::PHASES as f64;
        let (j0, w) = if base >= Blep::PHASES as f64 {
            (Blep::PHASES - 1, 1.0)
        } else {
            let j0 = base as usize;
            (j0, base - j0 as f64)
        };
        let w1 = 1.0 - w;
        let t0 = &self.table[j0];
        let t1 = &self.table[j0 + 1];
        let at = self.at & (Blep::TAPS - 1);
        let (lo, hi) = self.acc.split_at_mut(at);
        let split = Blep::TAPS - at;
        if split >= Blep::LATENCY {
            blamp_add_first(
                &mut hi[..Blep::LATENCY],
                &t0[..Blep::LATENCY],
                &t1[..Blep::LATENCY],
                w1,
                w,
                scale,
            );
            blamp_add_second(
                &mut hi[Blep::LATENCY..],
                &t0[Blep::LATENCY..split],
                &t1[Blep::LATENCY..split],
                Blep::LATENCY,
                d,
                half,
                w1,
                w,
                scale,
            );
            blamp_add_second(lo, &t0[split..], &t1[split..], split, d, half, w1, w, scale);
        } else {
            let rem = Blep::LATENCY - split;
            blamp_add_first(hi, &t0[..split], &t1[..split], w1, w, scale);
            blamp_add_first(
                &mut lo[..rem],
                &t0[split..Blep::LATENCY],
                &t1[split..Blep::LATENCY],
                w1,
                w,
                scale,
            );
            blamp_add_second(
                &mut lo[rem..],
                &t0[Blep::LATENCY..],
                &t1[Blep::LATENCY..],
                Blep::LATENCY,
                d,
                half,
                w1,
                w,
                scale,
            );
        }
    }

    /// The correction for the sample now made; advances to the next.
    #[inline]
    pub fn take(&mut self) -> f64 {
        let at = self.at & (Blep::TAPS - 1);
        let v = self.acc[at];
        self.acc[at] = 0.0;
        self.at = (at + 1) & (Blep::TAPS - 1);
        v
    }
}

/// The ideal ramp over the last sample (for the shapers' comparators): it starts at `v0` and
/// falls at `slope` V/s; at each of `resets[..count]` (fractions of the sample) it has reached
/// `threshold` and jumps to `top`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Segment {
    pub v0: f64,
    pub slope: f64,
    pub threshold: f64,
    pub top: f64,
    pub resets: [f64; 4],
    /// Ramp voltage immediately before each reset (`threshold` for natural resets, or exact
    /// pre-reset ramp voltage on external hard sync).
    pub reset_from: [f64; 4],
    pub count: usize,
    /// The event's duration after the ideal jump, s.
    pub event: f64,
}

/// One core in real time.
#[derive(Debug, Clone)]
pub struct Core {
    map: Arc<CoreMap>,
    dt: f64,
    /// The ideal ramp's voltage at the end of the last sample, V.
    v: f64,
    /// The ideal ramp delayed by the band-limiting's latency.
    delay: [f64; Blep::LATENCY + 1],
    at: usize,
    blep: Blep,
    /// The last current and its entry, and its reset waveform (refreshed lazily when a reset
    /// window needs it).
    last: (f64, Entry),
    shape: [f64; vco_prep::SHAPE],
    shape_dirty: bool,
    /// Resets so far, and the latest's time in samples since the start (fractional, the end of
    /// sample 0 at 1.0).
    pub resets: u64,
    pub last_reset: f64,
    samples: u64,
    segment: Segment,
    /// The ideal ramp delayed by the latency, as in the last output.
    delayed: f64,
}

impl Core {
    pub fn new(map: Arc<CoreMap>, rate: f64) -> Result<Self, String> {
        if !(super::MIN_SAMPLE_RATE..=super::MAX_SAMPLE_RATE).contains(&rate) {
            return Err(format!("unsupported core sample rate {rate} Hz"));
        }
        let e = map.at(1e-6);
        let v = map.end;
        let shape = map.shape_at(1e-6);
        Ok(Self {
            last: (1e-6, e),
            shape,
            shape_dirty: false,
            map,
            dt: 1.0 / rate,
            v,
            delay: [v; Blep::LATENCY + 1],
            at: 0,
            blep: Blep::new(),
            resets: 0,
            last_reset: f64::NAN,
            samples: 0,
            segment: Segment::default(),
            delayed: v,
        })
    }

    pub fn map(&self) -> &CoreMap {
        &self.map
    }

    /// The current of the last sample, A.
    pub fn current(&self) -> f64 {
        self.last.0
    }

    /// The ideal ramp now (not band-limited, not delayed), V.
    pub fn ramp(&self) -> f64 {
        self.v
    }

    /// The ideal ramp delayed by [`Blep::LATENCY`] samples, the part of the last output that is
    /// not the band-limited steps.
    pub fn delayed(&self) -> f64 {
        self.delayed
    }

    /// The real ramp through a reset less the falling line it leaves at the ideal jump, at
    /// [`vco_prep::SHAPE`] even instants from [`vco_prep::SHAPE_PRE`] before the jump to
    /// [`vco_prep::SHAPE_POST`] after it.
    pub fn shape(&self) -> &[f64; vco_prep::SHAPE] {
        &self.shape
    }

    /// Returns the reset waveform at the core's current `self.current()`, computing it lazily
    /// only when a reset window actually needs it.
    #[inline]
    pub fn shape_now(&self) -> [f64; vco_prep::SHAPE] {
        if self.shape_dirty && !self.map.shapes.is_empty() {
            self.map.shape_at(self.last.0)
        } else {
            self.shape
        }
    }

    /// The ideal ramp over the last sample (not delayed).
    pub fn segment(&self) -> &Segment {
        &self.segment
    }

    /// One output sample at the converter's current `i` (A, held through the sample): the
    /// band-limited ramp, delayed by [`Blep::LATENCY`] samples. A current outside the map
    /// is held at its ends; NaN reads as the smallest.
    #[inline]
    pub fn tick(&mut self, i: f64) -> f64 {
        let i = if i.is_nan() {
            I_MIN
        } else {
            i.clamp(I_MIN, I_MAX)
        };
        if i != self.last.0 {
            self.last = (i, self.map.at(i));
            self.shape_dirty = true;
        }
        self.tick_inner(i)
    }

    /// Like [`Core::tick`], accepting precomputed `ln_i = ln(i)` from `vco_expo::Table`.
    #[inline]
    pub(crate) fn tick_with_ln(&mut self, i: f64, ln_i: f64) -> f64 {
        let (i, ln_i) = if i.is_nan() || i < I_MIN {
            (I_MIN, self.map.ln_i0)
        } else if i > I_MAX {
            (I_MAX, I_MAX.ln())
        } else {
            (i, ln_i)
        };
        if i != self.last.0 {
            self.last = (i, self.map.at_ln(i, ln_i));
            self.shape_dirty = true;
        }
        self.tick_inner(i)
    }

    #[inline(never)]
    fn tick_resets(&mut self, mut v: f64, s: f64, top: f64, threshold: f64) -> f64 {
        let mut left = self.dt;
        while v - s * left <= threshold {
            let to = (v - threshold) / s;
            let frac = (self.dt - left + to) / self.dt;
            if self.segment.count < self.segment.resets.len() {
                self.segment.resets[self.segment.count] = frac;
                self.segment.reset_from[self.segment.count] = threshold;
                self.segment.count += 1;
            }
            self.blep.step(top - threshold, frac);
            left -= to;
            v = top;
            self.resets += 1;
            self.last_reset = self.samples as f64 + frac;
        }
        v - s * left
    }

    #[inline]
    fn tick_inner(&mut self, i: f64) -> f64 {
        let e = self.last.1;
        let s = i / e.capacitance;
        let top = self.map.end + s * e.event;
        let left = self.dt;
        let mut v = self.v;
        self.segment = Segment {
            v0: v,
            slope: s,
            threshold: e.threshold,
            top,
            event: e.event,
            ..Segment::default()
        };
        // Resets within the sample, each at its exact instant.
        let v_next = v - s * left;
        v = if v_next <= e.threshold {
            self.tick_resets(v, s, top, e.threshold)
        } else {
            v_next
        };
        self.v = v;
        self.samples += 1;
        let at = self.at.min(Blep::LATENCY);
        self.delay[at] = v;
        let next = if at >= Blep::LATENCY { 0 } else { at + 1 };
        self.at = next;
        self.delayed = self.delay[next];
        self.delayed + self.blep.take()
    }

    /// Like [`Core::tick`], additionally forcing band-limited hard-sync resets at each fractional
    /// sample instant in `sync_fracs` (e.g., VCO 1's reset fractions for K-2 MK II `SYNC`).
    pub fn tick_synced(&mut self, i: f64, sync_fracs: &[f64]) -> f64 {
        if sync_fracs.is_empty() {
            return self.tick(i);
        }
        let i = if i.is_nan() {
            I_MIN
        } else {
            i.clamp(I_MIN, I_MAX)
        };
        if i != self.last.0 {
            self.last = (i, self.map.at(i));
            self.shape_dirty = true;
        }
        let e = self.last.1;
        let s = i / e.capacitance;
        let top = self.map.end + s * e.event;
        let mut t = 0.0;
        let mut v = self.v;
        self.segment = Segment {
            v0: v,
            slope: s,
            threshold: e.threshold,
            top,
            event: e.event,
            ..Segment::default()
        };
        let mut si = 0usize;
        loop {
            let left = self.dt - t;
            if left <= 0.0 {
                break;
            }
            let t_nat = if v - s * left <= e.threshold {
                Some(t + ((v - e.threshold) / s).max(0.0))
            } else {
                None
            };
            while si < sync_fracs.len() && sync_fracs[si] * self.dt < t {
                si += 1;
            }
            let t_sync = if si < sync_fracs.len() {
                let ts = (sync_fracs[si] * self.dt).clamp(t, self.dt);
                Some(ts)
            } else {
                None
            };
            match (t_nat, t_sync) {
                (Some(tn), Some(ts)) if tn <= ts => {
                    let frac = (tn / self.dt).clamp(0.0, 1.0);
                    if self.segment.count < self.segment.resets.len() {
                        self.segment.resets[self.segment.count] = frac;
                        self.segment.reset_from[self.segment.count] = e.threshold;
                        self.segment.count += 1;
                    }
                    self.blep.step(top - e.threshold, frac);
                    t = tn;
                    v = top;
                    self.resets += 1;
                    self.last_reset = self.samples as f64 + frac;
                }
                (_, Some(ts)) => {
                    let v_before = (v - s * (ts - t)).max(e.threshold);
                    let frac = (ts / self.dt).clamp(0.0, 1.0);
                    if self.segment.count < self.segment.resets.len() {
                        self.segment.resets[self.segment.count] = frac;
                        self.segment.reset_from[self.segment.count] = v_before;
                        self.segment.count += 1;
                    }
                    self.blep.step(top - v_before, frac);
                    t = ts;
                    v = top;
                    si += 1;
                    self.resets += 1;
                    self.last_reset = self.samples as f64 + frac;
                }
                (Some(tn), None) => {
                    let frac = (tn / self.dt).clamp(0.0, 1.0);
                    if self.segment.count < self.segment.resets.len() {
                        self.segment.resets[self.segment.count] = frac;
                        self.segment.reset_from[self.segment.count] = e.threshold;
                        self.segment.count += 1;
                    }
                    self.blep.step(top - e.threshold, frac);
                    t = tn;
                    v = top;
                    self.resets += 1;
                    self.last_reset = self.samples as f64 + frac;
                }
                (None, None) => {
                    v -= s * left;
                    break;
                }
            }
        }
        self.v = v;
        self.samples += 1;
        self.delay[self.at] = v;
        self.at += 1;
        if self.at == self.delay.len() {
            self.at = 0;
        }
        self.delayed = self.delay[self.at];
        self.delayed + self.blep.take()
    }
}

/// The Catmull-Rom spline through `a`, `b`, `c`, `d` at `f` of the way from `b` to `c`.
#[inline]
pub fn catmull_rom(a: f64, b: f64, c: f64, d: f64, f: f64) -> f64 {
    b + 0.5 * f * (c - a + f * (2.0 * a - 5.0 * b + 4.0 * c - d + f * (3.0 * (b - c) + d - a)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A unit step at `frac` of sample 0, delayed, against the band-limited step itself.
    #[test]
    fn a_band_limited_step_is_the_kernels_integral_at_its_instant() {
        let table = Blep::table();
        // The table is the smooth step itself: 0 before, a half at the instant, 1 after.
        let mid = Blep::LATENCY * Blep::PHASES;
        assert!(table[0].abs() < 1e-6 && (table[mid] - 0.5).abs() < 1e-9);
        assert!((table[table.len() - 1] - 1.0).abs() < 1e-12);
        let at = |t: f64| {
            // B(t) - u(t) at t samples after the step's instant.
            let x = (t + Blep::LATENCY as f64) * Blep::PHASES as f64;
            let j = x.floor() as isize;
            if j < 0 || j as usize + 1 >= table.len() {
                return 0.0;
            }
            let w = x - j as f64;
            table[j as usize] * (1.0 - w) + table[j as usize + 1] * w
                - if t >= 0.0 { 1.0 } else { 0.0 }
        };
        for frac in [1e-9, 0.3, 0.77, 1.0] {
            let mut b = Blep::new();
            let mut worst: f64 = 0.0;
            for m in 0..64usize {
                if m == 0 {
                    b.step(1.0, frac);
                }
                let naive_delayed = if m >= Blep::LATENCY { 1.0 } else { 0.0 };
                let y = naive_delayed + b.take();
                // The step at time frac - 1 (sample m is the value at time m).
                let t = m as f64 - Blep::LATENCY as f64 - (frac - 1.0);
                let expect = at(t) + if t >= 0.0 { 1.0 } else { 0.0 };
                worst = worst.max((y - expect).abs());
            }
            assert!(worst < 1e-12, "frac {frac}: {worst}");
        }
    }

    /// `Blep::step_fast` matches `Blep::step` within rounding across fractional phases.
    #[test]
    fn step_fast_matches_step() {
        for i in 0..=32 {
            let frac = i as f64 / 32.0;
            let mut a = Blep::new();
            let mut b = Blep::new();
            a.step(1.37, frac);
            b.step_fast(1.37, frac);
            let mut worst = 0.0f64;
            for _ in 0..Blep::TAPS {
                worst = worst.max((a.take() - b.take()).abs());
            }
            assert!(worst < 1e-15, "frac {frac}: {worst:e}");
        }
    }
}

#[cfg(test)]
mod blamp_tests {
    use super::*;

    /// A trapezoid's samples plus its band-limited kinks keep its exact area at every phase.
    #[test]
    fn a_band_limited_trapezoid_keeps_its_area() {
        let rate = 48_000.0;
        let h = 1.0 / rate;
        let (rise, flat) = (28e-6, 40e-6);
        let slope = 1.0 / rise;
        let exact = rise + flat;
        for phase in 0..16 {
            let start = 10.0 * h + phase as f64 / 16.0 * h;
            let kinks = [
                (start, slope),
                (start + rise, -slope),
                (start + rise + flat, -slope),
                (start + 2.0 * rise + flat, slope),
            ];
            let f = |t: f64| {
                kinks
                    .iter()
                    .map(|&(tk, s)| if t > tk { s * (t - tk) } else { 0.0 })
                    .sum::<f64>()
            };
            let mut b = Blamp::new(rate);
            let mut delay = vec![0.0; Blep::LATENCY + 1];
            let mut sum = 0.0;
            for n in 0..200 {
                let (t0, t1) = (n as f64 * h, (n + 1) as f64 * h);
                for &(tk, s) in &kinks {
                    if tk > t0 && tk <= t1 {
                        b.kink(s, (tk - t0) / h);
                    }
                }
                let len = delay.len();
                delay[n % len] = f(t1);
                let out = delay[(n + 1) % len] + b.take();
                sum += out * h;
            }
            let err = (sum - exact) / exact;
            assert!(err.abs() < 1e-4, "phase {phase}: area off by {err:e}");
        }
    }

    #[test]
    fn blep_and_blamp_transposed_match_direct_formula_bit_exact() {
        let flat_step = Blep::table();
        let mut flat_ramp = vec![0.0; flat_step.len()];
        for j in 1..flat_step.len() {
            flat_ramp[j] =
                flat_ramp[j - 1] + 0.5 * (flat_step[j] + flat_step[j - 1]) / Blep::PHASES as f64;
        }
        let rate = 48_000.0;
        let dt = 1.0 / rate;
        for &frac in &[0.0_f64, 1e-6, 0.25, 0.5, 0.731_9, 0.999_999, 1.0] {
            let d = (1.0 - frac).clamp(0.0, 1.0);
            let base = d * Blep::PHASES as f64;
            let (j0, w) = if base >= Blep::PHASES as f64 {
                (Blep::PHASES - 1, 1.0)
            } else {
                let j0 = base as usize;
                (j0, base - j0 as f64)
            };
            let w1 = 1.0 - w;
            for align in 0..Blep::TAPS {
                let mut blep = Blep::new();
                let mut blamp = Blamp::new(rate);
                for _ in 0..align {
                    let _ = blep.take();
                    let _ = blamp.take();
                }
                let height = -1.75;
                let slope = 4200.0;
                let scale = slope * dt;
                blep.step_fast(height, frac);
                blamp.kink(slope, frac);
                for k in 0..Blep::TAPS {
                    let j = k * Blep::PHASES + j0;
                    let exp_b = 0.0
                        + if k < Blep::LATENCY {
                            height * (flat_step[j] * w1 + flat_step[j + 1] * w)
                        } else {
                            height * (flat_step[j] * w1 + flat_step[j + 1] * w - 1.0)
                        };
                    assert_eq!(
                        blep.take().to_bits(),
                        exp_b.to_bits(),
                        "Blep mismatch at frac={frac} align={align} k={k}"
                    );
                    let rb = flat_ramp[j] * w1 + flat_ramp[j + 1] * w;
                    let exp_r = 0.0
                        + if k < Blep::LATENCY {
                            scale * rb
                        } else {
                            scale * (rb - (k as f64 + d - Blep::LATENCY as f64))
                        };
                    assert_eq!(
                        blamp.take().to_bits(),
                        exp_r.to_bits(),
                        "Blamp mismatch at frac={frac} align={align} k={k}"
                    );
                }
            }
        }
    }
}
