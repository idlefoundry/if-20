//! Round 2 of the hardware session of 2026-11-23 on `REFERENCE_2026_11_23`
//! (`docs/work/reference-2026-11-23-round2.md`, the build report's "Round 2" part): the benches
//! behind the modulation depth laws, VCO 2 PITCH, REV 2's high-pass and PEAK laws, and the
//! envelope-path checks, each block isolated as the round-1 benches isolate it
//! (`reference_2026_11_23`), against `docs/calibration/reference-2026-11-23/round2-*`.
use crate::{filters, netlist, pitch, reference_2026_11_23 as r1};
use ms20_circuit::{
    Panel, Trims,
    circuit::{self, Build},
    part::Section,
};
use plugin_kit_spice::{Ngspice, Plot};
use std::path::Path;

fn replace_once(deck: &str, old: &str, new: &str) -> Result<String, String> {
    if deck.matches(old).count() != 1 {
        return Err(format!("the bench line {old:?} has changed"));
    }
    Ok(deck.replace(old, new))
}

fn real<'a>(plot: &'a Plot, name: &str) -> Result<&'a [f64], String> {
    plot.get(name).ok_or_else(|| format!("missing {name}"))
}

/// `y` at the first sample at or after `at`.
pub fn value_at(plot: &Plot, name: &str, at: f64) -> Result<f64, String> {
    let t = real(plot, "time")?;
    let y = real(plot, name)?;
    let i = t.iter().position(|x| *x >= at).ok_or("short run")?;
    Ok(y[i])
}

/// The frequency of `y` from its rising crossings through its mean over `from..to`.
pub fn pitch_between(t: &[f64], y: &[f64], from: f64, to: f64) -> Result<f64, String> {
    let (tt, yy): (Vec<f64>, Vec<f64>) = t
        .iter()
        .zip(y)
        .filter(|(x, _)| **x >= from && **x <= to)
        .map(|(a, b)| (*a, *b))
        .unzip();
    r1::pitch(&tt, &yy, from)
}

// ---------------------------------------------------------------------------------------------
// The envelope paths (the brief's key question)

/// EG1 alone under one note from 10 ms to 0.25 s (ATTACK 0), saving its three distribution
/// outputs: the VCO branch (`eg1_vco`, J6's normal), EG1 OUT (J12) and REVERSE OUT (J11).
pub fn eg1_outputs_deck(build: Build) -> Result<(String, String), String> {
    let deck = filters::deck_with(
        &[Section::Eg1],
        false,
        &Panel::default(),
        &Trims::FACTORY,
        build,
    )?;
    let deck = replace_once(
        &deck,
        "v_fixture_gate eg2_trigger 0 PWL(0 5 1m 5 1.01m 0 3m 0 3.01m 5)",
        "v_fixture_gate eg2_trigger 0 PWL(0 5 10m 5 10.01m 0 250m 0 250.01m 5)",
    )?;
    Ok((
        deck + ".save v(eg1_vco) v(eg1_j12) v(eg1_reverse) v(eg1_buffer)\n",
        "tran 50u 300m 0 50u".into(),
    ))
}

/// EG2 alone at SUSTAIN `sustain` (fraction) under one note from 10 ms to 0.4 s (ATTACK, DECAY and
/// RELEASE 0), saving the VCA envelope, the filters' normal (`eg2_vcf`) and REVERSE OUT (J23).
pub fn eg2_outputs_deck(build: Build, sustain: f64) -> Result<(String, String), String> {
    let mut panel = Panel::default();
    panel.eg2.sustain = sustain;
    let deck = filters::deck_with(&[Section::Eg2], false, &panel, &Trims::FACTORY, build)?;
    let deck = replace_once(
        &deck,
        "v_fixture_gate keyboard_normal_trigger 0 PWL(0 5 1m 5 1.01m 0 3m 0 3.01m 5)",
        "v_fixture_gate keyboard_normal_trigger 0 PWL(0 5 10m 5 10.01m 0 400m 0 400.01m 5)",
    )?;
    Ok((
        deck + ".save v(eg2_vca) v(eg2_vcf) v(eg2_reverse)\n",
        "tran 50u 450m 0 50u".into(),
    ))
}

// ---------------------------------------------------------------------------------------------
// FM MG and FM EG1 (VR15, VR16)

