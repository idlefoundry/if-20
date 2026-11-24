//! The calibration `REFERENCE_2026_11_23` (docs/work/reference-2026-11-23-build-report.md): its
//! tables and builds, and its fitted marks re-simulated in ngspice 47 against the hardware
//! reference's measurements of 2026-11-23. Each tolerance is the report's stated one.
use ms20_circuit::{
    Panel, Trims,
    circuit::{self, Build, Filters},
    part::{MeasuredLaw, Section, Taper},
};
use ms20_lab::{
    netlist,
    patches::{AudioLaw, Control},
    reference_2026_11_23::{self as r, EgTime, Filter},
};
use sha2::{Digest, Sha256};

fn ngspice(test: &str) -> Option<plugin_kit_spice::Ngspice> {
    plugin_kit_spice::for_test(test)
}

fn voice_netlist(build: Build, trims: &Trims) -> String {
    let mut s = String::new();
    for section in Section::ALL {
        let parts =
            circuit::section_with(section, &Panel::default(), trims, build).expect("section");
        s.push_str(&netlist::elements(&parts).expect("netlist"));
    }
    s
}

fn digest(s: &str) -> String {
    Sha256::digest(s.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

#[test]
fn every_law_is_a_rising_table_of_fractions() {
    for law in MeasuredLaw::ALL {
        let m = law.marks();
        assert!(
            m.iter().all(|f| f.is_finite() && (0.0..=1.0).contains(f)),
            "{law:?}"
        );
        assert!(m.windows(2).all(|w| w[1] >= w[0]), "{law:?} falls");
        for (i, f) in m.iter().enumerate() {
            assert_eq!(law.fraction(i as f64).expect("mark"), *f);
        }
        let half = law.fraction(4.5).expect("between marks");
        assert!((half - 0.5 * (m[4] + m[5])).abs() < 1e-15);
        for bad in [f64::NAN, -0.1, 10.1] {
            assert!(law.fraction(bad).is_err());
        }
    }
}

/// The reference build reads each measured law through the D123 mechanism; the drawn builds keep
/// their printed letters. Round 2's laws (the build report's part "Round 2") are here too: FM MG and
/// FM EG1 share one law, the four REV 1 depth pots have one each, and on REV 2 the high-pass CUTOFF
/// and both PEAKs read REV 2's laws while its depth pots keep their letters (measured on REV 1 only).
#[test]
fn the_reference_build_reads_its_laws_and_the_drawing_its_letters() {
    use MeasuredLaw as L;
    let expected = [
        (Control::Eg1Delay, L::EgTime),
        (Control::Eg1Attack, L::EgTime),
        (Control::Eg1Release, L::EgTime),
        (Control::Eg2Hold, L::EgTime),
        (Control::Eg2Attack, L::EgTime),
        (Control::Eg2Decay, L::EgTime),
        (Control::Eg2Release, L::EgTime),
        (Control::MixerOne, L::Level),
        (Control::MixerTwo, L::Level),
        (Control::PulseWidth, L::PulseWidth),
        (Control::Portamento, L::Portamento),
        (Control::MgRate, L::MgFrequency),
        (Control::HpPeak, L::HpPeak),
        (Control::LpPeak, L::LpPeak),
        (Control::HpCutoff, L::HpCutoff),
        (Control::LpCutoff, L::LpCutoff),
        (Control::PitchMg, L::FmDepth),
        (Control::PitchEg, L::FmDepth),
        (Control::Interval, L::Vco2Pitch),
        (Control::HpEg, L::HpEg2Depth),
        (Control::HpMg, L::HpMgDepth),
        (Control::LpEg, L::LpEg2Depth),
        (Control::LpMg, L::LpMgDepth),
    ];
    let law = AudioLaw::GenericTwoDecades;
    for build in [
        Build::REFERENCE_2026_11_23,
        Build::REFERENCE_2026_11_23_REV2,
    ] {
        let rev2 = build.filters == Filters::Klm307;
        for control in Control::ALL {
            let want = expected
                .iter()
                .find(|(c, _)| *c == control)
                .map(|(_, l)| *l);
            let want = match (rev2, control, want) {
                (true, Control::LpCutoff, _) => Some(L::Klm307LpCutoff),
                (true, Control::HpCutoff, _) => Some(L::Klm307HpCutoff),
                (true, Control::HpPeak, _) => Some(L::Klm307HpPeak),
                (true, Control::LpPeak, _) => Some(L::Klm307LpPeak),
                (true, Control::HpEg | Control::HpMg | Control::LpEg | Control::LpMg, _) => None,
                (_, _, w) => w,
            };
            let taper = control.taper(build).expect("taper");
            match want {
                Some(l) => {
                    assert_eq!(taper, Taper::Measured(l), "{control:?} {build:?}");
                    // VCO 2 PITCH is bipolar: its drawn position is the mark less 5.
                    let offset = if control == Control::Interval {
                        5.0
                    } else {
                        0.0
                    };
                    for m in 0..=10 {
                        let f = control
                            .electrical_with(m as f64 - offset, law, build)
                            .expect("mark");
                        assert_eq!(f, l.marks()[m], "{control:?} mark {m}");
                    }
                }
                None => assert!(
                    !matches!(taper, Taper::Measured(_)),
                    "{control:?} {build:?}"
                ),
            }
        }
    }
    for build in [
        Build::DRAWING,
        Build::KLM307,
        Build::REFERENCE_2026_11_06,
        Build::REFERENCE_2026_11_06_REV2,
    ] {
        for control in Control::ALL {
            assert!(
                !matches!(control.taper(build).expect("taper"), Taper::Measured(_)),
                "{control:?} {build:?}"
            );
        }
    }
}

/// The drawn and earlier builds' netlists are those of the branch's base (df5a7d1): digests taken
/// there of every section at the default panel.
#[test]
fn the_drawing_and_the_earlier_builds_are_unchanged() {
    for (build, trims, want) in [
        (
            Build::DRAWING,
            Trims::FACTORY,
            "0107cb8ef24a3f56ef9a6d14bf0d0bfcae58169ca6d070f94979d18639ad31ac",
        ),
        (
            Build::KLM307,
            Trims::FACTORY,
            "75f8dc6e5f528e0a17f9b0091696698aa6a4b1dccdc85987eba01c8697245497",
        ),
        (
            Build::REFERENCE_2026_11_06,
            Trims::REFERENCE_2026_11_06,
            "f97b0acfe8db7e74de50f90691bb44843ea7eab843c8730fb22ccde0bc601ee6",
        ),
        (
            Build::REFERENCE_2026_11_06_REV2,
            Trims::REFERENCE_2026_11_06,
            "78bcd3313d04f2da27cc875ddc8e972e05af9ed9fb6819eebf474c8aea40b54b",
        ),
    ] {
        assert_eq!(digest(&voice_netlist(build, &trims)), want, "{build:?}");
    }
}

/// `REFERENCE_2026_11_23`'s netlist differs from `REFERENCE_2026_11_06`'s in its recorded parts only:
/// the build's R181, PINK's C2 and VCO 2's R69, and the owner's answers (the report's part "Owner's
/// answers"): R169, the seven EG time tracks, C6 and R55, with the whole VCA section the KLM-307's;
/// and VCO 1's PWM IN (the part "PWM IN"): R10 at 402 kΩ, R11 on the jack's normal and the normal.
/// The EG time pots stand at full travel here, so their tracks show. A taper never changes a netlist.
#[test]
fn the_new_build_changes_only_its_recorded_parts() {
    let mut panel = Panel::default();
    panel.eg1.delay = 1.0;
    panel.eg1.attack = 1.0;
    panel.eg1.release = 1.0;
    panel.eg2.hold = 1.0;
    panel.eg2.attack = 1.0;
    panel.eg2.decay = 1.0;
    panel.eg2.release = 1.0;
    let netlist_of = |build: Build, trims: &Trims, vca: bool| -> String {
        let mut s = String::new();
        for section in Section::ALL {
            if (section == Section::VcaOutput) == vca {
                let parts = circuit::section_with(section, &panel, trims, build).expect("section");
                s.push_str(&netlist::elements(&parts).expect("netlist"));
            }
        }
        s
    };
    let (old_build, old_trims) = (Build::REFERENCE_2026_11_06, Trims::REFERENCE_2026_11_06);
    let (new_build, new_trims) = (Build::REFERENCE_2026_11_23, Trims::REFERENCE_2026_11_23);
    let old = netlist_of(old_build, &old_trims, false);
    let new = netlist_of(new_build, &new_trims, false);
    let a: std::collections::BTreeSet<&str> = old.lines().collect();
    let b: std::collections::BTreeSet<&str> = new.lines().collect();
    let changed: Vec<&str> = b.difference(&a).copied().collect();
    let tags: Vec<&str> = changed
        .iter()
        .map(|l| l.rsplit(' ').next().expect("tag"))
        .collect();
    let want = [
        ("R181", "3.9e4"),
        ("C2", "1.87e-8"),
        ("R69", "1.98e4"),
        ("R169", "4.12e3"),
        ("VR27", "1.21e6"),
        ("VR28", "1.87e6"),
        ("VR29", "2.1e6"),
        ("VR34", "1.87e6"),
        ("VR33", "1.33e6"),
        ("VR32", "1.54e6"),
        ("VR31.RELEASE", "1.4e6"),
        ("C6", "2.7e-7"),
        ("R55", "3.6e4"),
        // VCO 1's PWM IN (the build report's part "PWM IN"): R10 402 kΩ onto the jack's normal.
        ("R10", "4.02e5"),
        ("R11", "vco1_pw_normal"),
        ("PwmIn.normal", "vco1_pw_reference"),
    ];
    assert_eq!(changed.len(), want.len(), "{changed:#?}");
    for (tag, value) in want {
        let line = changed
            .iter()
            .find(|l| l.ends_with(&format!(" $ {tag}")))
            .unwrap_or_else(|| panic!("{tag} unchanged: {tags:?}"));
        assert!(line.contains(&format!(" {value} ")), "{line}");
    }
    // The VCA section is the KLM-307's VCA as `Vca::Klm307` builds it on the earlier build.
    let klm307_vca = Build {
        vca: circuit::Vca::Klm307,
        ..old_build
    };
    assert_eq!(
        netlist_of(new_build, &new_trims, true),
        netlist_of(klm307_vca, &old_trims, true)
    );
    assert_ne!(
        netlist_of(new_build, &new_trims, true),
        netlist_of(old_build, &old_trims, true)
    );
}

// ---------------------------------------------------------------------------------------------
// ngspice: the fitted marks against the measurements

/// Decision 5: PINK's pole within 0.5 % of the measured 38.6 Hz.
#[test]
fn pink_pole_is_the_references() {
    let Some(ng) = ngspice("pink_pole_is_the_references") else {
        return;
    };
    let root = tempfile::tempdir().expect("temp");
    let plot = r::run(
        &ng,
        &r::pink_deck(Build::REFERENCE_2026_11_23).expect("deck"),
        r::PINK_ANALYSIS,
        root.path(),
    )
    .expect("run");
    let (fc, _, rms) = r::pink_pole(&plot).expect("fit");
    assert!(
        (fc / 38.6 - 1.0).abs() < 0.005 && rms < 0.05,
        "{fc} Hz, {rms} dB"
    );
    let plot = r::run(
        &ng,
        &r::pink_deck(Build::DRAWING).expect("deck"),
        r::PINK_ANALYSIS,
        root.path(),
    )
    .expect("run");
    let (fc, _, _) = r::pink_pole(&plot).expect("fit");
    assert!((fc / 32.9 - 1.0).abs() < 0.005, "drawing {fc} Hz");
}

/// Decision 3 (D91 option b): a slow attack ends within the measured 4.80 to 4.84 V; ATTACK 0's
/// attack ends within 0.03 V of the measured overshoot peak, 4.97 V.
#[test]
fn eg2_attack_ends_where_the_reference_ends_it() {
    let Some(ng) = ngspice("eg2_attack_ends_where_the_reference_ends_it") else {
        return;
    };
    let root = tempfile::tempdir().expect("temp");
    let b = Build::REFERENCE_2026_11_23;
    for (attack, hold) in [(0.02, 1.5), (0.1, 4.0)] {
        let (d, an, on) = r::eg2_levels_deck(b, attack, attack, hold).expect("deck");
        let end = r::attack_end(&r::run(&ng, &d, &an, root.path()).expect("run"), on).expect("end");
        assert!((4.80..=4.84).contains(&end), "attack {attack}: {end} V");
    }
    // ATTACK 0 ends where the reference's overshoot peaks. With R169 at 4.12 kΩ (the owner's
    // answers) EG2 then rises on to its 5.07 V sustain top, so the end is read at the attack gate.
    let (d, an, on) = r::eg2_levels_deck(b, 0.0, 0.0, 0.5).expect("deck");
    let end = r::attack_end(&r::run(&ng, &d, &an, root.path()).expect("run"), on).expect("end");
    assert!((end - 4.97).abs() < 0.03, "{end} V");
}

/// Decision 1, LEVEL: both pots on the shared law within 0.35 dB of their measured levels at marks
/// 1 to 10 (the two pots differ by up to 0.3 dB on the reference).
#[test]
fn level_marks_match() {
    let Some(ng) = ngspice("level_marks_match") else {
        return;
    };
    let root = tempfile::tempdir().expect("temp");
    for (two, table) in [(false, r::LEVEL_ONE), (true, r::LEVEL_TWO)] {
        for (m, measured) in table.iter().enumerate().skip(1) {
            let got = r::level_at(&ng, root.path(), Build::REFERENCE_2026_11_23, two, m as f64)
                .expect("level");
            let db = 20.0 * (got / measured).log10();
            assert!(
                db.abs() < 0.35,
                "VCO {} mark {m}: {db} dB",
                if two { 2 } else { 1 }
            );
        }
    }
}

/// Decision 1, PEAK: at CUTOFF 6 the peak within 0.05 dB at marks 1 to 8 (the high-pass re its
/// open take, the part "High-pass PEAK reading"); mark 0 is PEAK's end, where the low-pass stands
/// 0.089 dB under the measured and the high-pass within 0.05 dB of it (round 1's 1.03 dB shortfall
/// there was its reading).
#[test]
fn peak_marks_match() {
    let Some(ng) = ngspice("peak_marks_match") else {
        return;
    };
    let root = tempfile::tempdir().expect("temp");
    let (b, t) = (Build::REFERENCE_2026_11_23, Trims::REFERENCE_2026_11_23);
    for (filter, table, zero) in [
        (Filter::LowPass, r::PEAK_LP_DB, -0.089),
        (Filter::HighPass, r::PEAK_HP_DB, 0.0),
    ] {
        for (m, measured) in table.iter().enumerate() {
            let (_, db) = r::peak_at(&ng, root.path(), b, &t, filter, 6.0, m as f64).expect("peak");
            if m == 0 {
                assert!(
                    (db - measured - zero).abs() < 0.05,
                    "{filter:?} PEAK 0: {db} dB"
                );
            } else {
                assert!(
                    (db - measured).abs() < 0.05,
                    "{filter:?} PEAK {m}: {db} dB, measured {measured}"
                );
            }
        }
    }
}

/// Decision 2, CUTOFF: PEAK 10's oscillation within a cent of the measured at sampled marks, REV 1
/// both filters and REV 2's low-pass.
#[test]
fn cutoff_marks_match() {
    let Some(ng) = ngspice("cutoff_marks_match") else {
        return;
    };
    let root = tempfile::tempdir().expect("temp");
    let t = Trims::REFERENCE_2026_11_23;
    let cases: Vec<(Build, Filter, [Option<f64>; 11], usize)> = vec![
        (Build::REFERENCE_2026_11_23, Filter::LowPass, r::SELF_LP, 2),
        (Build::REFERENCE_2026_11_23, Filter::LowPass, r::SELF_LP, 4),
        (Build::REFERENCE_2026_11_23, Filter::LowPass, r::SELF_LP, 8),
        (Build::REFERENCE_2026_11_23, Filter::HighPass, r::SELF_HP, 0),
        (Build::REFERENCE_2026_11_23, Filter::HighPass, r::SELF_HP, 4),
        (
            Build::REFERENCE_2026_11_23_REV2,
            Filter::LowPass,
            r::SELF_LP_REV2,
            3,
        ),
        (
            Build::REFERENCE_2026_11_23_REV2,
            Filter::LowPass,
            r::SELF_LP_REV2,
            10,
        ),
    ];
    let failures: Vec<String> = std::thread::scope(|s| {
        let handles: Vec<_> = cases
            .iter()
            .map(|&(b, filter, table, m)| {
                let (ng, root, t) = (&ng, root.path(), &t);
                s.spawn(move || {
                    let want = table[m].expect("measured");
                    let got = r::self_oscillation_at(ng, root, b, t, filter, m as f64, want)
                        .expect("oscillation");
                    let cents = 1200.0 * (got / want).log2();
                    (cents.abs() > 1.0).then(|| {
                        format!(
                            "{:?} {filter:?} mark {m}: {got} Hz, {cents} cents",
                            b.filters
                        )
                    })
                })
            })
            .collect();
        handles
            .into_iter()
            .filter_map(|h| h.join().expect("thread"))
            .collect()
    });
    assert!(failures.is_empty(), "{failures:#?}");
}

/// Decision 1, MG FREQ: within 0.3 % at marks 1, 5 and 9; mark 10 at the track's end, 1.7 % under
/// (the drawn track's top, the report's shortfall).
#[test]
fn mg_marks_match() {
    let Some(ng) = ngspice("mg_marks_match") else {
        return;
    };
    let root = tempfile::tempdir().expect("temp");
    for (m, tol, offset) in [
        (1, 0.3, 0.0),
        (5, 0.3, 0.0),
        (9, 0.3, 0.0),
        (10, 0.2, -1.69),
    ] {
        let want = r::MG_HZ[m];
        let got = r::mg_at(
            &ng,
            root.path(),
            Build::REFERENCE_2026_11_23,
            m as f64,
            want,
        )
        .expect("mg");
        let pct = 100.0 * (got / want - 1.0);
        assert!((pct - offset).abs() < tol, "mark {m}: {got} Hz, {pct} %");
    }
}

/// Decision 1, PORTAMENTO: within 0.5 % at marks 1, 5, 8, 9 and 10, with C6 at 270 nF (the owner's
/// answers; with the drawn 220 nF mark 10 sat at the track's end, 18.1 % short).
#[test]
fn portamento_marks_match() {
    let Some(ng) = ngspice("portamento_marks_match") else {
        return;
    };
    let root = tempfile::tempdir().expect("temp");
    for (m, tol, offset) in [
        (1, 0.5, 0.0),
        (5, 0.5, 0.0),
        (8, 0.5, 0.0),
        (9, 0.5, 0.0),
        (10, 0.5, 0.0),
    ] {
        let want = r::PORTAMENTO_TAU[m];
        let got = r::portamento_at(
            &ng,
            root.path(),
            Build::REFERENCE_2026_11_23,
            m as f64,
            want,
        )
        .expect("glide");
        let pct = 100.0 * (got / want - 1.0);
        assert!((pct - offset).abs() < tol, "mark {m}: {got} s, {pct} %");
    }
}

/// Decision 1, PW: the narrow duty within 0.1 point at marks 1, 5 and 7, and no pulse at mark 10.
#[test]
fn pw_marks_match() {
    let Some(ng) = ngspice("pw_marks_match") else {
        return;
    };
    let root = tempfile::tempdir().expect("temp");
    let b = Build::REFERENCE_2026_11_23;
    for m in [1, 5, 7] {
        let got = r::pw_at(&ng, root.path(), b, m as f64)
            .expect("pw")
            .expect("a pulse");
        assert!(
            (100.0 * (got - r::PW_NARROW[m])).abs() < 0.1,
            "mark {m}: {got}"
        );
    }
    assert_eq!(r::pw_at(&ng, root.path(), b, 10.0).expect("pw"), None);
}

/// Decision 1, the EG time law: each control's time at marks 2 and 7, as a share of its range
/// (mark 0 to mark 10), within the report's stated residual of its measured share (EG1's attack
/// 7 %, EG2's release 7 %).
#[test]
fn eg_time_marks_match() {
    let Some(ng) = ngspice("eg_time_marks_match") else {
        return;
    };
    let root = tempfile::tempdir().expect("temp");
    let b = Build::REFERENCE_2026_11_23;
    for (i, time) in EgTime::ALL.into_iter().enumerate() {
        if !matches!(time, EgTime::Eg1Attack | EgTime::Eg2Release) {
            continue;
        }
        let at = |m: f64| r::eg_at(&ng, root.path(), b, time, m).expect("time");
        let (t0, t10) = (at(0.0), at(10.0));
        let row = r::EG_SECONDS[i];
        for m in [2, 7] {
            let share = (at(m as f64) - t0) / (t10 - t0);
            let want = (row[m] - row[0]) / (row[10] - row[0]);
            assert!(
                (share / want - 1.0).abs() < 0.07,
                "{} mark {m}: {share} against {want}",
                time.id()
            );
        }
    }
}

/// Decision 4: VCO 2's pulse read as the session reads it (harmonics through the open path) within
/// 0.15 point of the measured at MIDI 48 and 88 (5.72 % and 8.25 %).
#[test]
fn vco2_pulse_matches_at_two_pitches() {
    let Some(ng) = ngspice("vco2_pulse_matches_at_two_pitches") else {
        return;
    };
    let root = tempfile::tempdir().expect("temp");
    for (cv, hz, want) in [(1.018, 127.0, 0.0572), (10.28, 1283.0, 0.0825)] {
        let (an, start) = r::pulse_analysis(hz, 12.0);
        let deck = r::pulse_deck(Build::REFERENCE_2026_11_23, true, 0.0, cv).expect("deck");
        let (got_hz, _, measured) = r::pulse_duty_as_measured(
            &r::run(&ng, &deck, &an, root.path()).expect("run"),
            true,
            start,
        )
        .expect("duty");
        assert!((got_hz / hz - 1.0).abs() < 0.03, "{got_hz} Hz");
        assert!(
            (100.0 * (measured - want)).abs() < 0.15,
            "{hz} Hz: {measured}"
        );
    }
}

/// Decision 6: neither VCA follows the reference's soft threshold; both are within 0.5 dB of its
/// gain from 2.93 V up (the early stage is 0.7 dB short at 2.44 V, the KLM-307 pair 0.2 dB) and more
/// than 4 dB under it at 0.84 V (the report's question 1).
#[test]
fn neither_vca_follows_the_soft_threshold() {
    let Some(ng) = ngspice("neither_vca_follows_the_soft_threshold") else {
        return;
    };
    let root = tempfile::tempdir().expect("temp");
    let unload = 1.0074;
    for vca in [circuit::Vca::Early, circuit::Vca::Klm307] {
        let b = Build {
            vca,
            ..Build::REFERENCE_2026_11_23
        };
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
        for (v, measured) in [(2.9312, 0.5992), (3.4840, 0.7065), (4.6882, 0.9380)] {
            let db = 20.0 * (g(v) / top / measured).log10();
            assert!(db.abs() < 0.5, "{vca:?} at {v} V: {db} dB");
        }
        let db = 20.0 * (g(0.8358) / top / 0.1709).log10();
        assert!(db < -4.0, "{vca:?} at 0.84 V: {db} dB");
    }
}
