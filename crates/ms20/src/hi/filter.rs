//! A reduced REV 1 filter candidate, for the cost-first gate in D108.
//!
//! The circuit's linear network, including the devices' small-signal conductances and
//! capacitances, is formed with the kit's modal exponential and first-order hold. Its live
//! engine then folds fast modes algebraically, another approximation to be measured. The
//! two signal transistors in each Korg35, the four PEAK diodes and Q19 retain their full
//! nonlinear current and charge equations. The bias transistor, JFET/PNP buffers, op-amp
//! slew and rail clamps, and the open INITIAL jack's diode stay at their operating-point
//! linearisation. These are approximations to be measured, not claims of fidelity.
//!
//! Preparation reads every value, law and device card from the transcription through the
//! adapter. Preparation is not audio-thread safe. Control changes currently require a new
//! preparation; state transfer and moving controls have not been implemented or qualified.
//! The kit supplies the nonlinear stepper and decimator, not an interpolator: callers must
//! supply the four native input samples, rather than repeat a host-rate sample.

use crate::adapt;
use ms20_circuit::{Panel, Trims, circuit, part::Section};
use plugin_kit_circuit::{
    dc::{Init, operating_point_with},
    dev::Dev,
    live::Live,
    net::Net,
    over::Half,
    run::Counters,
    ss::{Modal, System},
};

pub const OVERSAMPLE: usize = 4;
pub const OUTPUTS: [&str; 3] = ["hp_out", "lp_out", "signal_output"];
const SOURCES: [&str; 4] = ["mixed", "eg2_vcf", "to_vcf", "eg2_vca"];

/// Held voltages at the filter and VCA control boundaries, in volts.
#[derive(Debug, Clone, Copy)]
pub struct Controls {
    pub eg2_vcf: f64,
    pub to_vcf: f64,
    pub eg2_vca: f64,
}

impl Default for Controls {
    fn default() -> Self {
        Self {
            eg2_vcf: 0.0,
            to_vcf: 0.0,
            eg2_vca: 5.0,
        }
    }
}

fn system(panel: &Panel, controls: Controls) -> Result<System, String> {
    if [controls.eg2_vcf, controls.to_vcf, controls.eg2_vca]
        .iter()
        .any(|v| !v.is_finite())
    {
        return Err("filter controls must be finite".into());
    }
    let typed = circuit::parts_with(
        &[Section::HighPass, Section::LowPass, Section::VcaOutput],
        panel,
        &Trims::REFERENCE_2026_11_06,
        circuit::Build::REFERENCE_2026_11_06,
    )?;
    let mut parts = adapt::parts(&typed)?;
    let inputs: Vec<String> = SOURCES
        .iter()
        .map(|s| adapt::drive(&mut parts, s))
        .collect();
    let names: Vec<&str> = inputs.iter().map(String::as_str).collect();
    let net = Net::build(&parts, &adapt::opts(&names), &adapt::circuit());
    let u = [
        1.0,
        0.0,
        controls.eg2_vcf,
        controls.to_vcf,
        controls.eg2_vca,
    ];
    let op = operating_point_with(&net, &u, Init::Junctions)?;
    if op.x.iter().any(|v| !v.is_finite()) {
        return Err("non-finite filter operating point".into());
    }
    // The held devices still contribute all their small-signal junction capacitances.
    Ok(System::with_options(&net, &op, &u, &OUTPUTS, true))
}

fn moving(sys: &System) -> Vec<bool> {
    sys.slots
        .iter()
        .map(|s| {
            matches!(s.dev, Dev::Bjt(_))
                && (s.refdes == "Q19"
                    || ["ic9_Q2", "ic9_Q3", "ic10_Q2", "ic10_Q3"].contains(&s.refdes.as_str()))
                || matches!(s.dev, Dev::Diode(_))
                    && ["D9", "D10", "D20", "D21"].contains(&s.refdes.as_str())
        })
        .collect()
}

/// Experimental, fixed-panel filter path. It is not the accepted HI voice.
#[derive(Debug)]
pub struct Prototype {
    live: Live,
    u: [f64; 5],
    probes: [usize; 3],
    decimators: [Half; 2],
    native_rate: f64,
}

impl Prototype {
    pub fn new(sample_rate: f64, panel: &Panel, controls: Controls) -> Result<Self, String> {
        if !sample_rate.is_finite() || !(8_000.0..=192_000.0).contains(&sample_rate) {
            return Err("filter sample rate must be finite and within 8 to 192 kHz".into());
        }
        let sys = system(panel, controls)?;
        let keep = moving(&sys);
        let controls_kept: usize = sys
            .slots
            .iter()
            .zip(&keep)
            .filter(|(_, keep)| **keep)
            .map(|(s, _)| s.nv)
            .sum();
        if controls_kept != 14 || keep.iter().filter(|k| **k).count() != 9 {
            return Err(format!(
                "the reduced filter's device selection changed: {:?}",
                sys.slots.iter().map(|s| &s.refdes).collect::<Vec<_>>()
            ));
        }
        let modal = Modal::new(&sys);
        let native_rate = sample_rate * OVERSAMPLE as f64;
        let live = Live::new(&sys, &modal, 1.0 / native_rate, 1, &keep, &[1]);
        let probes = std::array::from_fn(|p| live.probe_at(p));
        let decimators = std::array::from_fn(|_| {
            let mut half = Half::new();
            half.fill(live.y[probes[2]]);
            half
        });
        Ok(Self {
            live,
            u: [
                1.0,
                0.0,
                controls.eg2_vcf,
                controls.to_vcf,
                controls.eg2_vca,
            ],
            probes,
            decimators,
            native_rate,
        })
    }