/// What drives the pitch modulation sum.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FmSource {
    /// The MG triangle at J4's normal held at this many volts (the jack's reading), EG1 at its full
    /// level (EG1 OUT 5 V: no EG1 modulation).
    Mg(f64),
    /// EG1 held at this many volts of EG1 OUT (J12), through the drawn KLM-128 VCO branch: its
    /// negative output (`eg1_negative`, which gives J12 = 2/3 of it + 5 V) driven, and R1 and R2.
    Eg1(f64),
}

/// Both VCOs at about MIDI 60 (2 V on VCO 1's CV, the keyboard's 1 V at MIDI 48 doubled) with the
/// total modulation sum, FM MG at `mg` and FM EG1 at `eg` (fractions), and `source` held.
pub fn fm_deck(build: Build, mg: f64, eg: f64, source: FmSource) -> Result<String, String> {
    let panel = Panel {
        pitch_mg_depth: mg,
        pitch_eg_depth: eg,
        ..Panel::default()
    };
    let deck = pitch::deck_with(
        &[Section::Vco1, Section::Vco2, Section::TotalModulation],
        &panel,
        &Trims::FACTORY,
        build,
    )?;
    let deck = replace_once(
        &deck,
        "v_fixture_pitch vco1_cv 0 4",
        "v_fixture_pitch vco1_cv 0 2",
    )?;
    let (mg_line, eg_line) = match source {
        FmSource::Mg(v) => (format!("v_fixture_mg mg_triangle 0 {v}"), eg1_branch(5.0)?),
        FmSource::Eg1(v) => ("v_fixture_mg mg_triangle 0 0".to_string(), eg1_branch(v)?),
    };
    let deck = replace_once(&deck, "v_fixture_mg mg_triangle 0 0", &mg_line)?;
    let deck = replace_once(&deck, "v_fixture_eg1 eg1_vco 0 0", eg_line.trim_end())?;
    Ok(deck + ".save v(vco1_saw) v(vco2_saw) v(exp_control)\n")
}

/// The drawn VCO branch of EG1's distribution (R1, R2) fed from `eg1_negative` at the level that
/// puts EG1 OUT at `eg1_out` volts.
fn eg1_branch(eg1_out: f64) -> Result<String, String> {
    let parts: Vec<_> = circuit::section_with(
        Section::Eg1,
        &Panel::default(),
        &Trims::FACTORY,
        Build::DRAWING,
    )?
    .into_iter()
    .filter(|p| (p.refdes == "R1" || p.refdes == "R2") && p.instance.is_empty())
    .collect();
    if parts.len() != 2
        || parts
            .iter()
            .any(|p| !p.nodes.iter().any(|n| n == "eg1_vco"))
    {
        return Err("EG1's VCO branch has changed".into());
    }
    let negative = 1.5 * (eg1_out - 5.0);
    Ok(format!(
        "v_fixture_eg1_negative eg1_negative 0 {negative}\n{}",
        netlist::elements(&parts)?
    ))
}

/// 0.2 s to settle the saws' coupling, then about 40 periods at `hz`.
pub fn fm_analysis(hz: f64) -> (String, f64) {
    let period = 1.0 / hz;
    let step = (period / 500.0).min(20e-6);
    let start = 0.25;
    let stop = start + (40.0 * period).max(0.02);
    (format!("tran {step:e} {stop:e} 0.2 {step:e}"), start)
}

/// (VCO 1, VCO 2) frequencies over the saved window.
pub fn fm_pitches(plot: &Plot, start: f64) -> Result<(f64, f64), String> {
    let t = real(plot, "time")?;
    Ok((
        r1::pitch(t, real(plot, "vco1_saw")?, start)?,
        r1::pitch(t, real(plot, "vco2_saw")?, start)?,
    ))
}

// ---------------------------------------------------------------------------------------------
// The filters' EG2 and MG depths (VR17, VR18, VR24, VR23)

