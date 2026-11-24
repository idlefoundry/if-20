//! Round 2 of the calibration `REFERENCE_2026_11_23` (the build report's part "Round 2"): the
//! drawn envelope paths the hardware's depth laws rest on, and the round-2 laws re-simulated in
//! ngspice 47 through the build's tapers against `docs/calibration/reference-2026-11-23/round2-*`.
//! Each tolerance is the report's stated one.
use ms20_circuit::{Trims, circuit::Build};
use ms20_lab::{
    reference_2026_11_23::{self as r1, Filter},
    reference_2026_11_23_round2::{self as r2, Depth, FmPot, FmSource},
};

fn ngspice(test: &str) -> Option<plugin_kit_spice::Ngspice> {
    plugin_kit_spice::for_test(test)
}

const REF: Build = Build::REFERENCE_2026_11_23;
const REV2: Build = Build::REFERENCE_2026_11_23_REV2;
const TRIMS: Trims = Trims::REFERENCE_2026_11_23;

fn cents(a: f64, b: f64) -> f64 {
    1200.0 * (a / b).log2()
}

/// The key finding: the drawn EG1 VCO branch is EG1 OUT less 5 V (zero at EG1's full level, -5 V at
/// rest) and the drawn filters' EG2 normal is EG2 less its SUSTAIN level (zero while held); both
/// enter sums that a positive voltage raises, so both pull down from the held level as the
/// hardware's do.
#[test]
fn the_drawn_envelope_paths_pull_down_from_the_held_level() {
    let Some(ng) = ngspice("the_drawn_envelope_paths_pull_down_from_the_held_level") else {
        return;
    };
    let root = tempfile::tempdir().expect("temp");
    let root = root.path();
    let (deck, an) = r2::eg1_outputs_deck(REF).expect("deck");
    let p = r1::run(&ng, &deck, &an, root).expect("run");
    let v = |name, at| r2::value_at(&p, name, at).expect("value");
    assert!((v("eg1_vco", 0.009) + 5.0).abs() < 0.01, "rest");
    assert!(v("eg1_vco", 0.245).abs() < 0.01, "full");
    assert!((v("eg1_j12", 0.245) - 5.0).abs() < 0.01, "EG1 OUT full");
    for sustain in [1.0, 0.5] {
        let (deck, an) = r2::eg2_outputs_deck(REF, sustain).expect("deck");
        let p = r1::run(&ng, &deck, &an, root).expect("run");
        let v = |name, at| r2::value_at(&p, name, at).expect("value");
        let held = v("eg2_vca", 0.39);
        assert!(held > 2.0 * sustain, "SUSTAIN {sustain}: {held} V");
        assert!(v("eg2_vcf", 0.39).abs() < 0.005, "held");
        assert!((v("eg2_vcf", 0.009) + held).abs() < 0.005, "rest");
    }
    let hz = |source| r2::fm_hz(&ng, root, REF, 0.3, 0.3, source).expect("vco").0;
    let none = hz(FmSource::Mg(0.0));
    assert!(cents(hz(FmSource::Eg1(5.0)), none).abs() < 1.0, "EG1 full");
    assert!(
        cents(hz(FmSource::Eg1(4.0)), none) < -300.0,
        "EG1 under full"
    );
    assert!(cents(hz(FmSource::Mg(1.0)), none) > 300.0, "MG positive");
    let lp = |eg2_vcf| {
        r2::filter_mod_pitch(
            &ng,
            root,
            Filter::LowPass,
            0.3,
            0.3,
            0.0,
            eg2_vcf,
            0.0,
            &TRIMS,
            REF,
            100.0,
        )
        .expect("filter")
    };
    assert!(
        cents(lp(-1.0), lp(0.0)) < -300.0,
        "EG2 under its held level"
    );
}

/// FM MG and FM EG1 through their shared law, within the law's stated 1.2 % at marks 2 to 10 (half
/// the two pots' measured difference: the law is the mean of their fits).
#[test]
fn fm_depth_marks_match() {
    let Some(ng) = ngspice("fm_depth_marks_match") else {
        return;
    };
    let root = tempfile::tempdir().expect("temp");
    for (pot, mark, measured) in [
        (FmPot::Mg, 2.0, 57.944),
        (FmPot::Mg, 6.0, 197.337),
        (FmPot::Eg1, 4.0, 132.243),
        (FmPot::Eg1, 10.0, 1310.02),
    ] {
        let got = r2::fm_at(&ng, root.path(), REF, pot, mark).expect("fm");
        assert!(
            (got / measured - 1.0).abs() < FM_TOLERANCE,
            "{pot:?} mark {mark}: {got} against {measured}"
        );
    }
}
const FM_TOLERANCE: f64 = 0.012;

