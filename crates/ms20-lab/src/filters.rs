//! Five-millisecond transcription benches, isolated and joined to the pitch side.
//! These use an operating point and the default tolerances, not calibration or
//! the later reference's convergence study. Bench sources are named explicitly.
use crate::{models, netlist, pitch, power};
use ms20_circuit::{Panel, Trims, circuit, part::Section};
use plugin_kit_spice::{Ngspice, Plot};
use std::{fmt::Write, path::Path};

pub const SECTIONS: [Section; 6] = [
    Section::HighPass,
    Section::LowPass,
    Section::VcaOutput,
    Section::Eg1,
    Section::Eg2,
    Section::ModulationGenerator,
];

pub fn deck(
    sections: &[Section],
    joined_pitch: bool,
    panel: &Panel,
    trims: &Trims,
) -> Result<String, String> {
    deck_with(
        sections,
        joined_pitch,
        panel,
        trims,
        circuit::Build::DRAWING,
    )
}
/// As `deck`, with the filters built to `build` (D86); the joined pitch side stays drawn.
pub fn deck_with(
    sections: &[Section],
    joined_pitch: bool,
    panel: &Panel,
    trims: &Trims,
    build: circuit::Build,
) -> Result<String, String> {
    if sections.is_empty() || sections.iter().any(|s| !SECTIONS.contains(s)) {
        return Err("filter-side bench needs its named sections".into());
    }
    let has = |section| sections.contains(&section);
    let mut s = if joined_pitch {
        let deck = pitch::deck(&pitch::SECTIONS, panel, trims)?;
        // Replace the absent-block boundaries and standalone loads with the
        // actual MG, EG1, filters and envelopes. No pitch part is altered.
        let mut joined = String::new();
        for line in deck.lines() {
            if ![
                "v_fixture_mg mg_triangle 0 0",
                "v_fixture_eg1 eg1_vco 0 0",
                "r_fixture_mixer_load mixed 0 1e6",
                "r_fixture_trigger keyboard_trigger 0 1e6",
                "r_fixture_normal keyboard_normal_trigger 0 1e6",
            ]
            .contains(&line)
            {
                writeln!(joined, "{line}").expect("write a string");
            }
        }
        if !has(Section::ModulationGenerator) {
            joined.push_str("v_fixture_mg mg_triangle 0 0\n");
        }
        if !has(Section::Eg1) {
            joined.push_str("v_fixture_eg1 eg1_vco 0 0\n");
        }
        joined.push_str(&models::klm307_cards(build));
        joined
    } else {
        let mut isolated = String::from(
            "MS-20 typed filters, VCA, envelopes and MG; 5 ms bench\n.temp 25\n.options method=gear maxord=2\n",
        );
        isolated.push_str(&models::library_for(build));
        for (rail, volts) in circuit::RAILS {
            writeln!(isolated, "v_rail_{rail} {rail} 0 {volts}").expect("write a string");
        }
        isolated
    };
    s.push_str(&netlist::elements(&circuit::parts_with(
        sections, panel, trims, build,
    )?)?);
    if has(Section::LowPass) && !has(Section::HighPass) {
        s.push_str(&netlist::elements(&circuit::hp::rail_parts())?);
        s.push_str("v_fixture_low_pass lp_input 0 SIN(0 .001 500)\n");
    }
    if has(Section::HighPass) && !joined_pitch {
        s.push_str("v_fixture_high_pass mixed 0 SIN(0 .001 500)\n");
    }
    if has(Section::HighPass) || has(Section::LowPass) {
        if !has(Section::Eg2) {
            s.push_str("v_fixture_filter_envelope eg2_vcf 0 0\n");
        }
        if !joined_pitch {
            s.push_str("v_fixture_total to_vcf 0 0\n");
        }
    }
    if has(Section::VcaOutput) {
        if !has(Section::LowPass) {
            s.push_str("v_fixture_vca_input lp_out 0 SIN(0 .1 500)\n");
        }
        if !has(Section::Eg2) {
            s.push_str("v_fixture_vca_envelope eg2_vca 0 5\n");
        }
        // J22's unpatched tip is open as drawn, D18/T7. There is no added load
        // on SIGNAL OUT beyond its two D17 phones input resistors.
    }
    if has(Section::Eg2) && !joined_pitch {
        s.push_str("v_fixture_gate keyboard_normal_trigger 0 PWL(0 5 1m 5 1.01m 0 3m 0 3.01m 5)\n");
    } else if has(Section::Eg1) && !has(Section::Eg2) && !joined_pitch {
        s.push_str("v_fixture_gate eg2_trigger 0 PWL(0 5 1m 5 1.01m 0 3m 0 3.01m 5)\n");
    } else if has(Section::Eg1) && !has(Section::Eg2) {
        s.push_str("r_fixture_trigger_route keyboard_normal_trigger eg2_trigger .1\n");
    }
    if has(Section::ModulationGenerator) {
        s.push_str(
            "i_fixture_mg_kick 0 mg_integration_sum PWL(0 0 1.02m 0 1.03m 1u 1.04m 1u 1.05m 0)\n",
        );
    }
    Ok(s)
}

pub fn validate_transient(
    plot: &Plot,
    sections: &[Section],
    joined_pitch: bool,
) -> Result<(), String> {
    pitch::validate_transient(plot)?;
    // Missing output data is an error even if rails and time were saved.
    for (section, outputs) in [
        (Section::HighPass, &["hp_out", "filter_negative"][..]),
        (Section::LowPass, &["lp_out", "filter_negative"][..]),
        (Section::VcaOutput, &["signal_output"][..]),
        (
            Section::Eg1,
            &[
                "eg1_trigger",
                "eg1_reverse",
                "eg1_negative",
                "eg1_vco",
                "eg1_j12",
                "eg1_mvca",
            ][..],
        ),
        (
            Section::Eg2,
            &["eg2_trigger", "eg2_vca", "eg2_vcf", "eg2_reverse"][..],
        ),
        (
            Section::ModulationGenerator,
            &["mg_triangle", "mg_pulse"][..],
        ),
    ] {
        if sections.contains(&section) {
            for name in outputs {
                plot.get(name)
                    .ok_or_else(|| format!("missing {} output {name}", section.id()))?;
            }
        }
    }
    if joined_pitch {
        for name in ["keyboard_cv", "mixed", "exp_control"] {
            plot.get(name)
                .ok_or_else(|| format!("missing joined output {name}"))?;
        }
    }
    Ok(())
}

pub fn run(
    ng: &Ngspice,
    sections: &[Section],
    joined_pitch: bool,
    root: &Path,
) -> Result<Plot, String> {
    let deck = deck(sections, joined_pitch, &Panel::default(), &Trims::default())?;
    let mut plots = power::run_cached(ng, &deck, &["tran 2u 5m 0 2u"], root)?;
    let plot = plots.remove(0);
    validate_transient(&plot, sections, joined_pitch)?;
    Ok(plot)
}