/// `filter` at CUTOFF `cutoff` and PEAK 10, kicked as `self_oscillation_deck` kicks it, with its
/// EG2 depth at `eg` and MG depth at `mg` (fractions), EG2's filter output held at `eg2_vcf` volts
/// and the total modulation follower (`to_vcf`) at `to_vcf` volts. EG2's output is IC20.b's
/// (`eg2_vcf_drive`, EG2 less its SUSTAIN level), reaching the normals through the drawn R161 as on
/// the board, so both filters' EG2 depth pots load it.
#[allow(clippy::too_many_arguments)]
pub fn filter_mod_deck(
    filter: r1::Filter,
    cutoff: f64,
    eg: f64,
    mg: f64,
    eg2_vcf: f64,
    to_vcf: f64,
    trims: &Trims,
    build: Build,
) -> Result<String, String> {
    let mut panel = r1::filter_panel(build, filter, cutoff, 1.0)?;
    let f = match filter {
        r1::Filter::HighPass => &mut panel.high_pass,
        r1::Filter::LowPass => &mut panel.low_pass,
    };
    f.eg_depth = eg;
    f.modulation_depth = mg;
    let deck = r1::filter_bench(&panel, trims, build, r1::KICK)?
        + &format!(".save v({})\n", filter.output());
    let deck = replace_once(
        &deck,
        "v_fixture_filter_envelope eg2_vcf 0 0",
        &format!(
            "v_fixture_filter_envelope eg2_vcf_drive 0 {eg2_vcf}\n{}",
            r161()?.trim_end()
        ),
    )?;
    replace_once(
        &deck,
        "v_fixture_total to_vcf 0 0",
        &format!("v_fixture_total to_vcf 0 {to_vcf}"),
    )
}

/// EG2's R161 from its drawn section: IC20.b's output to the filters' EG2 normal.
fn r161() -> Result<String, String> {
    let parts: Vec<_> = circuit::section_with(
        Section::Eg2,
        &Panel::default(),
        &Trims::FACTORY,
        Build::DRAWING,
    )?
    .into_iter()
    .filter(|p| p.refdes == "R161" && p.instance.is_empty())
    .collect();
    if parts.len() != 1 || parts[0].nodes != ["eg2_vcf_drive", "eg2_vcf"] {
        return Err("EG2's R161 has changed".into());
    }
    netlist::elements(&parts)
}

/// The filter's self-oscillation with the bench of `filter_mod_deck`, Hz, from a first guess.
#[allow(clippy::too_many_arguments)]
pub fn filter_mod_pitch(
    ng: &Ngspice,
    root: &Path,
    filter: r1::Filter,
    cutoff: f64,
    eg: f64,
    mg: f64,
    eg2_vcf: f64,
    to_vcf: f64,
    trims: &Trims,
    build: Build,
    guess: f64,
) -> Result<f64, String> {
    let deck = filter_mod_deck(filter, cutoff, eg, mg, eg2_vcf, to_vcf, trims, build)?;
    let mut hz = guess;
    for _ in 0..4 {
        let (an, start) = r1::self_oscillation_analysis(hz);
        let got = r1::self_oscillation_pitch(&r1::run(ng, &deck, &an, root)?, filter, start)?;
        if (got / hz).log2().abs() < 0.5 {
            return Ok(got);
        }
        hz = got;
    }
    Ok(hz)
}

/// EG2 joined to both filters: `filter` at CUTOFF `cutoff`, PEAK 10, EG2 depth `eg`, EG2 at
/// SUSTAIN `sustain` with ATTACK and RELEASE 0, one note from 0.3 s to 0.9 s; saves the filter's
/// output and EG2's envelope. The pitch before the note is EG2 at rest; during it, EG2 held.
pub fn eg2_filter_deck(
    filter: r1::Filter,
    cutoff: f64,
    eg: f64,
    sustain: f64,
    trims: &Trims,
    build: Build,
) -> Result<String, String> {
    let mut panel = r1::filter_panel(build, filter, cutoff, 1.0)?;
    match filter {
        r1::Filter::HighPass => panel.high_pass.eg_depth = eg,
        r1::Filter::LowPass => panel.low_pass.eg_depth = eg,
    }
    panel.eg2.sustain = sustain;
    let deck = filters::deck_with(
        &[Section::HighPass, Section::LowPass, Section::Eg2],
        false,
        &panel,
        trims,
        build,
    )?;
    let deck = replace_once(
        &deck,
        "v_fixture_high_pass mixed 0 SIN(0 .001 500)",
        "v_fixture_high_pass mixed 0 PWL(0 0 1m 0 1.0001m 10m 1.01m 10m 1.0101m 0)",
    )?;
    let deck = replace_once(
        &deck,
        "v_fixture_gate keyboard_normal_trigger 0 PWL(0 5 1m 5 1.01m 0 3m 0 3.01m 5)",
        "v_fixture_gate keyboard_normal_trigger 0 PWL(0 5 300m 5 300.01m 0 900m 0 900.01m 5)",
    )?;
    Ok(deck + &format!(".save v({}) v(eg2_vca) v(eg2_vcf)\n", filter.output()))
}

