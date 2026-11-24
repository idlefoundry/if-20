//! The benches behind the calibration `REFERENCE_2026_11_23`
//! (`docs/work/reference-2026-11-23-build-report.md`): each block isolated as its fit ran it in
//! ngspice 47, and the quantity the hardware reference's analysis measured on it
//! (`docs/calibration/reference-2026-11-23/`). The fits themselves are
//! `examples/reference_2026_11_23_fit.rs`; the tests re-run a few of these benches against the
//! committed fits.
use crate::{filters, models, netlist, pitch, power};
use ms20_circuit::{
    Panel, Trims,
    circuit::{self, Build},
    panel::{WaveformOne, WaveformTwo},
    part::Section,
};
use plugin_kit_spice::{Ngspice, Plot};
use std::{fmt::Write, path::Path};

/// One analysis of `deck`, cached under `root` by the deck's digest (`power::run_cached`).
pub fn run(ng: &Ngspice, deck: &str, analysis: &str, root: &Path) -> Result<Plot, String> {
    Ok(power::run_cached(ng, deck, &[analysis], root)?.remove(0))
}

fn replace_once(deck: &str, old: &str, new: &str) -> Result<String, String> {
    if deck.matches(old).count() != 1 {
        return Err(format!("the bench line {old:?} has changed"));
    }
    Ok(deck.replace(old, new))
}

fn real<'a>(plot: &'a Plot, name: &str) -> Result<&'a [f64], String> {
    plot.get(name).ok_or_else(|| format!("missing {name}"))
}

fn magnitude(plot: &Plot, name: &str) -> Result<Vec<f64>, String> {
    Ok(plot
        .complex_vec(name)
        .ok_or_else(|| format!("missing {name}"))?
        .iter()
        .map(|(a, b)| a.hypot(*b))
        .collect())
}

/// The frequency axis of an AC plot.
fn frequency(plot: &Plot) -> Result<Vec<f64>, String> {
    Ok(plot
        .complex_vec("frequency")
        .ok_or("missing frequency")?
        .iter()
        .map(|c| c.0)
        .collect())
}

fn isolated(build: Build) -> String {
    let mut s = String::from(
        "MS-20 reference 2026-11-23 fit bench\n.temp 25\n.options method=gear maxord=2\n",
    );
    s.push_str(&models::library_for(build));
    for (rail, volts) in circuit::RAILS {
        writeln!(s, "v_rail_{rail} {rail} 0 {volts}").expect("write a string");
    }
    s
}

// ---------------------------------------------------------------------------------------------
// Rising crossings and periodic measures

/// Rising crossings of `y` through `level` (linear interpolation) at or after `from`.
pub fn rising(t: &[f64], y: &[f64], level: f64, from: f64) -> Vec<f64> {
    let mut out = Vec::new();
    for i in 1..t.len() {
        if t[i - 1] < from {
            continue;
        }
        let (a, b) = (y[i - 1] - level, y[i] - level);
        if a < 0.0 && b >= 0.0 {
            out.push(t[i - 1] + (t[i] - t[i - 1]) * (-a) / (b - a));
        }
    }
    out
}

/// Falling crossings of `y` through `level` at or after `from`.
pub fn falling(t: &[f64], y: &[f64], level: f64, from: f64) -> Vec<f64> {
    let neg: Vec<f64> = y.iter().map(|v| -v).collect();
    rising(t, &neg, -level, from)
}

/// The mean of `y` over `t >= from` (trapezoidal).
pub fn mean_after(t: &[f64], y: &[f64], from: f64) -> f64 {
    let (mut area, mut span) = (0.0, 0.0);
    for i in 1..t.len() {
        if t[i - 1] >= from {
            let dt = t[i] - t[i - 1];
            area += 0.5 * (y[i] + y[i - 1]) * dt;
            span += dt;
        }
    }
    area / span
}

/// The frequency of `y` from its rising crossings through its mean over `t >= from`.
pub fn pitch(t: &[f64], y: &[f64], from: f64) -> Result<f64, String> {
    let c = rising(t, y, mean_after(t, y, from), from);
    if c.len() < 4 {
        return Err(format!("{} crossings: no steady oscillation", c.len()));
    }
    Ok((c.len() - 1) as f64 / (c[c.len() - 1] - c[0]))
}

// ---------------------------------------------------------------------------------------------
// Decision 5: PINK's pole

/// The noise section with an AC source in place of the lab's seeded noise (`aux::noise_voltage`'s
/// `v_noise_series`), to read PINK against WHITE.
pub fn pink_deck(build: Build) -> Result<String, String> {
    let mut s = isolated(build);
    s.push_str(&netlist::elements(&circuit::section_with(
        Section::Noise,
        &Panel::default(),
        &Trims::FACTORY,
        build,
    )?)?);
    s.push_str("v_noise_series noise_junction 0 DC 0 AC 1\n.save v(white) v(pink)\n");
    Ok(s)
}
pub const PINK_ANALYSIS: &str = "ac dec 50 1 100k";

/// PINK over WHITE as the session's analysis fitted it: g / (1 + (f / fc)^2) in power, by least
/// squares in dB from 5 Hz to 20 kHz over a fine grid of fc; returns (fc, g in dB, rms in dB).
pub fn pink_pole(plot: &Plot) -> Result<(f64, f64, f64), String> {
    let f = frequency(plot)?;
    let (w, p) = (magnitude(plot, "white")?, magnitude(plot, "pink")?);
    let pts: Vec<(f64, f64)> = f
        .iter()
        .zip(w.iter().zip(&p))
        .filter(|(f, _)| (5.0..=20000.0).contains(*f))
        .map(|(f, (w, p))| (*f, 20.0 * (p / w).log10()))
        .collect();
    if pts.len() < 50 {
        return Err("short PINK sweep".into());
    }
    let mut best = (f64::INFINITY, 0.0, 0.0);
    let mut fc = 10.0;
    while fc < 100.0 {
        let shape: Vec<f64> = pts
            .iter()
            .map(|(f, _)| -10.0 * (1.0 + (f / fc).powi(2)).log10())
            .collect();
        let g = pts.iter().zip(&shape).map(|((_, r), s)| r - s).sum::<f64>() / pts.len() as f64;
        let rms = (pts
            .iter()
            .zip(&shape)
            .map(|((_, r), s)| (r - s - g).powi(2))
            .sum::<f64>()
            / pts.len() as f64)
            .sqrt();
        if rms < best.0 {
            best = (rms, fc, g);
        }
        fc *= 1.0002;
    }
    Ok((best.1, best.2, best.0))
}

// ---------------------------------------------------------------------------------------------
// Decision 6: the VCA

/// The VCA alone at VOLUME 10, LP OUT driven by an AC source and EG2's buffer held at `eg2` volts.
pub fn vca_deck(build: Build, eg2: f64) -> Result<String, String> {
    let panel = Panel {
        volume: 1.0,
        ..Panel::default()
    };
    let deck = filters::deck_with(&[Section::VcaOutput], false, &panel, &Trims::FACTORY, build)?;
    let deck = replace_once(
        &deck,
        "v_fixture_vca_input lp_out 0 SIN(0 .1 500)",
        "v_fixture_vca_input lp_out 0 DC 0 AC 1",
    )?;
    let deck = replace_once(
        &deck,
        "v_fixture_vca_envelope eg2_vca 0 5",
        &format!("v_fixture_vca_envelope eg2_vca 0 {eg2}"),
    )?;
    Ok(deck + ".save v(signal_output)\n")
}
pub const VCA_ANALYSIS: &str = "ac lin 1 1000 1000";

