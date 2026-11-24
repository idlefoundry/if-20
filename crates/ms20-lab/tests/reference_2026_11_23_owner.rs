//! The owner's answers of 2026-11-23 on `REFERENCE_2026_11_23` (the build report's part "Owner's
//! answers", `docs/work/reference-2026-11-23-parts.md`): the KLM-307's VCA with its recorded
//! shortfall, one track per EG time control, C6 at 270 nF with the keyboard's hold, R169 for the
//! 5.05 V sustain top, and R55 at 36 kΩ. Each tolerance is the report's stated one.
use ms20_circuit::circuit::{self, Build, EgTrack, EgTracks, HoldCap, PitchSum, SustainTop, Vca};
use ms20_lab::reference_2026_11_23::{self as r, EgTime};

fn ngspice(test: &str) -> Option<plugin_kit_spice::Ngspice> {
    plugin_kit_spice::for_test(test)
}

/// The reference builds carry the owner's parts; the earlier builds keep theirs.
#[test]
fn the_reference_builds_carry_the_owners_parts() {
    for b in [
        Build::REFERENCE_2026_11_23,
        Build::REFERENCE_2026_11_23_REV2,
    ] {
        assert_eq!(b.vca, Vca::Klm307);
        assert_eq!(b.sustain_top, SustainTop::Reference20261123);
        assert_eq!(b.eg_tracks, EgTracks::Reference20261123);
        assert_eq!(b.hold_cap, HoldCap::Reference20261123);
        assert_eq!(b.pitch_sum, PitchSum::Reference20261123);
    }
    for b in [
        Build::DRAWING,
        Build::KLM307,
        Build::REFERENCE_2026_11_06,
        Build::REFERENCE_2026_11_06_REV2,
    ] {
        assert_eq!(b.vca, Vca::Early);
        assert_eq!(b.sustain_top, SustainTop::Drawing);
        assert_eq!(b.eg_tracks, EgTracks::Drawing);
        assert_eq!(b.hold_cap, HoldCap::Drawing);
        assert_eq!(b.pitch_sum, PitchSum::Drawing);
    }
    let t = EgTracks::Reference20261123;
    for (track, ohms) in [
        (EgTrack::Eg1Delay, 1.21e6),
        (EgTrack::Eg1Attack, 1.87e6),
        (EgTrack::Eg1Release, 2.10e6),
        (EgTrack::Eg2Hold, 1.87e6),
        (EgTrack::Eg2Attack, 1.33e6),
        (EgTrack::Eg2Decay, 1.54e6),
        (EgTrack::Eg2Release, 1.40e6),
    ] {
        assert_eq!(t.ohms(track), ohms, "{track:?}");
    }
    assert_eq!(HoldCap::Reference20261123.c6_farads(), 270e-9);
    assert_eq!(PitchSum::Reference20261123.r55_ohms(), 36000.0);
}

/// Answer 1: the reference build's VCA is the KLM-307's, with its recorded shortfall against the
/// hardware (envelopes.md, section 5; gain re SUSTAIN 10, EG2 unloaded): within 0.15 dB from 2.93 V
/// up, 4.4 to 5.0 dB short at 0.84 V (4.70 dB in ngspice), over 40 dB short at 0.28 V, and no
/// gate-off bleed (under -100 dB at 0 V against the hardware's -81.6 dB).
#[test]
fn the_klm307_vca_and_its_recorded_shortfall() {
    let Some(ng) = ngspice("the_klm307_vca_and_its_recorded_shortfall") else {
        return;
    };
    let root = tempfile::tempdir().expect("temp");
    let b = Build::REFERENCE_2026_11_23;
    let unload = 1.0074;
    let g = |v: f64| {
        r::vca_gain(
            &r::run(
                &ng,
                &r::vca_deck(b, v * unload).expect("deck"),
                r::VCA_ANALYSIS,
                root.path(),
            )
            .expect("run"),
        )
        .expect("gain")
    };
    let top = g(5.0122);
    let db = |v: f64, measured: f64| 20.0 * (g(v) / top / measured).log10();
    for (v, measured) in [
        (2.9312, 0.5992),
        (3.4840, 0.7065),
        (4.0479, 0.8152),
        (4.6882, 0.9380),
    ] {
        let d = db(v, measured);
        assert!(d.abs() < 0.15, "{v} V: {d} dB");
    }
    let d = db(0.8358, 0.1709);
    assert!((-5.0..=-4.4).contains(&d), "0.84 V: {d} dB");
    let d = db(0.2746, 0.0073);
    assert!(d < -40.0, "0.28 V: {d} dB");
    let off = 20.0 * (g(0.0) / top).log10();
    assert!(off < -100.0, "gate off: {off} dB");
}