// ---------------------------------------------------------------------------------------------
// The depth measures, as the analyses read them

/// Which pitch modulation pot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FmPot {
    /// FM MG (VR15), read against the MG triangle at its jack.
    Mg,
    /// FM EG1 (VR16), read against EG1 OUT.
    Eg1,
}

/// (VCO 1, VCO 2) Hz on `fm_deck`, from a first guess of 250 Hz.
pub fn fm_hz(
    ng: &Ngspice,
    root: &Path,
    build: Build,
    mg: f64,
    eg: f64,
    source: FmSource,
) -> Result<(f64, f64), String> {
    let deck = fm_deck(build, mg, eg, source)?;
    let mut hz = 250.0;
    for _ in 0..4 {
        let (an, start) = fm_analysis(hz);
        let (f1, f2) = fm_pitches(&r1::run(ng, &deck, &an, root)?, start)?;
        if (f1 / hz).log2().abs() < 0.5 {
            return Ok((f1, f2));
        }
        hz = f1;
    }
    Err("VCO 1 never settled".into())
}

/// VCO 1's pitch slope in cents per volt with `pot` at `fraction`, the other at 0: for FM MG the
/// secant over the triangle's measured extremes (-2.670 and +2.545 V, `round2-oscillators.md`),
/// for FM EG1 over EG1 OUT from 2.0 V to the measured full level, 4.876 V (the law is exponential,
/// so the secant is the slope the analysis fitted).
pub fn fm_cents_per_volt(
    ng: &Ngspice,
    root: &Path,
    build: Build,
    pot: FmPot,
    fraction: f64,
) -> Result<f64, String> {
    let (lo, hi, at): (f64, f64, fn(f64) -> FmSource) = match pot {
        FmPot::Mg => (-2.670, 2.545, FmSource::Mg),
        FmPot::Eg1 => (2.0, 4.876, FmSource::Eg1),
    };
    let (mg, eg) = match pot {
        FmPot::Mg => (fraction, 0.0),
        FmPot::Eg1 => (0.0, fraction),
    };
    let (a, _) = fm_hz(ng, root, build, mg, eg, at(lo))?;
    let (b, _) = fm_hz(ng, root, build, mg, eg, at(hi))?;
    Ok(1200.0 * (b / a).log2() / (hi - lo))
}

/// Which filter depth pot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Depth {
    /// The EG2 depth (VR17 high-pass, VR24 low-pass), read against EG2 OUT.
    Eg2,
    /// The MG depth (VR18 high-pass, VR23 low-pass), read against the MG triangle at its jack.
    Mg,
}

/// The filters' self-oscillation slope in octaves per volt with `filter`'s `depth` pot at
/// `fraction` and CUTOFF at `cutoff` (fraction), PEAK 10: for EG2 the secant from the held top
/// (`eg2_vcf` at 0 V, EG2 at sustain) down by `swing` volts, as the takes swing EG2 below its top;
/// for the MG the secant over a symmetric `swing` about 0 V, as the triangle swings. The swing is
/// chosen so the pitch moves about an octave: `swing` = min(4 V, 1 / the slope at 0.25 V).
#[allow(clippy::too_many_arguments)]
pub fn filter_depth(
    ng: &Ngspice,
    root: &Path,
    build: Build,
    trims: &Trims,
    filter: r1::Filter,
    depth: Depth,
    fraction: f64,
    cutoff: f64,
) -> Result<f64, String> {
    let guess = match filter {
        r1::Filter::LowPass => 53.0,
        r1::Filter::HighPass => 57.0,
    };
    let (eg, mg) = match depth {
        Depth::Eg2 => (fraction, 0.0),
        Depth::Mg => (0.0, fraction),
    };
    let slope = |swing: f64| -> Result<f64, String> {
        let (a, b) = match depth {
            Depth::Eg2 => ((-swing, 0.0), (0.0, 0.0)),
            Depth::Mg => ((0.0, -swing / 2.0), (0.0, swing / 2.0)),
        };
        let fa = filter_mod_pitch(
            ng, root, filter, cutoff, eg, mg, a.0, a.1, trims, build, guess,
        )?;
        let fb = filter_mod_pitch(
            ng, root, filter, cutoff, eg, mg, b.0, b.1, trims, build, guess,
        )?;
        Ok((fb / fa).log2() / swing)
    };
    let first = slope(0.25)?;
    let swing = (1.0 / first.max(1e-6)).min(4.0);
    if (swing / 0.25 - 1.0).abs() < 0.2 {
        return Ok(first);
    }
    slope(swing)
}

