//! Cost candidate for EG2's event-generating circuit, separated from the C40 channels.
//! Q22, C43, IC23, the hold latch, Q21 and C41 remain circuit devices. C40's buffered
//! voltage is the boundary input, and IC22's input protection/loading remains attached.
//! This is a precursor until coupled/event-localised fidelity and cost pass.

use crate::adapt;
use ms20_circuit::{
    Panel, Trims,
    circuit::{self, Build},
    part::Section,
};
use plugin_kit_circuit::{
    dc::{Init, operating_point_with},
    live::Live,
    net::Net,
    run::Counters,
    ss::{Modal, System},
};

#[derive(Debug)]
pub struct Logic {
    live: Live,
    shape: String,
    nodes: usize,
    devices: usize,
}

impl Logic {
    pub fn new(
        panel: &Panel,
        trims: &Trims,
        build: Build,
        rate: f64,
        every: usize,
    ) -> Result<Self, String> {
        if !rate.is_finite() || rate < 32_000.0 || !(1..=16).contains(&every) {
            return Err("invalid EG2 logic rate".into());
        }
        let typed = circuit::parts_with(&[Section::Eg2], panel, trims, build)?;
        let keep = [
            "R193",
            "R187",
            "R186",
            "R185",
            "D31",
            "D27",
            "Q22",
            "VR34",
            "C42",
            "D30",
            "D28",
            "D29",
            "R190",
            "R188",
            "R189",
            "C43",
            "R191",
            "R192",
            "Q21",
            "R181",
            "R176",
            "R182",
            "R184",
            "R200",
            "R183",
            "C41",
            "D26",
            "J27.normal",
        ];
        let mut parts = adapt::parts(&typed)?;
        parts.retain(|p| {
            keep.contains(&p.refdes.as_str())
                || p.refdes.starts_with("IC23.")
                || p.refdes.strip_prefix("IC22.").is_some_and(|s| {
                    [
                        "Rp3", "Dp3hi", "Dp3lo", "Cp3", "Rp3leak", "Rp6", "Dp6hi", "Dp6lo", "Cp6",
                        "Rp6leak", "Rp10", "Dp10hi", "Dp10lo", "Cp10", "Rp10leak",
                    ]
                    .contains(&s)
                })
        });
        let names = [
            adapt::drive(&mut parts, "keyboard_normal_trigger"),
            adapt::drive(&mut parts, "eg2_vca"),
        ];
        let names: Vec<_> = names.iter().map(String::as_str).collect();
        let net = Net::build(&parts, &adapt::opts(&names), &adapt::circuit());
        let inputs = [1.0, 5.0, 0.0];
        let op = operating_point_with(&net, &inputs, Init::Junctions)?;
        let sys = System::new(
            &net,
            &op,
            &inputs,
            &["eg2_attack_gate", "eg2_decay_gate", "eg2_hold_logic"],
        );
        let modal = Modal::new(&sys);
        // Rail protection is reverse biased within this circuit's operating range;
        // its operating-point linearisation remains in the exact linear network.
        let moving: Vec<_> = sys
            .slots
            .iter()
            .map(|s| {
                !s.refdes.rsplit_once('.').is_some_and(|(_, d)| {
                    d.starts_with('D') && (d.ends_with("hi") || d.ends_with("lo"))
                })
            })
            .collect();
        let none = vec![false; moving.len()];
        let mut live = Live::with_levels(
            &sys,
            &modal,
            every as f64 / rate,
            (every, every * 16, every, every * 16),
            &moving,
            &none,
            &none,
            &[1, 2],
        );
        live.set_blocks(true);
        live.set_retry(true);
        live.reserve_rt();
        let shape = live.shape();
        Ok(Self {
            live,
            shape,
            nodes: net.n(),
            devices: moving.iter().filter(|&&x| x).count(),
        })
    }

    pub fn description(&self) -> String {
        format!(
            "{} nodes, {} moving devices; {}",
            self.nodes, self.devices, self.shape
        )
    }
    pub fn counters(&self) -> &Counters {
        &self.live.counters
    }

    /// A coarse contour tick. This lower-cost path must fit before adding fine event work.
    pub fn step(&mut self, trigger: f64, env: f64) -> Result<super::eg2::Gates, String> {
        if !trigger.is_finite()
            || !env.is_finite()
            || !(0.0..=5.0).contains(&trigger)
            || !(-0.001..=15.0).contains(&env)
        {
            return Err("invalid EG2 logic input".into());
        }
        self.live.step(&[1.0, trigger, env]);
        self.live.end_sample();
        if self.live.counters.capped != 0 {
            return Err("EG2 logic stopped at its Newton cap".into());
        }
        let g = super::eg2::Gates {
            attack: self.live.y[self.live.probe_at(0)],
            decay: self.live.y[self.live.probe_at(1)],
            hold: self.live.y[self.live.probe_at(2)],
        };
        if ![g.attack, g.decay, g.hold].iter().all(|v| v.is_finite()) {
            return Err("non-finite EG2 logic output".into());
        }
        Ok(g)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn event_circuit_rest_is_finite_and_its_cap_guard_fails_closed() {
        let mut logic = Logic::new(
            &Panel::default(),
            &Trims::FACTORY,
            Build::DRAWING,
            48_000.0,
            16,
        )
        .expect("logic circuit");
        for _ in 0..20 {
            let g = logic.step(5.0, 0.0).expect("rest");
            assert!((g.hold - 15.0).abs() < 1e-3 && g.decay.abs() < 1e-3);
            assert!((14.9..15.0).contains(&g.attack));
        }
        assert_eq!(logic.counters().capped, 0);
        assert!(logic.step(f64::NAN, 0.0).is_err());
        assert!(logic.step(5.0, f64::NAN).is_err());
        logic.live.counters.capped = 1;
        assert!(logic.step(5.0, 0.0).is_err());
    }
}