/// The VCA at VOLUME 10 with EG2's buffer at `eg2` volts and LP OUT driven by a 1 kHz sine of `amp`
/// volts peak, for its gain against the signal's level (a transient over 30 ms).
pub fn vca_large_deck(build: Build, eg2: f64, amp: f64) -> Result<String, String> {
    replace_once(
        &vca_deck(build, eg2)?,
        "v_fixture_vca_input lp_out 0 DC 0 AC 1",
        &format!("v_fixture_vca_input lp_out 0 SIN(0 {amp:e} 1000)"),
    )
}
pub const VCA_LARGE_ANALYSIS: &str = "tran 2u 30m 0 2u";
/// The fundamental's gain from LP OUT to SIGNAL OUT under `vca_large_deck`, over the last 20 ms.
pub fn vca_large_gain(plot: &Plot, amp: f64) -> Result<f64, String> {
    let h = harmonics(
        real(plot, "time")?,
        real(plot, "signal_output")?,
        1000.0,
        0.01,
        1,
    )?;
    Ok(h[0] / amp)
}

/// The 1 kHz gain from LP OUT to SIGNAL OUT.
pub fn vca_gain(plot: &Plot) -> Result<f64, String> {
    Ok(magnitude(plot, "signal_output")?[0])
}

// ---------------------------------------------------------------------------------------------
// Decision 1: LEVEL

/// The mixer with one saw driven by an AC source at the VCO's buffer side (so VCO 1's R4 or the
/// reference's 100 kΩ on VCO 2 sits between it and the pot, as on the board), the other at 0 V.
pub fn level_deck(build: Build, two: bool, fraction: f64) -> Result<String, String> {
    let panel = Panel {
        waveform_one: WaveformOne::Saw,
        waveform_two: WaveformTwo::Saw,
        mixer_one: if two { 0.0 } else { fraction },
        mixer_two: if two { fraction } else { 0.0 },
        ..Panel::default()
    };
    let mut deck = pitch::deck_with(&[Section::Mixer], &panel, &Trims::FACTORY, build)?;
    if two {
        deck = replace_once(
            &deck,
            "v_fixture_saw2 vco2_saw 0 SIN(0 .5 700)",
            "v_fixture_saw2 vco2_saw 0 DC 0 AC 1",
        )?;
        deck = replace_once(
            &deck,
            "v_fixture_saw1 vco1_saw_wave 0 SIN(0 1 500)",
            "v_fixture_saw1 vco1_saw_wave 0 0",
        )?;
    } else {
        let r4: Vec<_> = circuit::section_with(Section::Vco1, &panel, &Trims::FACTORY, build)?
            .into_iter()
            .filter(|p| p.refdes == "R4")
            .collect();
        if r4.len() != 1 || r4[0].nodes != ["vco1_saw", "vco1_saw_wave"] {
            return Err("VCO 1's R4 has changed".into());
        }
        deck = replace_once(
            &deck,
            "v_fixture_saw1 vco1_saw_wave 0 SIN(0 1 500)",
            &format!(
                "v_fixture_saw1 vco1_saw 0 DC 0 AC 1\n{}",
                netlist::elements(&r4)?.trim_end()
            ),
        )?;
        deck = replace_once(
            &deck,
            "v_fixture_saw2 vco2_saw 0 SIN(0 .5 700)",
            "v_fixture_saw2 vco2_saw 0 0",
        )?;
    }
    for (old, new) in [
        (
            "v_fixture_pulse1_level vco1_pulse 0 SIN(0 1 500)",
            "v_fixture_pulse1_level vco1_pulse 0 0",
        ),
        (
            "v_fixture_triangle vco1_triangle 0 SIN(0 1 500)",
            "v_fixture_triangle vco1_triangle 0 0",
        ),
        (
            "v_fixture_pulse2_level vco2_vco2_pulse 0 SIN(0 .5 700)",
            "v_fixture_pulse2_level vco2_vco2_pulse 0 0",
        ),
        (
            "v_fixture_ring ring_wave 0 SIN(0 1 900)",
            "v_fixture_ring ring_wave 0 0",
        ),
    ] {
        deck = replace_once(&deck, old, new)?;
    }
    Ok(deck + ".save v(mixed)\n")
}
pub const LEVEL_ANALYSIS: &str = "ac lin 1 1000 1000";

pub fn level_gain(plot: &Plot) -> Result<f64, String> {
    Ok(magnitude(plot, "mixed")?[0])
}

// ---------------------------------------------------------------------------------------------
// Decisions 1 and 2: the filters

/// Which filter a bench reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    HighPass,
    LowPass,
}
impl Filter {
    pub fn output(self) -> &'static str {
        match self {
            Self::HighPass => "hp_out",
            Self::LowPass => "lp_out",
        }
    }
}

/// The open setting's CUTOFF fractions (high-pass, low-pass): the clone's open take had HP CUTOFF
/// at dial 0 and LP CUTOFF at dial 10, so these are those dials through `build`'s CUTOFF tapers.
/// On a drawn build that is the tracks' ends, 0 and 1; on the reference builds the laws' marks 0 and
/// 10 (REV 1: 0.07595 and 1; REV 2: 0.16978 and 0.93149). The fits before the build report's part
/// "Open take through the laws" set 0 and 1 on every build.
pub fn open_cutoffs(build: Build) -> Result<(f64, f64), String> {
    use crate::patches::Control;
    Ok((
        dial(Control::HpCutoff, 0.0, build)?,
        dial(Control::LpCutoff, 10.0, build)?,
    ))
}

/// The open setting itself (both filters open, PEAK 0), the take every PEAK reading divides by.
pub fn open_panel(build: Build) -> Result<Panel, String> {
    filter_panel(build, Filter::LowPass, open_cutoffs(build)?.1, 0.0)
}

/// Both filters with `filter` at (cutoff, peak) fractions and the other at its open dial
/// (`open_cutoffs`) and PEAK 0, as the clone's takes left it.
pub fn filter_panel(build: Build, filter: Filter, cutoff: f64, peak: f64) -> Result<Panel, String> {
    let (hp, lp) = open_cutoffs(build)?;
    let mut panel = Panel::default();
    panel.high_pass.cutoff = hp;
    panel.high_pass.peak = 0.0;
    panel.low_pass.cutoff = lp;
    panel.low_pass.peak = 0.0;
    match filter {
        Filter::HighPass => {
            panel.high_pass.cutoff = cutoff;
            panel.high_pass.peak = peak;
        }
        Filter::LowPass => {
            panel.low_pass.cutoff = cutoff;
            panel.low_pass.peak = peak;
        }
    }
    Ok(panel)
}

/// Both filters at `panel`, the high-pass input driven by `source` (a source specification), and
/// LP OUT loaded by the build's VCA at SUSTAIN 10 as the voice loads it. LP OUT is inside the
/// low-pass's PEAK loop (through C32 or C7), so the load moves its low CUTOFF marks by tens of cents;
/// the fits before the owner's answers ran without it (the build report's part "Owner's answers").
pub fn filter_bench(
    panel: &Panel,
    trims: &Trims,
    build: Build,
    source: &str,
) -> Result<String, String> {
    filter_bench_with(panel, trims, build, source, Some(build.vca))
}
/// SUSTAIN 10's level on the reference build (R169 4.12 kΩ), volts: EG2's buffer under the VCA load.
pub const SUSTAIN_TOP: f64 = 5.07;
/// As `filter_bench`, with LP OUT loaded by `load`'s input, or open (`None`, as the fits before the
/// owner's answers ran).
pub fn filter_bench_with(
    panel: &Panel,
    trims: &Trims,
    build: Build,
    source: &str,
    load: Option<circuit::Vca>,
) -> Result<String, String> {
    let deck = filters::deck_with(
        &[Section::HighPass, Section::LowPass],
        false,
        panel,
        trims,
        build,
    )?;
    let deck = replace_once(
        &deck,
        "v_fixture_high_pass mixed 0 SIN(0 .001 500)",
        &format!("v_fixture_high_pass mixed 0 {source}"),
    )?;
    match load {
        Some(vca) => with_vca_load(&deck, build, vca, SUSTAIN_TOP),
        None => Ok(deck),
    }
}