// ---------------------------------------------------------------------------------------------
// VCO 2 PITCH (VR2.PITCH)

/// VCO 2 alone at about MIDI 60 (2 V on VCO 1's CV, through J24's normal) with PITCH at
/// `fraction`, saving its saw.
pub fn pitch2_deck(build: Build, fraction: f64) -> Result<String, String> {
    let panel = Panel {
        interval: fraction,
        ..Panel::default()
    };
    let deck = pitch::deck_with(&[Section::Vco2], &panel, &Trims::FACTORY, build)?;
    let deck = replace_once(
        &deck,
        "v_fixture_pitch vco1_cv 0 4",
        "v_fixture_pitch vco1_cv 0 2",
    )?;
    Ok(deck + ".save v(vco2_saw)\n")
}

/// VCO 2's frequency with PITCH at `fraction`, Hz.
pub fn pitch2_hz(ng: &Ngspice, root: &Path, build: Build, fraction: f64) -> Result<f64, String> {
    let deck = pitch2_deck(build, fraction)?;
    let mut hz = 250.0;
    for _ in 0..4 {
        let (an, start) = fm_analysis(hz);
        let plot = r1::run(ng, &deck, &an, root)?;
        let got = r1::pitch(real(&plot, "time")?, real(&plot, "vco2_saw")?, start)?;
        if (got / hz).log2().abs() < 0.5 {
            return Ok(got);
        }
        hz = got;
    }
    Err("VCO 2 never settled".into())
}

/// VCO 2 PITCH at `fraction` in cents against its centre (fraction 0.5, the wiper at 0 V).
pub fn pitch2_cents(ng: &Ngspice, root: &Path, build: Build, fraction: f64) -> Result<f64, String> {
    Ok(1200.0 * (pitch2_hz(ng, root, build, fraction)? / pitch2_hz(ng, root, build, 0.5)?).log2())
}

// ---------------------------------------------------------------------------------------------
// REV 2's high-pass CUTOFF and both REV 2 PEAK laws (round2-filters.md, sections 1 and 3)

/// REV 2's high-pass at PEAK 10, Hz at CUTOFF marks 0 to 10 (`laws.REV2_HP_CUTOFF_selfosc_hz`);
/// mark 6 comes from the quiet stretch of the PEAK sweep take, the knob as the PEAK law's takes
/// set it.
pub const SELF_HP_REV2: [f64; 11] = [
    33.173, 38.005, 59.362, 115.727, 236.642, 482.079, 954.593, 2201.58, 5352.785, 11513.102,
    14863.053,
];

/// REV 2's peak at CUTOFF 6, 0.3 V p-p, dB at PEAK marks 0 to 7 (high-pass; it oscillates alone
/// from 8) and 0 to 8 (low-pass; from 9). The high-pass is read relative to the open take, as
/// `reference_2026_11_23::resonance` reads it (`peak.re_open_db` of `R2-SW-HP06-pkN`): the
/// analysis read marks 0 to 5 and 7 so, and mark 6 relative to a median over 3992 to 8000 Hz
/// standing 0.46 dB above the open take (11.10 dB re that median, 11.56 dB re open).
pub const PEAK_HP_REV2_DB: [f64; 8] = [0.01, 0.06, 1.12, 3.07, 5.31, 8.2, 11.56, 14.62];
pub const PEAK_LP_REV2_DB: [f64; 9] = [0.07, 0.08, 0.07, 0.94, 2.72, 4.96, 7.81, 12.06, 15.06];

/// The 1/Q zero the analysis gives on the straight line through the non-oscillating marks (3 to 7
/// high-pass, 3 to 8 low-pass): where the PEAK law puts the circuit's onset.
pub const ONSET_HP_REV2: f64 = 7.82;
pub const ONSET_LP_REV2: f64 = 8.36;

/// The oscillation at CUTOFF 6 (the passband's reference corner, as the round-1 benches use
/// `SELF_LP` and `SELF_HP`): REV 2's high-pass from round 2, its low-pass from round 1.
pub fn corner_rev2(filter: r1::Filter) -> f64 {
    match filter {
        r1::Filter::HighPass => SELF_HP_REV2[6],
        r1::Filter::LowPass => 1147.8,
    }
}