/// The four REV 1 depth pots at their fitted marks within 0.5 %, and mark 10's recorded shortfall
/// (the drawn track's end).
#[test]
fn filter_depth_marks_match() {
    let Some(ng) = ngspice("filter_depth_marks_match") else {
        return;
    };
    let root = tempfile::tempdir().expect("temp");
    let at = |f, d, m| r2::filter_depth_at(&ng, root.path(), REF, &TRIMS, f, d, m).expect("depth");
    for (f, d, mark, measured) in [
        (Filter::LowPass, Depth::Mg, 4.0, 0.17059),
        (Filter::LowPass, Depth::Eg2, 8.0, 1.05101),
        (Filter::HighPass, Depth::Eg2, 6.0, 0.27855),
        (Filter::HighPass, Depth::Mg, 2.0, 0.07921),
    ] {
        let got = at(f, d, mark);
        assert!(
            (got / measured - 1.0).abs() < 0.005,
            "{f:?} {d:?} mark {mark}: {got} against {measured}"
        );
    }
    let ten = at(Filter::LowPass, Depth::Eg2, 10.0);
    assert!((ten / 1.5626 - 1.0).abs() < 0.005, "LP EG2 mark 10: {ten}");
    assert!(ten < 0.9 * 1.86972, "the shortfall is recorded, not forced");
}

/// VCO 2 PITCH at marks 4 and 7 within 1 cent; mark 0 at the drawn track's end, short of the
/// measured -2634 cents.
#[test]
fn vco2_pitch_marks_match() {
    let Some(ng) = ngspice("vco2_pitch_marks_match") else {
        return;
    };
    let root = tempfile::tempdir().expect("temp");
    for (mark, measured) in [(4.0, -591.091), (7.0, 1197.6)] {
        let got = r2::pitch2_at(&ng, root.path(), REF, mark).expect("pitch");
        assert!((got - measured).abs() < 1.0, "mark {mark}: {got} cents");
    }
    let zero = r2::pitch2_at(&ng, root.path(), REF, 0.0).expect("pitch");
    assert!((zero + 1343.2).abs() < 3.0, "mark 0: {zero} cents");
}

/// REV 2's high-pass CUTOFF within 1 cent at marks 1, 6 and 10.
#[test]
fn rev2_hp_cutoff_marks_match() {
    let Some(ng) = ngspice("rev2_hp_cutoff_marks_match") else {
        return;
    };
    let root = tempfile::tempdir().expect("temp");
    for mark in [1, 6, 10] {
        let measured = r2::SELF_HP_REV2[mark];
        let got = r1::self_oscillation_at(
            &ng,
            root.path(),
            REV2,
            &TRIMS,
            Filter::HighPass,
            mark as f64,
            measured,
        )
        .expect("oscillation");
        assert!(cents(got, measured).abs() < 1.0, "mark {mark}: {got} Hz");
    }
}

/// Both REV 2 PEAK laws at CUTOFF 6 within 0.05 dB at fitted marks.
#[test]
fn rev2_peak_marks_match() {
    let Some(ng) = ngspice("rev2_peak_marks_match") else {
        return;
    };
    let root = tempfile::tempdir().expect("temp");
    for (f, mark, measured) in [
        (Filter::LowPass, 4, r2::PEAK_LP_REV2_DB[4]),
        (Filter::LowPass, 7, r2::PEAK_LP_REV2_DB[7]),
        (Filter::HighPass, 3, r2::PEAK_HP_REV2_DB[3]),
        (Filter::HighPass, 6, r2::PEAK_HP_REV2_DB[6]),
    ] {
        let (_, got) =
            r2::peak_rev2_at(&ng, root.path(), REV2, &TRIMS, f, mark as f64).expect("peak");
        assert!((got - measured).abs() < 0.05, "{f:?} mark {mark}: {got} dB");
    }
}