    /// Native output at four times the requested sample rate, before decimation.
    pub fn step_native(&mut self, mixed: f64) -> Result<[f64; 3], String> {
        if !mixed.is_finite() {
            return Err("filter audio must be finite".into());
        }
        self.u[1] = mixed;
        let before = self.live.counters.capped;
        let rounds_before = self.live.counters.rounds_capped;
        self.live.step(&self.u);
        if self.live.counters.capped != before || self.live.counters.rounds_capped != rounds_before
        {
            return Err(format!(
                "filter Newton solve stopped at its iteration cap at native step {}: {:?}",
                self.live.counters.steps, self.live.counters
            ));
        }
        let out = self.probes.map(|p| self.live.y[p]);
        if out.iter().any(|v| !v.is_finite()) {
            return Err("non-finite filter output".into());
        }
        Ok(out)
    }

    /// Four native input samples in time order; one decimated host sample out.
    pub fn process(&mut self, mixed: [f64; OVERSAMPLE]) -> Result<f64, String> {
        let mut native = [0.0; OVERSAMPLE];
        for (out, input) in native.iter_mut().zip(mixed) {
            *out = self.step_native(input)?[2];
        }
        let [first, second] = &mut self.decimators;
        let a = first.push(native[0], native[1]);
        let b = first.push(native[2], native[3]);
        Ok(second.push(a, b))
    }

    pub fn counters(&self) -> &Counters {
        &self.live.counters
    }

    pub fn native_rate(&self) -> f64 {
        self.native_rate
    }

    /// Delay at the host rate, including the first stage's half-sample alignment.
    pub fn latency(&self) -> f64 {
        self.decimators[0].delay() as f64 / 2.0 + self.decimators[1].delay() as f64
    }

    pub fn shape(&self) -> String {
        self.live.shape()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selected_device_jacobians_match_central_differences() {
        let sys = system(&Panel::default(), Controls::default()).expect("filter system");
        assert_eq!(moving(&sys).iter().filter(|k| **k).count(), 9);
        let mut worst = 0.0_f64;
        for (slot, keep) in sys.slots.iter().zip(moving(&sys)) {
            if !keep {
                continue;
            }
            for delta in [-0.02, 0.0, 0.02] {
                let mut v = slot.v0.clone();
                for x in &mut v {
                    *x += delta;
                }
                let (mut out, mut jac) = ([0.0; 8], [0.0; 40]);
                slot.dev.eval(&v, &mut out, &mut jac);
                for c in 0..slot.nv {
                    let eps = 1e-5;
                    let (mut hi, mut lo) = (v.clone(), v.clone());
                    hi[c] += eps;
                    lo[c] -= eps;
                    let (mut fh, mut fl, mut scratch) = ([0.0; 8], [0.0; 8], [0.0; 40]);
                    slot.dev.eval(&hi, &mut fh, &mut scratch);
                    slot.dev.eval(&lo, &mut fl, &mut scratch);
                    for o in 0..slot.ns + slot.nq {
                        let numeric = (fh[o] - fl[o]) / (2.0 * eps);
                        let analytic = jac[o * slot.nv + c];
                        assert!(numeric.is_finite() && analytic.is_finite());
                        let floor = if o < slot.ns { 1e-10 } else { 1e-17 };
                        let relative = (numeric - analytic).abs() / analytic.abs().max(floor);
                        worst = worst.max(relative);
                        assert!(
                            relative < 2e-5,
                            "{} [{o},{c}]: {relative:e}, analytic {analytic:e}, numeric {numeric:e}",
                            slot.refdes
                        );
                    }
                }
            }
        }
        eprintln!("selected filter device Jacobian largest scaled error: {worst:e}");
    }

    #[test]
    fn bad_filter_inputs_fail_closed() {
        assert!(Prototype::new(f64::NAN, &Panel::default(), Controls::default()).is_err());
        let mut f = Prototype::new(48_000.0, &Panel::default(), Controls::default())
            .expect("filter candidate");
        assert!(f.step_native(f64::NAN).is_err());
        assert!(f.step_native(f64::INFINITY).is_err());
    }

    #[test]
    fn high_cutoff_peak_ten_is_rejected_at_the_solver_cap() {
        let mut panel = Panel::default();
        panel.high_pass.cutoff = 1.0;
        panel.high_pass.peak = 1.0;
        panel.low_pass.cutoff = 1.0;
        panel.low_pass.peak = 1.0;
        panel.volume = 1.0;
        let mut f =
            Prototype::new(48_000.0, &panel, Controls::default()).expect("filter candidate");
        // The benchmark's hottest drive. A capped solve must be an error, never audio.
        let knots: Vec<(f64, f64)> = include_str!("../../tests/fixtures/rt-filter-hi-period.txt")
            .lines()
            .map(|line| {
                let values: Vec<f64> = line
                    .split_whitespace()
                    .map(|s| s.parse().expect("fixture number"))
                    .collect();
                assert_eq!(values.len(), 2);
                (values[0], values[1])
            })
            .collect();
        let period = knots.last().expect("period").0;
        for k in 1..=9600 {
            let t = (k as f64 / 192_000.0) % period;
            let j = knots
                .partition_point(|p| p.0 <= t)
                .clamp(1, knots.len() - 1);
            let ((t0, x0), (t1, x1)) = (knots[j - 1], knots[j]);
            if let Err(e) = f.step_native(2.0 * (x0 + (x1 - x0) * (t - t0) / (t1 - t0))) {
                assert_eq!(f.counters().capped, 1);
                assert!(e.contains("iteration cap"), "{e}");
                eprintln!("rejected candidate: {e}");
                return;
            }
        }
        panic!("the recorded high-PEAK rejection changed; qualify it again before accepting it");
    }
}