/// Answer 2: with each control's fitted track, mark 10 lands on the measured time within the E96
/// step (1.5 %), and HOLD's mark 9 within 3 % (round 2's 14.27 s).
#[test]
fn each_eg_track_puts_mark_10_on_the_measured_time() {
    let Some(ng) = ngspice("each_eg_track_puts_mark_10_on_the_measured_time") else {
        return;
    };
    let root = tempfile::tempdir().expect("temp");
    let b = Build::REFERENCE_2026_11_23;
    for (i, time) in EgTime::ALL.into_iter().enumerate() {
        let want = r::EG_SECONDS[i][10];
        let got = r::eg_at(&ng, root.path(), b, time, 10.0).expect("time");
        let pct = 100.0 * (got / want - 1.0);
        assert!(pct.abs() < 1.5, "{} mark 10: {got} s, {pct} %", time.id());
    }
    let got = r::eg_at(&ng, root.path(), b, EgTime::Eg2Hold, 9.0).expect("hold");
    let pct = 100.0 * (got / 14.27 - 1.0);
    assert!(pct.abs() < 3.0, "HOLD mark 9: {got} s, {pct} %");
}

/// Answer 4: SUSTAIN 10 holds the metered 5.05 V within 0.03 V, and the attack still ends within the
/// measured 4.80 to 4.84 V (ATTACK 0.02, R181 39 kΩ unchanged). ATTACK 0's attack ends within 0.03 V
/// of the measured overshoot peak (4.97 V), and EG2 then rises straight on to its sustain top: the
/// hardware dips 0.105 V after its peak before it settles up, which the drawn circuit doesn't do (a
/// recorded difference; with D35's 4.3 kΩ it fell 0.04 V to its lower top instead).
#[test]
fn the_sustain_top_is_the_metered_5_05_v() {
    let Some(ng) = ngspice("the_sustain_top_is_the_metered_5_05_v") else {
        return;
    };
    let root = tempfile::tempdir().expect("temp");
    let b = Build::REFERENCE_2026_11_23;
    let (d, an, on) = r::eg2_levels_deck(b, 0.02, 0.0, 1.5).expect("deck");
    let plot = r::run(&ng, &d, &an, root.path()).expect("run");
    let y = plot.get("eg2_vca").expect("eg2");
    let held = y[y.len() - 1];
    assert!((held - 5.05).abs() < 0.03, "held {held} V");
    let end = r::attack_end(&plot, on).expect("end");
    assert!((4.80..=4.84).contains(&end), "attack end {end} V");
    let (d, an, on) = r::eg2_levels_deck(b, 0.0, 0.0, 1.0).expect("deck");
    let plot = r::run(&ng, &d, &an, root.path()).expect("run");
    let end = r::attack_end(&plot, on).expect("end");
    assert!((end - 4.97).abs() < 0.03, "ATTACK 0 ends at {end} V");
    let (peak, dip) = r::first_peak(&plot, on).expect("peak");
    assert!(
        (peak - dip).abs() < 1e-3 && peak > end + 0.05,
        "ATTACK 0: peak {peak} V, dip {dip} V"
    );
}

/// Answer 3: with C6 at 270 nF the CV holds after release better than with the drawing's 220 nF
/// (PORTAMENTO 0, the fastest track; the largest departure from the CV just before release over
/// 1.9 s: 1.31 mV against 1.61 mV in ngspice, both mostly a step within 50 ms of the release). The
/// hardware holds within 0.04 mV over the same time (oscillators.md, Keyboard logic: KBD-hold); the
/// drawn circuit's release step is a recorded shortfall, which C6 at 270 nF shrinks.
#[test]
fn kbd_cv_holds_after_release_with_c6_270n() {
    let Some(ng) = ngspice("kbd_cv_holds_after_release_with_c6_270n") else {
        return;
    };
    let root = tempfile::tempdir().expect("temp");
    let (release, after) = (0.3, 1.9);
    let drift = |b: Build| {
        let plot = r::run(
            &ng,
            &r::hold_deck(b, 0.0, release).expect("deck"),
            &r::hold_analysis(release, after),
            root.path(),
        )
        .expect("run");
        let v = r::hold_readings(&plot, release, after).expect("readings");
        v.iter().map(|x| (x - v[0]).abs()).fold(0.0, f64::max)
    };
    let new = drift(Build::REFERENCE_2026_11_23);
    let old = drift(Build {
        hold_cap: HoldCap::Drawing,
        ..Build::REFERENCE_2026_11_23
    });
    assert!(new < 0.9 * old, "270 nF {new} V against 220 nF {old} V");
    assert!(new < 1.5e-3, "270 nF drifts {new} V");
}

/// Answer 5 is pinned with round 2's VCO 2 PITCH test (`reference_2026_11_23_round2.rs`); this
/// checks R55 sits only in the reference builds' VCO 2.
#[test]
fn r55_is_the_references_36k() {
    use ms20_circuit::{Panel, Trims, part::Kind, part::Section};
    for (b, ohms) in [
        (Build::REFERENCE_2026_11_23, 36000.0),
        (Build::REFERENCE_2026_11_06, 75000.0),
        (Build::DRAWING, 75000.0),
    ] {
        let parts = circuit::section_with(Section::Vco2, &Panel::default(), &Trims::FACTORY, b)
            .expect("section");
        let r55: Vec<_> = parts.iter().filter(|p| p.refdes == "R55").collect();
        assert_eq!(r55.len(), 1);
        assert_eq!(r55[0].kind, Kind::R(ohms), "{b:?}");
    }
}