/// `deck` (a filter bench) with LP OUT loaded by `vca`'s input as the voice loads it: the VCA section
/// at VOLUME 10 with EG2's buffer held at `eg2` volts and J22 open as drawn. The filter fits ran
/// without it; this bench re-verifies them under either VCA.
pub fn with_vca_load(
    deck: &str,
    build: Build,
    vca: circuit::Vca,
    eg2: f64,
) -> Result<String, String> {
    let panel = Panel {
        volume: 1.0,
        ..Panel::default()
    };
    let parts = circuit::section_with(
        Section::VcaOutput,
        &panel,
        &Trims::FACTORY,
        Build { vca, ..build },
    )?;
    Ok(format!(
        "{deck}{}v_fixture_vca_envelope eg2_vca 0 {eg2}\n",
        netlist::elements(&parts)?
    ))
}

/// The filters' small-signal response at the high-pass input (`filter_ac`'s bench).
pub fn filter_ac_deck(panel: &Panel, trims: &Trims, build: Build) -> Result<String, String> {
    Ok(filter_bench(panel, trims, build, "DC 0 AC 1")? + ".save v(lp_out) v(hp_out)\n")
}
pub const FILTER_AC_ANALYSIS: &str = "ac dec 96 10 40000";

/// `filter`'s response in dB relative to the open setting's (`open`, the same bench at LP 10,
/// HP 0, PEAK 0), each read at the filter's own output, as the session's analysis divides each take
/// by its open take at the same output (main, after both filters). There the open low-pass is in
/// both takes and cancels, so the high-pass is read as `hp_out` over the open take's `hp_out`
/// (`lp_out` over `lp_out` gives the same to 0.001 dB; the build report's part "High-pass PEAK
/// reading"). Round 1 divided `hp_out` by the open take's `lp_out`, which left the open low-pass's
/// roll-off above 10 kHz in the high-pass's passband.
pub fn relative_response(
    plot: &Plot,
    open: &Plot,
    filter: Filter,
) -> Result<Vec<(f64, f64)>, String> {
    relative_response_at(plot, filter.output(), open, filter.output())
}

/// `plot`'s node `node` in dB relative to `open`'s node `open_node`, at each frequency.
pub fn relative_response_at(
    plot: &Plot,
    node: &str,
    open: &Plot,
    open_node: &str,
) -> Result<Vec<(f64, f64)>, String> {
    let f = frequency(plot)?;
    let (h, o) = (magnitude(plot, node)?, magnitude(open, open_node)?);
    if f.len() != o.len() || frequency(open)? != f {
        return Err("open sweep differs".into());
    }
    Ok(f.into_iter()
        .zip(h.iter().zip(&o))
        .map(|(f, (h, o))| (f, 20.0 * (h / o).log10()))
        .collect())
}

/// The resonant peak, dB, as the session's analysis reads it: the response's maximum over 25 Hz
/// to 18 kHz (the takes' usable band) less the passband. For the low-pass the passband is the
/// median at most an eighth of `corner` (`corner` is the filter's oscillation at that CUTOFF). For
/// the high-pass it is the open take itself, 0 dB: at CUTOFF 6 the analysis found no octave of
/// passband inside its band for any REV 1 high-pass take (`passband_from`: "open (0 dB)"), so it
/// read every one relative to the open take. Returns (frequency of the maximum, peak dB).
pub fn resonance(rel: &[(f64, f64)], filter: Filter, corner: f64) -> Result<(f64, f64), String> {
    match filter {
        Filter::LowPass => resonance_above_median(rel, filter, corner),
        Filter::HighPass => {
            let top = band_maximum(rel)?;
            Ok((top.0, top.1))
        }
    }
}

fn band_maximum(rel: &[(f64, f64)]) -> Result<(f64, f64), String> {
    let top = rel
        .iter()
        .filter(|(f, _)| (25.0..=18000.0).contains(f))
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .ok_or("empty band")?;
    if !top.1.is_finite() {
        return Err("response not finite".into());
    }
    Ok(*top)
}

/// The peak less the median at most an eighth of `corner` (low-pass) or at least eight times it
/// (high-pass, to the sweep's 40 kHz end): round 1's passband for both filters, kept for the
/// low-pass and for comparing the readings.
pub fn resonance_above_median(
    rel: &[(f64, f64)],
    filter: Filter,
    corner: f64,
) -> Result<(f64, f64), String> {
    let top = band_maximum(rel)?;
    let mut pass: Vec<f64> = rel
        .iter()
        .filter(|(f, _)| match filter {
            Filter::LowPass => *f <= corner / 8.0,
            Filter::HighPass => *f >= corner * 8.0,
        })
        .map(|p| p.1)
        .collect();
    if pass.len() < 5 {
        return Err(format!("no passband for a corner at {corner} Hz"));
    }
    pass.sort_by(f64::total_cmp);
    let median = pass[pass.len() / 2];
    Ok((top.0, top.1 - median))
}

/// The self-oscillation benches' kick: 10 mV for 10 us at 1 ms at the high-pass input.
pub const KICK: &str = "PWL(0 0 1m 0 1.0001m 10m 1.01m 10m 1.0101m 0)";

/// The filters kicked by 10 mV for 10 us at 1 ms, nothing else driving; `filter` at `cutoff`
/// and PEAK 10, saving its output. Run with `self_oscillation_analysis`.
pub fn self_oscillation_deck(
    filter: Filter,
    cutoff: f64,
    trims: &Trims,
    build: Build,
) -> Result<String, String> {
    let panel = filter_panel(build, filter, cutoff, 1.0)?;
    Ok(filter_bench(&panel, trims, build, KICK)? + &format!(".save v({})\n", filter.output()))
}

/// A transient long enough to settle and hold `periods` cycles at about `hz`: (analysis, window
/// start).
pub fn self_oscillation_analysis(hz: f64) -> (String, f64) {
    let period = 1.0 / hz;
    let step = (period / 400.0).min(20e-6);
    let start = (0.25_f64).max(30.0 * period);
    let stop = start + (0.05_f64).max(20.0 * period);
    (format!("tran {step:e} {stop:e} {start:e} {step:e}"), start)
}

/// The oscillation's pitch over the saved window.
pub fn self_oscillation_pitch(plot: &Plot, filter: Filter, start: f64) -> Result<f64, String> {
    pitch(real(plot, "time")?, real(plot, filter.output())?, start)
}

// ---------------------------------------------------------------------------------------------
// Decision 1: MG FREQ

/// The MG alone at WAVE 5 and FREQ `fraction`, saving its triangle.
pub fn mg_deck(build: Build, fraction: f64) -> Result<String, String> {
    let panel = Panel {
        mg_rate: fraction,
        mg_shape: 0.5,
        ..Panel::default()
    };
    Ok(filters::deck_with(
        &[Section::ModulationGenerator],
        false,
        &panel,
        &Trims::FACTORY,
        build,
    )? + ".save v(mg_triangle)\n")
}
/// Enough of a transient for `cycles` periods at about `hz` after two to settle.
pub fn mg_analysis(hz: f64, cycles: f64) -> (String, f64) {
    let period = 1.0 / hz;
    let step = period / 1000.0;
    let start = 2.0 * period + 0.01;
    let stop = start + cycles * period;
    (format!("tran {step:e} {stop:e} 0 {step:e}"), start)
}
pub fn mg_frequency(plot: &Plot, start: f64) -> Result<f64, String> {
    pitch(real(plot, "time")?, real(plot, "mg_triangle")?, start)
}