/// `filter`'s peak above its passband on the REV 2 build at (cutoff, peak) fractions, relative to
/// the open setting: (frequency, dB), as `reference_2026_11_23::peak_at` reads REV 1.
#[allow(clippy::too_many_arguments)]
pub fn peak_rev2(
    ng: &Ngspice,
    root: &Path,
    build: Build,
    trims: &Trims,
    filter: r1::Filter,
    cutoff: f64,
    peak: f64,
) -> Result<(f64, f64), String> {
    let open = r1::run(
        ng,
        &r1::filter_ac_deck(&r1::open_panel(build)?, trims, build)?,
        r1::FILTER_AC_ANALYSIS,
        root,
    )?;
    let plot = r1::run(
        ng,
        &r1::filter_ac_deck(
            &r1::filter_panel(build, filter, cutoff, peak)?,
            trims,
            build,
        )?,
        r1::FILTER_AC_ANALYSIS,
        root,
    )?;
    r1::resonance(
        &r1::relative_response(&plot, &open, filter)?,
        filter,
        corner_rev2(filter),
    )
}

// ---------------------------------------------------------------------------------------------
// The PEAK limiter against the takes' 2 V p-p compression (the build report's question 5)

/// Both filters with `filter` at (cutoff, peak) fractions, driven at the high-pass input by a sine
/// of `amp` volts peak at `hz`; saves the filter's output.
#[allow(clippy::too_many_arguments)]
pub fn drive_deck(
    filter: r1::Filter,
    cutoff: f64,
    peak: f64,
    amp: f64,
    hz: f64,
    trims: &Trims,
    build: Build,
) -> Result<String, String> {
    Ok(r1::filter_bench(
        &r1::filter_panel(build, filter, cutoff, peak)?,
        trims,
        build,
        &format!("SIN(0 {amp:e} {hz:e})"),
    )? + &format!(".save v({})\n", filter.output()))
}

/// The fundamental's peak amplitude at `filter`'s output under `drive_deck`, after 0.15 s or 150
/// periods to settle, over 40 periods.
#[allow(clippy::too_many_arguments)]
pub fn driven_amplitude(
    ng: &Ngspice,
    root: &Path,
    filter: r1::Filter,
    cutoff: f64,
    peak: f64,
    amp: f64,
    hz: f64,
    trims: &Trims,
    build: Build,
) -> Result<f64, String> {
    let period = 1.0 / hz;
    let start = (0.15_f64).max(150.0 * period);
    let stop = start + 40.0 * period;
    let step = period / 200.0;
    let plot = r1::run(
        ng,
        &drive_deck(filter, cutoff, peak, amp, hz, trims, build)?,
        &format!("tran {step:e} {stop:e} {start:e} {step:e}"),
        root,
    )?;
    Ok(r1::harmonics(
        real(&plot, "time")?,
        real(&plot, filter.output())?,
        hz,
        start,
        1,
    )?[0])
}

/// `filter`'s self-oscillation at CUTOFF `cutoff` and PEAK 10: (Hz, the fundamental's peak
/// amplitude), from a first guess.
pub fn oscillation(
    ng: &Ngspice,
    root: &Path,
    filter: r1::Filter,
    cutoff: f64,
    trims: &Trims,
    build: Build,
    guess: f64,
) -> Result<(f64, f64), String> {
    let deck = r1::self_oscillation_deck(filter, cutoff, trims, build)?;
    let mut hz = guess;
    for _ in 0..4 {
        let (an, start) = r1::self_oscillation_analysis(hz);
        let plot = r1::run(ng, &deck, &an, root)?;
        let got = r1::self_oscillation_pitch(&plot, filter, start)?;
        if (got / hz).log2().abs() < 0.5 {
            let a = r1::harmonics(
                real(&plot, "time")?,
                real(&plot, filter.output())?,
                got,
                start,
                1,
            )?;
            return Ok((got, a[0]));
        }
        hz = got;
    }
    Err("no steady oscillation".into())
}

// ---------------------------------------------------------------------------------------------
// PWM IN: VCO 1's jack at VR9's top (the K-2's; not on the drawing), the build report's part
// "PWM IN"

