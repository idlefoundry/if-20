//! Short isolated and joined pitch benches; never a calibrated audio reference.
use crate::{models, netlist, power};
use ms20_circuit::{Panel, Trims, circuit, part::Section};
use plugin_kit_spice::{Ngspice, Plot};
use std::{fmt::Write, path::Path};

pub const SECTIONS: [Section; 6] = [
    Section::Keyboard,
    Section::Vco1,
    Section::Vco2,
    Section::Ring,
    Section::Mixer,
    Section::TotalModulation,
];
pub const DURATION: f64 = 5e-3;
pub const MAX_STEP: f64 = 2e-6;

pub fn deck(sections: &[Section], panel: &Panel, trims: &Trims) -> Result<String, String> {
    deck_with(sections, panel, trims, circuit::Build::DRAWING)
}
/// As `deck`, with the sections built to `build` (D89, D90).
pub fn deck_with(
    sections: &[Section],
    panel: &Panel,
    trims: &Trims,
    build: circuit::Build,
) -> Result<String, String> {
    if sections.is_empty() || sections.iter().any(|s| !SECTIONS.contains(s)) {
        return Err("pitch bench needs pitch sections only".into());
    }
    let parts = circuit::parts_with(sections, panel, trims, build)?;
    let has = |s| sections.contains(&s);
    let mut s = String::from(
        "MS-20 typed pitch sections; 5 ms convergence bench\n.temp 25\n.options method=gear maxord=2\n",
    );
    s.push_str(&models::library());
    for (rail, volts) in circuit::RAILS {
        writeln!(s, "v_rail_{rail} {rail} 0 {volts}").expect("write a string");
    }
    s.push_str(&netlist::elements(&parts)?);
    if has(Section::Keyboard) {
        // A settled OP with no keys, 1 ms settling, then a finite 10 us contact edge.
        s.push_str("v_fixture_key key_pressed 0 PWL(0 0 1m 0 1.01m 5)\n");
        if !has(Section::Vco1) {
            s.push_str("r_fixture_cv keyboard_cv 0 1e6\n");
        }
        s.push_str("r_fixture_trigger keyboard_trigger 0 1e6\nr_fixture_normal keyboard_normal_trigger 0 1e6\n");
    } else if has(Section::Vco1) || has(Section::Vco2) {
        s.push_str("v_fixture_pitch vco1_cv 0 4\n");
    }
    if (has(Section::Vco1) || has(Section::Vco2)) && !has(Section::TotalModulation) {
        s.push_str("v_fixture_exponential exp_control 0 0\n");
    }
    for (section, name) in [(Section::Vco1, "vco1"), (Section::Vco2, "vco2")] {
        if has(section) {
            // Small charge perturbation of the timing capacitor after t=0.
            // No .ic or UIC, and no node driven by an op-amp is constrained.
            writeln!(
                s,
                "i_fixture_{name}_kick 0 {name}_ramp PWL(0 0 1.02m 0 1.03m 1u 1.04m 1u 1.05m 0)"
            )
            .expect("write a string");
        }
    }
    if has(Section::Ring) {
        if !has(Section::Vco1) {
            s.push_str("v_fixture_pulse1 pulse_drive 0 PULSE(-13.5 13.5 1m 10u 10u .8m 1.6m)\n");
        }
        if !has(Section::Vco2) {
            s.push_str("v_fixture_pulse2 vco2_comparator 0 PULSE(-13.5 13.5 1m 10u 10u 1m 2m)\n");
        }
    }
    if has(Section::Mixer) {
        if !has(Section::Vco1) {
            s.push_str("v_fixture_saw1 vco1_saw_wave 0 SIN(0 1 500)\nv_fixture_pulse1_level vco1_pulse 0 SIN(0 1 500)\nv_fixture_triangle vco1_triangle 0 SIN(0 1 500)\n");
        }
        if !has(Section::Vco2) {
            s.push_str("v_fixture_saw2 vco2_saw 0 SIN(0 .5 700)\nv_fixture_pulse2_level vco2_vco2_pulse 0 SIN(0 .5 700)\nv_fixture_reference vco2_vco2_reference 0 0\n");
        }
        if !has(Section::Ring) {
            s.push_str("v_fixture_ring ring_wave 0 SIN(0 1 900)\n");
        }
        s.push_str("v_fixture_white white 0 0\nr_fixture_mixer_load mixed 0 1e6\n");
    }
    if has(Section::TotalModulation) {
        // MG, EG1 distribution and the wheel are outside these six sections.
        // There is no hardwired wheel-to-pitch connection on KLM-127.
        s.push_str("v_fixture_mg mg_triangle 0 0\nv_fixture_eg1 eg1_vco 0 0\n");
    }
    Ok(s)
}

/// Fail closed on every saved vector and on incomplete or coarse time coverage.
pub fn validate_transient(plot: &Plot) -> Result<(), String> {
    power::validate_plots(std::slice::from_ref(plot), 1)?;
    if !plot.complex.is_empty() {
        return Err("transient must be real".into());
    }
    let time = plot.get("time").ok_or("missing transient time")?;
    if time.len() < 2501
        || time[0] != 0.0
        || (time[time.len() - 1] - DURATION).abs() > 1e-12
        || time
            .windows(2)
            .any(|w| w[1] <= w[0] || w[1] - w[0] > MAX_STEP * (1.0 + 1e-8))
    {
        return Err("short, unordered or coarse pitch transient".into());
    }
    for (name, expected) in [("vp", 15.0), ("vn", -15.0), ("raw", 18.0)] {
        let rail = plot.get(name).ok_or("missing ideal rail")?;
        if rail.len() != time.len() || rail.iter().any(|v| (*v - expected).abs() > 1e-9) {
            return Err(format!("{name} differs from drawing rail {expected} V"));
        }
    }
    Ok(())
}

pub fn run(ng: &Ngspice, sections: &[Section], root: &Path) -> Result<Plot, String> {
    let deck = deck(sections, &Panel::default(), &Trims::default())?;
    let mut plots = power::run_cached(ng, &deck, &["tran 2u 5m 0 2u"], root)?;
    let plot = plots.remove(0);
    validate_transient(&plot)?;
    Ok(plot)
}