// ---------------------------------------------------------------------------------------------
// Decision 1: PORTAMENTO

/// The keyboard alone with VR10 at `fraction`: no key, then key 24 pressed at 1 ms, saving
/// KBD CV. The glide is the step from the held rest to the key's voltage.
pub fn portamento_deck(build: Build, fraction: f64) -> Result<String, String> {
    let panel = Panel {
        portamento: fraction,
        ..Panel::default()
    };
    Ok(
        pitch::deck_with(&[Section::Keyboard], &panel, &Trims::FACTORY, build)?
            + ".save v(keyboard_cv)\n",
    )
}
pub fn portamento_analysis(tau_guess: f64) -> String {
    let stop = 1e-3 + 12.0 * tau_guess.max(0.5e-3);
    let step = (tau_guess / 400.0).clamp(1e-6, 1e-3);
    format!("tran {step:e} {stop:e} 0 {step:e}")
}
/// The glide's time constant as the session's analysis fitted it: an exponential fitted to the
/// step from 10 % to 95 % (log-linear least squares on the distance to the end).
pub fn portamento_tau(plot: &Plot) -> Result<f64, String> {
    let (t, y) = (real(plot, "time")?, real(plot, "keyboard_cv")?);
    let i0 = t
        .iter()
        .position(|x| *x >= 0.9e-3)
        .ok_or("short transient")?;
    let (v0, v1) = (y[i0], y[y.len() - 1]);
    let swing = v1 - v0;
    if swing.abs() < 0.1 {
        return Err("no step on KBD CV".into());
    }
    let (mut n, mut sx, mut sy, mut sxx, mut sxy) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for i in i0..t.len() {
        let share = (y[i] - v0) / swing;
        if (0.10..=0.95).contains(&share) {
            let ly = (1.0 - share).ln();
            n += 1.0;
            sx += t[i];
            sy += ly;
            sxx += t[i] * t[i];
            sxy += t[i] * ly;
        }
    }
    if n < 20.0 {
        return Err("too few points in the glide".into());
    }
    let slope = (n * sxy - sx * sy) / (n * sxx - sx * sx);
    Ok(-1.0 / slope)
}

/// The keyboard alone with VR10 at `fraction`: key 24 pressed at 1 ms and released at `release`,
/// saving KBD CV, for the hold after release (C6 holds the CV once the hold gate opens J23).
pub fn hold_deck(build: Build, fraction: f64, release: f64) -> Result<String, String> {
    replace_once(
        &portamento_deck(build, fraction)?,
        "v_fixture_key key_pressed 0 PWL(0 0 1m 0 1.01m 5)",
        &format!(
            "v_fixture_key key_pressed 0 PWL(0 0 1m 0 1.01m 5 {release} 5 {} 0)",
            release + 10e-6
        ),
    )
}
/// `hold_deck`'s run: to `after` seconds past the release, the step at most 100 us.
pub fn hold_analysis(release: f64, after: f64) -> String {
    format!("tran 20u {:e} 0 100u", release + after)
}
/// KBD CV just before the release (1 ms) and 50 ms, 0.5 s and `after` seconds after it, volts.
pub fn hold_readings(plot: &Plot, release: f64, after: f64) -> Result<[f64; 4], String> {
    let (t, y) = (real(plot, "time")?, real(plot, "keyboard_cv")?);
    let at = |x: f64| -> Result<f64, String> {
        let i = t.iter().position(|v| *v >= x).ok_or("short transient")?;
        if i == 0 {
            return Ok(y[0]);
        }
        let s = (x - t[i - 1]) / (t[i] - t[i - 1]);
        Ok(y[i - 1] + (y[i] - y[i - 1]) * s)
    };
    let end = *t.last().ok_or("empty transient")?;
    if end < release + after - 1e-6 {
        return Err("short transient".into());
    }
    Ok([
        at(release - 1e-3)?,
        at(release + 0.05)?,
        at(release + 0.5)?,
        at(release + after)?,
    ])
}

// ---------------------------------------------------------------------------------------------
// Decisions 1 and 4: the VCOs' pulses

/// VCO 1 (PW `fraction`) or VCO 2 alone through the mixer at `cv` volts on VCO 1's CV (VCO 2's
/// normal), saving the saw and the comparator's output.
pub fn pulse_deck(build: Build, two: bool, fraction: f64, cv: f64) -> Result<String, String> {
    let panel = Panel {
        waveform_one: WaveformOne::Pulse,
        waveform_two: WaveformTwo::Pulse,
        pulse_width: fraction,
        mixer_one: if two { 0.0 } else { 0.5 },
        mixer_two: if two { 0.5 } else { 0.0 },
        ..Panel::default()
    };
    let sections = if two {
        [Section::Vco2, Section::Mixer]
    } else {
        [Section::Vco1, Section::Mixer]
    };
    let deck = pitch::deck_with(&sections, &panel, &Trims::FACTORY, build)?;
    let deck = replace_once(
        &deck,
        "v_fixture_pitch vco1_cv 0 4",
        &format!("v_fixture_pitch vco1_cv 0 {cv}"),
    )?;
    Ok(deck
        + if two {
            ".save v(vco2_saw) v(vco2_comparator)\n"
        } else {
            ".save v(vco1_saw) v(pulse_drive)\n"
        })
}
/// 0.5 s to settle the saw's coupling (C1 or C12 with R13 or R61: 0.1 s), then `cycles` periods.
pub fn pulse_analysis(hz: f64, cycles: f64) -> (String, f64) {
    let period = 1.0 / hz;
    let step = (period / 4000.0).min(2e-6);
    let start = 0.5;
    (
        format!(
            "tran {step:e} {:e} {start:e} {step:e}",
            start + cycles * period
        ),
        start,
    )
}
/// (frequency, narrow share): the comparator's output against the midpoint of its swing, the
/// share of each period on the narrow side, as the ideal pulse the analysis fits to the harmonics.
pub fn pulse_duty(plot: &Plot, two: bool, start: f64) -> Result<(f64, f64), String> {
    let (hz, high) = pulse_high_share(plot, two, start)?;
    Ok((hz, high.min(1.0 - high)))
}
/// (frequency, high share): as `pulse_duty`, the share of each period the comparator is high.
pub fn pulse_high_share(plot: &Plot, two: bool, start: f64) -> Result<(f64, f64), String> {
    let t = real(plot, "time")?;
    let y = real(
        plot,
        if two {
            "vco2_comparator"
        } else {
            "pulse_drive"
        },
    )?;
    let (lo, hi) = y
        .iter()
        .filter(|v| v.is_finite())
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| {
            (a.min(*v), b.max(*v))
        });
    if hi - lo < 2.0 {
        return Err(format!("no pulse: the comparator swings {:.3} V", hi - lo));
    }
    let mid = 0.5 * (lo + hi);
    let up = rising(t, y, mid, start);
    let down = falling(t, y, mid, start);
    if up.len() < 3 || down.len() < 3 {
        return Err("too few pulse edges".into());
    }
    let period = (up[up.len() - 1] - up[0]) / (up.len() - 1) as f64;
    // high time: from each rising edge to the next falling edge
    let mut highs = Vec::new();
    for &u in &up[..up.len() - 1] {
        if let Some(d) = down.iter().find(|d| **d > u) {
            highs.push(d - u);
        }
    }
    let high = highs.iter().sum::<f64>() / highs.len() as f64 / period;
    Ok((1.0 / period, high))
}