/// PWM IN's depth measured in round 2 (round2-oscillators.md, PWM IN law): (PW mark, the high
/// share's slope in points per volt, the volts each side of 0 V its straight line was fitted over).
pub const PWM_SLOPE: [(usize, f64, f64); 5] = [
    (2, 3.19, 5.0),
    (4, 7.79, 3.8),
    (6, 11.88, 2.5),
    (8, 16.31, 1.8),
    (10, 19.87, 1.5),
];
/// The high share at 0 V on PWM IN, per cent: 50.4 to 50.6 at PW 2 to 10 (a square).
pub const PWM_SQUARE: (f64, f64) = (50.4, 50.6);
/// Where the pulse closes and VCO 1 falls silent, volts on PWM IN: (PW mark, positive, negative).
/// At PW 2 and 4 it never does within ±5 V.
#[allow(clippy::approx_constant)] // PW 8's +3.14 V is a measurement, not pi.
pub const PWM_SILENT: [(usize, f64, f64); 3] =
    [(6, 4.16, -4.15), (8, 3.14, -3.01), (10, 2.53, -2.48)];

/// VCO 1's pulse at about MIDI 48 (`reference_2026_11_23::pulse_deck`) with PW at `fraction` and
/// VR9's top driven at `volts` from a low impedance, as a cable into PWM IN drives it. On a build
/// with the jack (`circuit::PwmIn`) the cable opens the jack's normal (`PwmIn.normal`), as `voice`
/// opens a patched jack's normal; on a drawn build, which has no jack, the bench drives VR9's top
/// in place of R10 and R11 (round 2's proposal bench).
pub fn pwm_deck(build: Build, fraction: f64, volts: f64) -> Result<String, String> {
    let deck = r1::pulse_deck(build, false, fraction, 1.0)?;
    let jack = build.pwm_in.jack();
    let source = format!("v_bench_pwm_in vco1_pw_reference 0 {volts}\n");
    let mut out = String::new();
    let (mut r10, mut r11, mut normal) = (0, 0, 0);
    for line in deck.lines() {
        let drawn_divider = !jack && line.contains("vco1_pw_reference");
        if jack && line.ends_with(" $ PwmIn.normal") {
            normal += 1;
            out.push_str(&source);
        } else if drawn_divider && line.ends_with(" $ R10") {
            r10 += 1;
            out.push_str(&source);
        } else if drawn_divider && line.ends_with(" $ R11") {
            r11 += 1;
        } else {
            out.push_str(line);
            out.push('\n');
        }
    }
    let expected = if jack { (0, 0, 1) } else { (1, 1, 0) };
    if (r10, r11, normal) != expected {
        return Err("VCO 1's PW normal has changed".into());
    }
    Ok(out)
}

/// The high share of VCO 1's pulse (the comparator high), per cent, on `pwm_deck` (`None` without
/// a pulse). A positive voltage widens the high part, as on the hardware.
pub fn pwm_high_share(
    ng: &Ngspice,
    root: &Path,
    build: Build,
    fraction: f64,
    volts: f64,
) -> Result<Option<f64>, String> {
    let (an, start) = r1::pulse_analysis(130.0, 12.0);
    match r1::pulse_high_share(
        &r1::run(ng, &pwm_deck(build, fraction, volts)?, &an, root)?,
        false,
        start,
    ) {
        Ok((_, high)) => Ok(Some(100.0 * high)),
        // At the pulse's closing it fires only now and then: fewer than three edges in twelve
        // periods counts as closed, as the hardware's analysis calls it silent.
        Err(e) if e.starts_with("no pulse") || e == "too few pulse edges" => Ok(None),
        Err(e) => Err(e),
    }
}

/// PWM IN at PW `mark` (through the build's PW taper), as round 2's analysis fitted it: the high
/// share's least-squares slope over 0, ±`span` / 2 and ±`span` volts, points per volt, and the high
/// share at 0 V, per cent. Errors where the pulse closes inside the span.
pub fn pwm_slope_at(
    ng: &Ngspice,
    root: &Path,
    build: Build,
    mark: f64,
    span: f64,
) -> Result<(f64, f64), String> {
    let f = dial(crate::patches::Control::PulseWidth, mark, build)?;
    let mut points = Vec::new();
    for v in [-span, -0.5 * span, 0.0, 0.5 * span, span] {
        let high = pwm_high_share(ng, root, build, f, v)?
            .ok_or(format!("PW {mark}: no pulse at {v} V"))?;
        points.push((v, high));
    }
    let sxx: f64 = points.iter().map(|p| p.0 * p.0).sum();
    let sxy: f64 = points.iter().map(|p| p.0 * p.1).sum();
    Ok((sxy / sxx, points[2].1))
}