// ---------------------------------------------------------------------------------------------
// Decisions 1 and 3: the envelopes

/// Which EG time a bench reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EgTime {
    Eg1Delay,
    Eg1Attack,
    Eg1Release,
    Eg2Hold,
    Eg2Attack,
    Eg2Decay,
    Eg2Release,
}
impl EgTime {
    pub const ALL: [Self; 7] = [
        Self::Eg1Delay,
        Self::Eg1Attack,
        Self::Eg1Release,
        Self::Eg2Hold,
        Self::Eg2Attack,
        Self::Eg2Decay,
        Self::Eg2Release,
    ];
    pub fn id(self) -> &'static str {
        match self {
            Self::Eg1Delay => "eg1-delay",
            Self::Eg1Attack => "eg1-attack",
            Self::Eg1Release => "eg1-release",
            Self::Eg2Hold => "eg2-hold",
            Self::Eg2Attack => "eg2-attack",
            Self::Eg2Decay => "eg2-decay",
            Self::Eg2Release => "eg2-release",
        }
    }
    fn eg1(self) -> bool {
        matches!(self, Self::Eg1Delay | Self::Eg1Attack | Self::Eg1Release)
    }
}

/// The time constant a pot at full travel gives, roughly: the run's length scales with it. The
/// track is the build's (`circuit::EgTracks`), so a longer track gets a longer run.
pub fn eg_time_scale(build: Build, time: EgTime, fraction: f64) -> f64 {
    use circuit::EgTrack;
    let (track, c) = match time {
        EgTime::Eg1Delay => (EgTrack::Eg1Delay, 6.8e-6),
        EgTime::Eg1Attack => (EgTrack::Eg1Attack, 3.3e-6),
        EgTime::Eg1Release => (EgTrack::Eg1Release, 3.3e-6),
        EgTime::Eg2Hold => (EgTrack::Eg2Hold, 10e-6),
        EgTime::Eg2Attack => (EgTrack::Eg2Attack, 6.8e-6),
        EgTime::Eg2Decay => (EgTrack::Eg2Decay, 6.8e-6),
        EgTime::Eg2Release => (EgTrack::Eg2Release, 6.8e-6),
    };
    (build.eg_tracks.ohms(track) * fraction + 3000.0) * c
}

/// One envelope with `time`'s pot at `fraction` and the others at 0, SUSTAIN 10 (0 for the decay,
/// as the EG2-decay takes), under one note from 10 ms; the note lasts long enough for the time
/// read (for the hold, 0.1 s as the EG2-hold takes). Returns (deck, analysis, gate on, gate off).
pub fn eg_deck(
    build: Build,
    time: EgTime,
    fraction: f64,
) -> Result<(String, String, f64, f64), String> {
    let scale = eg_time_scale(build, time, fraction);
    let mut panel = Panel::default();
    panel.eg2.sustain = if time == EgTime::Eg2Decay { 0.0 } else { 1.0 };
    match time {
        EgTime::Eg1Delay => panel.eg1.delay = fraction,
        EgTime::Eg1Attack => panel.eg1.attack = fraction,
        EgTime::Eg1Release => panel.eg1.release = fraction,
        EgTime::Eg2Hold => panel.eg2.hold = fraction,
        EgTime::Eg2Attack => panel.eg2.attack = fraction,
        EgTime::Eg2Decay => panel.eg2.decay = fraction,
        EgTime::Eg2Release => panel.eg2.release = fraction,
    }
    let on = 0.01;
    // How long the gate stays down: through the delay and attack (to 63 %: 1.2 time constants,
    // the attack toward twice its end in EG2 is quicker), through the decay, or short for the
    // releases (they start from the full level that the fast attack reaches in milliseconds).
    let (off, stop) = match time {
        EgTime::Eg1Delay => (on + 3.0 * scale + 0.1, on + 3.0 * scale + 0.15),
        EgTime::Eg1Attack => (on + 5.0 * scale + 0.05, on + 5.0 * scale + 0.06),
        EgTime::Eg2Attack => (on + 2.0 * scale + 0.05, on + 2.0 * scale + 0.06),
        EgTime::Eg2Decay => (on + 4.0 * scale + 0.1, on + 4.0 * scale + 0.11),
        EgTime::Eg1Release | EgTime::Eg2Release => (on + 0.2, on + 0.2 + 3.0 * scale + 0.02),
        EgTime::Eg2Hold => (on + 0.1, on + 0.1 + 2.0 * scale + 0.2),
    };
    let section = if time.eg1() {
        Section::Eg1
    } else {
        Section::Eg2
    };
    let deck = filters::deck_with(&[section], false, &panel, &Trims::FACTORY, build)?;
    let deck = if time.eg1() {
        replace_once(
            &deck,
            "v_fixture_gate eg2_trigger 0 PWL(0 5 1m 5 1.01m 0 3m 0 3.01m 5)",
            &format!(
                "v_fixture_gate eg2_trigger 0 PWL(0 5 {on} 5 {} 0 {off} 0 {} 5)",
                on + 10e-6,
                off + 10e-6
            ),
        )?
    } else {
        replace_once(
            &deck,
            "v_fixture_gate keyboard_normal_trigger 0 PWL(0 5 1m 5 1.01m 0 3m 0 3.01m 5)",
            &format!(
                "v_fixture_gate keyboard_normal_trigger 0 PWL(0 5 {on} 5 {} 0 {off} 0 {} 5)",
                on + 10e-6,
                off + 10e-6
            ),
        )?
    };
    let saved = if time.eg1() {
        ".save v(eg1_buffer)\n"
    } else {
        ".save v(eg2_vca) v(eg2_attack_gate)\n"
    };
    // EG2's trigger and hold logic switch in microseconds and its trigger pulse lasts milliseconds:
    // a step much over 100 us can step over it, and EG2 then never attacks (seen at 1 ms).
    let step = (scale / 2000.0).clamp(2e-6, if time.eg1() { 1e-3 } else { 1e-4 });
    Ok((
        deck + saved,
        format!("tran {step:e} {stop:e} 0 {step:e}"),
        on,
        off,
    ))
}

fn crossing_after(t: &[f64], y: &[f64], level: f64, from: f64, up: bool) -> Option<f64> {
    let c = if up {
        rising(t, y, level, from)
    } else {
        falling(t, y, level, from)
    };
    c.first().copied()
}

/// A decaying exponential's time constant: log-linear least squares on `y - end` over the share
/// of the fall from `hi` to `lo` (of the swing from `top` to `end`), after `from`.
fn fall_tau(
    t: &[f64],
    y: &[f64],
    top: f64,
    end: f64,
    from: f64,
    hi: f64,
    lo: f64,
) -> Result<f64, String> {
    let (mut n, mut sx, mut sy, mut sxx, mut sxy) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for i in 0..t.len() {
        if t[i] < from {
            continue;
        }
        let share = (y[i] - end) / (top - end);
        if share <= hi && share >= lo {
            let ly = share.ln();
            n += 1.0;
            sx += t[i];
            sy += ly;
            sxx += t[i] * t[i];
            sxy += t[i] * ly;
        }
    }
    if n < 20.0 {
        return Err("too few points in the fall".into());
    }
    Ok(-1.0 / ((n * sxy - sx * sy) / (n * sxx - sx * sx)))
}

/// The time the session's analysis read for `time` (`envelopes.md`, section 1), seconds: EG1's
/// attack to 63 % of its full level and DELAY (the attack's start after the gate, read where EG1
/// passes 2 % of full); EG1's and EG2's releases and EG2's decay as fitted time constants (90 %
/// to 10 % of the fall); EG2's attack to 63 % of its end; HOLD as the time from the gate on to
/// EG2's fall through 50 %.
pub fn eg_time(plot: &Plot, time: EgTime, on: f64, off: f64) -> Result<f64, String> {
    let t = real(plot, "time")?;
    let y = real(plot, if time.eg1() { "eg1_buffer" } else { "eg2_vca" })?;
    let i_on = t.iter().position(|x| *x >= on).ok_or("short")?;
    let i_off = t.iter().position(|x| *x >= off).ok_or("short")?;
    // EG1's buffer rests at the release reference (10 V) and its attack pulls it toward 0 V; EG2's
    // rests at 0 V and rises. Every reading works on the swing from the rest.
    let rest = y[i_on.saturating_sub(1)];
    let held = y[i_off.saturating_sub(1)];
    let far = (i_on..i_off)
        .max_by(|a, b| (y[*a] - rest).abs().total_cmp(&(y[*b] - rest).abs()))
        .ok_or("empty gate")?;
    let extreme = y[far];
    let up = extreme > rest;
    if (extreme - rest).abs() < 1.0 {
        return Err("the envelope never moves".into());
    }
    match time {
        EgTime::Eg1Delay => {
            let level = rest + 0.02 * (extreme - rest);
            Ok(crossing_after(t, y, level, on, up).ok_or("EG1 never starts")? - on)
        }
        EgTime::Eg1Attack | EgTime::Eg2Attack => {
            // EG1 goes to its full level; EG2's attack ends at its threshold and then moves to
            // the sustain level, so 63 % of the attack's end (the attack gate's change) is read.
            let end = if time == EgTime::Eg1Attack {
                extreme
            } else {
                attack_end(plot, on)?
            };
            let level = rest + 0.63 * (end - rest);
            Ok(crossing_after(t, y, level, on, up).ok_or("no 63 %")? - on)
        }
        EgTime::Eg1Release | EgTime::Eg2Release => fall_tau(t, y, held, rest, off, 0.9, 0.1),
        EgTime::Eg2Decay => fall_tau(t, y, extreme, held, t[far], 0.9, 0.1),
        EgTime::Eg2Hold => {
            let level = rest + 0.5 * (held - rest);
            Ok(crossing_after(t, y, level, off, !up).ok_or("EG2 never falls")? - on)
        }
    }
}

/// EG2's attack end: its level where the attack gate (IC23.e's output) first falls.
pub fn attack_end(plot: &Plot, on: f64) -> Result<f64, String> {
    let t = real(plot, "time")?;
    let y = real(plot, "eg2_vca")?;
    let g = real(plot, "eg2_attack_gate")?;
    let i_on = t.iter().position(|x| *x >= on).ok_or("short")?;
    let gmax = g[i_on..].iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let gmin = g[i_on..].iter().copied().fold(f64::INFINITY, f64::min);
    if gmax - gmin < 5.0 {
        return Err("the attack gate never switches".into());
    }
    let mid = 0.5 * (gmax + gmin);
    // EG2 starts some milliseconds after the note (the S-trigger and hold logic), so the attack's
    // end is the gate's first change, either way, while EG2 stands above 2 V.
    for i in i_on.max(1)..t.len() {
        if (g[i - 1] - mid) * (g[i] - mid) <= 0.0 && g[i - 1] != g[i] && y[i] > 2.0 {
            let s = (mid - g[i - 1]) / (g[i] - g[i - 1]);
            return Ok(y[i - 1] + (y[i] - y[i - 1]) * s);
        }
    }
    Err("the attack never ends".into())
}

/// EG2's first peak after the gate on while it stands above 2 V, and the lowest level after that
/// peak before it rises again (ATTACK 0's overshoot of the threshold and its dip, envelopes.md
/// section 1): (peak, dip), volts. Without a dip (the level never falls after its first peak) the
/// dip is the peak.
pub fn first_peak(plot: &Plot, on: f64) -> Result<(f64, f64), String> {
    let t = real(plot, "time")?;
    let y = real(plot, "eg2_vca")?;
    let i_on = t.iter().position(|x| *x >= on).ok_or("short")?;
    let mut i = i_on.max(1);
    while i + 1 < y.len() && !(y[i] > 2.0 && y[i + 1] < y[i]) {
        i += 1;
    }
    if i + 1 >= y.len() {
        return Err("EG2 never peaks".into());
    }
    let peak = y[i];
    let mut dip = peak;
    for v in &y[i..] {
        if *v < dip {
            dip = *v;
        } else if *v > dip + 1e-4 {
            break;
        }
    }
    Ok((peak, dip))
}

/// EG2 at ATTACK `attack`, DECAY `decay`, SUSTAIN 10 under a long note, for the attack's end and
/// the sustain top (D91). Returns (deck, analysis, gate on).
pub fn eg2_levels_deck(
    build: Build,
    attack: f64,
    decay: f64,
    hold_for: f64,
) -> Result<(String, String, f64), String> {
    let mut panel = Panel::default();
    panel.eg2.attack = attack;
    panel.eg2.decay = decay;
    panel.eg2.sustain = 1.0;
    let on = 0.01;
    let off = on + hold_for;
    let deck = filters::deck_with(&[Section::Eg2], false, &panel, &Trims::FACTORY, build)?;
    let deck = replace_once(
        &deck,
        "v_fixture_gate keyboard_normal_trigger 0 PWL(0 5 1m 5 1.01m 0 3m 0 3.01m 5)",
        &format!(
            "v_fixture_gate keyboard_normal_trigger 0 PWL(0 5 {on} 5 {} 0 {off} 0 {} 5)",
            on + 10e-6,
            off + 10e-6
        ),
    )?;
    Ok((
        deck + ".save v(eg2_vca) v(eg2_attack_gate)\n",
        format!("tran 50u {:e} 0 50u", off - 1e-3),
        on,
    ))
}

// ---------------------------------------------------------------------------------------------
// Decision 4: VCO 2's pulse read as the session's analysis reads it

/// The open path from the mixer to the main output, REV 1 at 0.3 V p-p (`filters-results.json`,
/// `sweeps.open_path`), dB at Hz, with the midband (1 kHz) at 0 dB.
pub const OPEN_PATH_DB: [(f64, f64); 11] = [
    (25.0, -4.17),
    (31.5, -3.08),
    (50.0, -1.73),
    (100.0, -0.39),
    (1000.0, 0.0),
    (5000.0, -0.98),
    (8000.0, -2.25),
    (10000.0, -3.29),
    (12000.0, -4.34),
    (16000.0, -6.61),
    (18000.0, -7.83),
];

/// The open path's gain at `hz` (dB interpolated in log frequency, held beyond the table).
pub fn open_path_gain(hz: f64) -> f64 {
    let p = &OPEN_PATH_DB;
    let db = if hz <= p[0].0 {
        p[0].1
    } else if hz >= p[p.len() - 1].0 {
        p[p.len() - 1].1
    } else {
        let i = p
            .windows(2)
            .position(|w| w[0].0 <= hz && hz <= w[1].0)
            .unwrap_or(0);
        let (a, b) = (p[i], p[i + 1]);
        a.1 + (b.1 - a.1) * (hz / a.0).ln() / (b.0 / a.0).ln()
    };
    10f64.powf(db / 20.0)
}