/// The volts on PWM IN at PW `mark` where the pulse closes, on the side of `limit`, by bisection to
/// `tol` volts between 0 V (a pulse) and `limit` (none).
pub fn pwm_closing_at(
    ng: &Ngspice,
    root: &Path,
    build: Build,
    mark: f64,
    limit: f64,
    tol: f64,
) -> Result<f64, String> {
    let f = dial(crate::patches::Control::PulseWidth, mark, build)?;
    let (mut lo, mut hi) = (0.0, limit);
    if pwm_high_share(ng, root, build, f, hi)?.is_some() {
        return Err(format!("PW {mark}: a pulse still at {hi} V"));
    }
    while (hi - lo).abs() > tol {
        let mid = 0.5 * (lo + hi);
        match pwm_high_share(ng, root, build, f, mid)? {
            Some(_) => lo = mid,
            None => hi = mid,
        }
    }
    Ok(0.5 * (lo + hi))
}

// ---------------------------------------------------------------------------------------------
// Each knob set by its dial mark through the build's taper (`Control::electrical_with`)

fn dial(control: crate::patches::Control, mark: f64, build: Build) -> Result<f64, String> {
    use crate::patches::{AudioLaw, Control};
    // VCO 2 PITCH is bipolar: its drawn position is the mark less 5.
    let position = if control == Control::Interval {
        mark - 5.0
    } else {
        mark
    };
    control.electrical_with(position, AudioLaw::GenericTwoDecades, build)
}

/// VCO 1's pitch slope at `pot`'s `mark`, cents per volt (`fm_cents_per_volt`).
pub fn fm_at(
    ng: &Ngspice,
    root: &Path,
    build: Build,
    pot: FmPot,
    mark: f64,
) -> Result<f64, String> {
    use crate::patches::Control;
    let control = match pot {
        FmPot::Mg => Control::PitchMg,
        FmPot::Eg1 => Control::PitchEg,
    };
    fm_cents_per_volt(ng, root, build, pot, dial(control, mark, build)?)
}

/// The filter's depth slope at `depth`'s `mark` with CUTOFF at mark 2 and PEAK 10, octaves per
/// volt (`filter_depth`), as the depth takes set them.
pub fn filter_depth_at(
    ng: &Ngspice,
    root: &Path,
    build: Build,
    trims: &Trims,
    filter: r1::Filter,
    depth: Depth,
    mark: f64,
) -> Result<f64, String> {
    use crate::patches::Control;
    let (control, cutoff) = match (filter, depth) {
        (r1::Filter::LowPass, Depth::Eg2) => (Control::LpEg, Control::LpCutoff),
        (r1::Filter::LowPass, Depth::Mg) => (Control::LpMg, Control::LpCutoff),
        (r1::Filter::HighPass, Depth::Eg2) => (Control::HpEg, Control::HpCutoff),
        (r1::Filter::HighPass, Depth::Mg) => (Control::HpMg, Control::HpCutoff),
    };
    filter_depth(
        ng,
        root,
        build,
        trims,
        filter,
        depth,
        dial(control, mark, build)?,
        dial(cutoff, 2.0, build)?,
    )
}

/// VCO 2 PITCH at `mark` (0 to 10, the centre at 5) in cents against the centre.
pub fn pitch2_at(ng: &Ngspice, root: &Path, build: Build, mark: f64) -> Result<f64, String> {
    use crate::patches::Control;
    let f = dial(Control::Interval, mark, build)?;
    let centre = dial(Control::Interval, 5.0, build)?;
    Ok(1200.0 * (pitch2_hz(ng, root, build, f)? / pitch2_hz(ng, root, build, centre)?).log2())
}

/// A REV 2 filter's peak above its passband at PEAK `mark` and CUTOFF 6: (Hz, dB).
pub fn peak_rev2_at(
    ng: &Ngspice,
    root: &Path,
    build: Build,
    trims: &Trims,
    filter: r1::Filter,
    mark: f64,
) -> Result<(f64, f64), String> {
    use crate::patches::Control;
    let (c, p) = match filter {
        r1::Filter::HighPass => (Control::HpCutoff, Control::HpPeak),
        r1::Filter::LowPass => (Control::LpCutoff, Control::LpPeak),
    };
    peak_rev2(
        ng,
        root,
        build,
        trims,
        filter,
        dial(c, 6.0, build)?,
        dial(p, mark, build)?,
    )
}