/// The magnitudes of harmonics 1 to `n` of `y` at `f0` over the whole periods after `start`
/// (trapezoidal integration on the simulator's own steps).
pub fn harmonics(t: &[f64], y: &[f64], f0: f64, start: f64, n: usize) -> Result<Vec<f64>, String> {
    let periods = ((t[t.len() - 1] - start) * f0).floor();
    if periods < 2.0 {
        return Err("fewer than two periods".into());
    }
    let end = start + periods / f0;
    let mut out = Vec::with_capacity(n);
    for h in 1..=n {
        let w = std::f64::consts::TAU * f0 * h as f64;
        let (mut re, mut im) = (0.0, 0.0);
        for i in 1..t.len() {
            if t[i - 1] < start || t[i] > end {
                continue;
            }
            let dt = t[i] - t[i - 1];
            let (a, b) = (y[i - 1], y[i]);
            re += 0.5 * dt * (a * (w * t[i - 1]).cos() + b * (w * t[i]).cos());
            im += 0.5 * dt * (a * (w * t[i - 1]).sin() + b * (w * t[i]).sin());
        }
        out.push(2.0 * re.hypot(im) / (end - start));
    }
    Ok(out)
}

/// The session's `pulse_duty_from_harmonics` (scripts/calibration/reference-2026-11-23/osc/common.py):
/// the narrow duty of an ideal pulse fitting the harmonic magnitudes in dB with a free gain, the
/// harmonics more than 50 dB under the strongest weighted 0.2, on a grid of 4981 duties and a
/// refinement.
pub fn ideal_pulse_duty(amp: &[f64]) -> f64 {
    let l: Vec<f64> = amp.iter().map(|a| 20.0 * (a + 1e-15).log10()).collect();
    let lmax = l.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let w: Vec<f64> = l
        .iter()
        .map(|v| if *v > lmax - 50.0 { 1.0 } else { 0.2 })
        .collect();
    let wsum: f64 = w.iter().sum();
    let err = |d: f64| {
        let m: Vec<f64> = (1..=amp.len())
            .map(|h| {
                20.0 * ((std::f64::consts::PI * h as f64 * d).sin().abs() / h as f64 + 1e-9).log10()
            })
            .collect();
        let g = l
            .iter()
            .zip(&m)
            .zip(&w)
            .map(|((l, m), w)| w * (l - m))
            .sum::<f64>()
            / wsum;
        l.iter()
            .zip(&m)
            .zip(&w)
            .map(|((l, m), w)| w * (l - m - g).powi(2).min(400.0))
            .sum::<f64>()
    };
    let mut best = (f64::INFINITY, 0.0);
    for i in 0..4981 {
        let d = 0.002 + (0.5 - 0.002) * i as f64 / 4980.0;
        let e = err(d);
        if e < best.0 {
            best = (e, d);
        }
    }
    let d0 = best.1;
    let (lo, hi) = ((d0 - 2e-4).max(0.001), (d0 + 2e-4).min(0.5));
    for i in 0..81 {
        let d = lo + (hi - lo) * i as f64 / 80.0;
        let e = err(d);
        if e < best.0 {
            best = (e, d);
        }
    }
    best.1
}

/// VCO 2's (or 1's) pulse duty as the session read it from the main output: the comparator's
/// harmonics to `6000 / f` (at least 8, as `vco.py` takes them) through the open path, fitted by
/// `ideal_pulse_duty`. Returns (frequency, duty at the comparator, duty as measured).
pub fn pulse_duty_as_measured(
    plot: &Plot,
    two: bool,
    start: f64,
) -> Result<(f64, f64, f64), String> {
    let (hz, direct) = pulse_duty(plot, two, start)?;
    let t = real(plot, "time")?;
    let y = real(
        plot,
        if two {
            "vco2_comparator"
        } else {
            "pulse_drive"
        },
    )?;
    let n = ((6000.0 / hz).floor() as usize).max(8);
    let amp = harmonics(t, y, hz, start, n)?;
    let through: Vec<f64> = amp
        .iter()
        .enumerate()
        .map(|(i, a)| a * open_path_gain(hz * (i + 1) as f64))
        .collect();
    Ok((hz, direct, ideal_pulse_duty(&through)))
}

// ---------------------------------------------------------------------------------------------
// The measurements (docs/calibration/reference-2026-11-23/), and each knob set by its dial mark
// through the build's taper (`patches::Control::electrical_with`), as the tests and the evidence
// run check them.

/// LEVEL, VCO 1 and VCO 2: the fundamental re mark 10 (oscillators.md, The mixer).
pub const LEVEL_ONE: [f64; 11] = [
    0.0005, 0.0188, 0.0624, 0.1077, 0.1504, 0.1871, 0.2221, 0.4490, 0.6819, 0.9364, 1.0,
];
pub const LEVEL_TWO: [f64; 11] = [
    0.0005, 0.0184, 0.0642, 0.1103, 0.1524, 0.1899, 0.2258, 0.4380, 0.6712, 0.9090, 1.0,
];
/// PW: VCO 1's narrow duty at MIDI 48, marks 0 to 8; none at 9 and 10 (oscillators.md).
pub const PW_NARROW: [f64; 9] = [
    0.498, 0.472, 0.406, 0.348, 0.285, 0.230, 0.172, 0.114, 0.054,
];
/// PORTAMENTO: the glide's time constant on KBD CV, seconds (mark 0 is a 1.2 ms slew).
pub const PORTAMENTO_TAU: [f64; 11] = [
    0.5e-3, 8.8e-3, 25.3e-3, 39.8e-3, 54.6e-3, 61.7e-3, 74.2e-3, 175.2e-3, 302.3e-3, 432.6e-3,
    473.6e-3,
];
/// MG FREQ at WAVE 5, Hz.
pub const MG_HZ: [f64; 11] = [
    0.0930, 0.9694, 3.277, 5.757, 7.911, 10.077, 12.084, 14.262, 16.608, 18.901, 20.505,
];
/// The peak re passband at CUTOFF 6, 0.3 V p-p, marks 0 to 8 (filters.md, The PEAK law).
pub const PEAK_LP_DB: [f64; 9] = [0.1, 0.1, 0.3, 2.0, 3.9, 5.7, 8.0, 11.1, 15.7];
pub const PEAK_HP_DB: [f64; 9] = [-0.1, 0.0, 2.3, 5.0, 7.3, 9.2, 11.2, 13.1, 14.9];
/// PEAK 10's self-oscillation, Hz (filters.md, section 1): REV 1 low-pass and high-pass, REV 2
/// low-pass. REV 1's mark 9 lies above the converter's band (23.0 kHz or 25.0 kHz aliased; the
/// nearer is taken); its mark 10 is out of band.
pub const SELF_LP: [Option<f64>; 11] = [
    Some(19.45),
    Some(22.37),
    Some(53.16),
    Some(132.4),
    Some(319.9),
    Some(705.3),
    Some(1535.9),
    Some(3510.9),
    Some(8696.0),
    Some(22995.0),
    None,
];
pub const SELF_HP: [Option<f64>; 11] = [
    Some(19.87),
    Some(25.59),
    Some(57.36),
    Some(134.0),
    Some(287.3),
    Some(598.7),
    Some(1264.3),
    Some(3046.9),
    Some(8202.4),
    Some(23050.0),
    None,
];
pub const SELF_LP_REV2: [Option<f64>; 11] = [
    Some(32.43),
    Some(35.06),
    Some(59.47),
    Some(119.9),
    Some(268.6),
    Some(560.8),
    Some(1147.8),
    Some(2465.1),
    Some(5922.9),
    Some(11512.6),
    Some(15417.8),
];
/// The EG times as read (envelopes.md, section 1), seconds, marks 0 to 10, in `EgTime::ALL`'s
/// order; HOLD's marks 9 and 10 outlasted round 1's takes and come from round 2's 30 s takes
/// (round2-oscillators.md, EG2 HOLD).
pub const EG_SECONDS: [[f64; 11]; 7] = [
    [
        0.0, 0.114, 0.368, 0.598, 0.824, 0.955, 1.136, 2.451, 4.419, 6.104, 6.618,
    ],
    [
        1.48e-3, 0.103, 0.364, 0.586, 0.824, 0.944, 1.108, 2.171, 3.825, 5.399, 6.082,
    ],
    [
        8.80e-3, 0.111, 0.366, 0.629, 0.841, 0.958, 1.161, 2.307, 4.366, 6.024, 6.861,
    ],
    [
        0.103, 0.344, 0.853, 1.406, 1.852, 2.213, 2.621, 6.096, 10.337, 14.27, 15.42,
    ],
    [
        10.39e-3, 77.8e-3, 0.246, 0.410, 0.557, 0.653, 0.755, 1.413, 2.620, 3.781, 4.007,
    ],
    [
        6.69e-3, 0.161, 0.517, 0.839, 1.157, 1.386, 1.618, 3.387, 6.529, 9.094, 9.915,
    ],
    [
        1.45e-3, 0.166, 0.521, 0.901, 1.214, 1.444, 1.705, 3.426, 6.117, 8.680, 9.567,
    ],
];

fn dial(control: crate::patches::Control, mark: f64, build: Build) -> Result<f64, String> {
    control.electrical_with(mark, crate::patches::AudioLaw::GenericTwoDecades, build)
}

/// LEVEL at `mark` re mark 10 (VCO 1's pot, or VCO 2's).
pub fn level_at(
    ng: &Ngspice,
    root: &Path,
    build: Build,
    two: bool,
    mark: f64,
) -> Result<f64, String> {
    use crate::patches::Control;
    let control = if two {
        Control::MixerTwo
    } else {
        Control::MixerOne
    };
    let g = |f: f64| -> Result<f64, String> {
        level_gain(&run(ng, &level_deck(build, two, f)?, LEVEL_ANALYSIS, root)?)
    };
    Ok(g(dial(control, mark, build)?)? / g(dial(control, 10.0, build)?)?)
}

/// VCO 1's narrow duty at PW `mark` and about MIDI 48 (1 V on its CV), or `None` without a pulse.
pub fn pw_at(ng: &Ngspice, root: &Path, build: Build, mark: f64) -> Result<Option<f64>, String> {
    let f = dial(crate::patches::Control::PulseWidth, mark, build)?;
    let (an, start) = pulse_analysis(130.0, 12.0);
    match pulse_duty(
        &run(ng, &pulse_deck(build, false, f, 1.0)?, &an, root)?,
        false,
        start,
    ) {
        Ok((_, d)) => Ok(Some(d)),
        Err(e) if e.starts_with("no pulse") => Ok(None),
        Err(e) => Err(e),
    }
}

/// PORTAMENTO's time constant at `mark`, seconds.
pub fn portamento_at(
    ng: &Ngspice,
    root: &Path,
    build: Build,
    mark: f64,
    guess: f64,
) -> Result<f64, String> {
    let f = dial(crate::patches::Control::Portamento, mark, build)?;
    let deck = portamento_deck(build, f)?;
    let mut tau = guess;
    for _ in 0..3 {
        let got = portamento_tau(&run(ng, &deck, &portamento_analysis(tau), root)?)?;
        if (got / tau).log2().abs() < 0.5 {
            return Ok(got);
        }
        tau = got;
    }
    Ok(tau)
}

/// MG FREQ at `mark`, Hz.
pub fn mg_at(
    ng: &Ngspice,
    root: &Path,
    build: Build,
    mark: f64,
    guess: f64,
) -> Result<f64, String> {
    let f = dial(crate::patches::Control::MgRate, mark, build)?;
    let deck = mg_deck(build, f)?;
    let mut hz = guess;
    for _ in 0..4 {
        let (an, start) = mg_analysis(hz, 4.0);
        match mg_frequency(&run(ng, &deck, &an, root)?, start) {
            Ok(got) if (got / hz).log2().abs() < 0.3 => return Ok(got),
            Ok(got) => hz = got,
            Err(_) => hz /= 2.0,
        }
    }
    Err(format!("MG at mark {mark}: no steady frequency"))
}

/// `filter`'s peak re passband at CUTOFF `cutoff_mark` and PEAK `peak_mark`, 0.3 V p-p small
/// signal: (frequency, dB).
pub fn peak_at(
    ng: &Ngspice,
    root: &Path,
    build: Build,
    trims: &Trims,
    filter: Filter,
    cutoff_mark: f64,
    peak_mark: f64,
) -> Result<(f64, f64), String> {
    use crate::patches::Control;
    let (c, p) = match filter {
        Filter::HighPass => (Control::HpCutoff, Control::HpPeak),
        Filter::LowPass => (Control::LpCutoff, Control::LpPeak),
    };
    let (cf, pf) = (dial(c, cutoff_mark, build)?, dial(p, peak_mark, build)?);
    let open = run(
        ng,
        &filter_ac_deck(&open_panel(build)?, trims, build)?,
        FILTER_AC_ANALYSIS,
        root,
    )?;
    let plot = run(
        ng,
        &filter_ac_deck(&filter_panel(build, filter, cf, pf)?, trims, build)?,
        FILTER_AC_ANALYSIS,
        root,
    )?;
    // The passband sits an octave and more from the measured oscillation at that CUTOFF mark.
    let table = if filter == Filter::LowPass {
        SELF_LP
    } else {
        SELF_HP
    };
    let corner = table[cutoff_mark.round() as usize].ok_or("no measured corner at that mark")?;
    resonance(&relative_response(&plot, &open, filter)?, filter, corner)
}

/// `filter`'s self-oscillation at CUTOFF `mark` and PEAK 10, Hz.
pub fn self_oscillation_at(
    ng: &Ngspice,
    root: &Path,
    build: Build,
    trims: &Trims,
    filter: Filter,
    mark: f64,
    guess: f64,
) -> Result<f64, String> {
    use crate::patches::Control;
    let c = match filter {
        Filter::HighPass => Control::HpCutoff,
        Filter::LowPass => Control::LpCutoff,
    };
    let deck = self_oscillation_deck(filter, dial(c, mark, build)?, trims, build)?;
    let mut hz = guess;
    for _ in 0..3 {
        let (an, start) = self_oscillation_analysis(hz);
        let got = self_oscillation_pitch(&run(ng, &deck, &an, root)?, filter, start)?;
        if (got / hz).log2().abs() < 0.5 {
            return Ok(got);
        }
        hz = got;
    }
    Ok(hz)
}

/// An EG time at `mark` of its knob, seconds (`eg_time`'s reading).
pub fn eg_at(
    ng: &Ngspice,
    root: &Path,
    build: Build,
    time: EgTime,
    mark: f64,
) -> Result<f64, String> {
    use crate::patches::Control;
    let c = match time {
        EgTime::Eg1Delay => Control::Eg1Delay,
        EgTime::Eg1Attack => Control::Eg1Attack,
        EgTime::Eg1Release => Control::Eg1Release,
        EgTime::Eg2Hold => Control::Eg2Hold,
        EgTime::Eg2Attack => Control::Eg2Attack,
        EgTime::Eg2Decay => Control::Eg2Decay,
        EgTime::Eg2Release => Control::Eg2Release,
    };
    let (deck, an, on, off) = eg_deck(build, time, dial(c, mark, build)?)?;
    eg_time(&run(ng, &deck, &an, root)?, time, on, off)
}
