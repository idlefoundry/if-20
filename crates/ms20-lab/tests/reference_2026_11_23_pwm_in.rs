//! VCO 1's PWM IN on `REFERENCE_2026_11_23` (the build report's part "PWM IN",
//! `docs/work/reference-2026-11-23-pwm-in.md`): a switched jack at VR9's top, which the K-2 MK II
//! has and the drawing doesn't, its normal on the PW divider with R10 at 402 kΩ. Each tolerance is
//! the report's stated one.
use ms20_circuit::{
    Panel, Trims,
    circuit::{self, Build, PwmIn},
    part::Section,
};
use ms20_lab::{
    netlist,
    patches::{self, Cable, Jack},
    reference_2026_11_23_round2 as r2, voice,
};

/// PW 4 and 8's depth against the measured slopes: the report states +0.14 and +1.25 %, and every
/// mark from 4 to 8 within 1.3 %.
const DEPTH_TOLERANCE: f64 = 0.015;
/// PW 6's closing volts against the measured +4.16 V (the report: +4.22 V).
const CLOSING_TOLERANCE: f64 = 0.1;
/// PW 10 sits at the track's end, short of the measured 19.87 points per volt by this share (the
/// report: 18.54 points per volt, −6.7 %).
const PW10_SHORTFALL: f64 = -0.067;

fn ngspice(test: &str) -> Option<plugin_kit_spice::Ngspice> {
    plugin_kit_spice::for_test(test)
}

/// The jack is on both reference builds and no other; their VCO 1 sections differ from the drawn
/// one only in R10, R11's node and the jack's normal; a cable into PWM IN opens that normal and
/// joins VR9's top, as every patched jack does, and is refused on a build without the jack.
#[test]
fn pwm_in_is_a_switched_jack_on_the_reference_builds_only() {
    for b in [
        Build::REFERENCE_2026_11_23,
        Build::REFERENCE_2026_11_23_REV2,
    ] {
        assert_eq!(b.pwm_in, PwmIn::Reference20261123);
        assert!(Jack::PwmIn.exists_on(b));
    }
    for b in [
        Build::DRAWING,
        Build::KLM307,
        Build::REFERENCE_2026_11_06,
        Build::REFERENCE_2026_11_06_REV2,
    ] {
        assert_eq!(b.pwm_in, PwmIn::Drawing);
        assert!(!Jack::PwmIn.exists_on(b));
        assert!(Jack::J4.exists_on(b));
    }
    assert_eq!(PwmIn::Reference20261123.r10_ohms(), 402000.0);
    assert!(!patches::JACKS.iter().any(|j| j.jack == Jack::PwmIn));

    let vco1 = |b: Build| -> String {
        let parts = circuit::section_with(Section::Vco1, &Panel::default(), &Trims::FACTORY, b)
            .expect("section");
        netlist::elements(&parts).expect("netlist")
    };
    let (drawn, built) = (
        vco1(Build::REFERENCE_2026_11_06),
        vco1(Build::REFERENCE_2026_11_23),
    );
    let a: std::collections::BTreeSet<&str> = drawn.lines().collect();
    let b: std::collections::BTreeSet<&str> = built.lines().collect();
    let added: Vec<&str> = b.difference(&a).copied().collect();
    let removed: Vec<&str> = a.difference(&b).copied().collect();
    assert_eq!(added.len(), 3, "{added:#?}");
    assert_eq!(removed.len(), 2, "{removed:#?}");
    let line = |tag: &str| {
        *added
            .iter()
            .find(|l| l.ends_with(&format!(" $ {tag}")))
            .unwrap_or_else(|| panic!("{tag}: {added:#?}"))
    };
    assert!(line("R10").contains(" vp vco1_pw_normal 4.02e5 "));
    assert!(line("R11").contains(" vco1_pw_normal 0 "));
    assert!(line("PwmIn.normal").contains(" vco1_pw_normal vco1_pw_reference "));

    let setup = voice::Setup {
        build: Build::REFERENCE_2026_11_23,
        trims: Trims::REFERENCE_2026_11_23,
        ..voice::Setup::default()
    };
    let plain = voice::deck(&setup).expect("plain");
    assert!(plain.contains("$ PwmIn.normal"));
    let cable = [Cable::new(Jack::J3, Jack::PwmIn)];
    let patched = voice::deck_with_cables(&setup, 0.025, &cable).expect("patched");
    assert!(!patched.contains("$ PwmIn.normal"));
    assert!(patched.contains("mg_triangle vco1_pw_reference 0.1 $ cable"));
    for normal in patches::JACKS.iter().filter(|j| j.normal.is_some()) {
        assert!(patched.contains(&format!("$ {:?}.normal", normal.jack)));
    }
    let drawn_setup = voice::Setup::default();
    assert!(voice::deck_with_cables(&drawn_setup, 0.025, &cable).is_err());
    assert!(!voice::deck(&drawn_setup).expect("drawn").contains("PwmIn"));
}

/// PWM IN's depth law against round 2's takes (round2-oscillators.md, PWM IN law), through the
/// reference build's PW law: the slope at PW 4 and 8 within `DEPTH_TOLERANCE` of the measured
/// points per volt, the 0 V square within 0.6 point of the measured 50.4 to 50.6 %, PW 6's pulse
/// closing within `CLOSING_TOLERANCE` volts of the measured +4.16 V, and PW 10's recorded shortfall
/// (the track's end).
#[test]
fn pwm_in_depth_matches() {
    let Some(ng) = ngspice("pwm_in_depth_matches") else {
        return;
    };
    let root = tempfile::tempdir().expect("temp");
    let b = Build::REFERENCE_2026_11_23;
    for (m, measured, span) in r2::PWM_SLOPE {
        if !matches!(m, 4 | 8) {
            continue;
        }
        let (slope, square) = r2::pwm_slope_at(&ng, root.path(), b, m as f64, span).expect("slope");
        assert!(
            (slope / measured - 1.0).abs() < DEPTH_TOLERANCE,
            "PW {m}: {slope} points per volt against {measured}"
        );
        assert!(
            square > r2::PWM_SQUARE.0 - 0.6 && square < r2::PWM_SQUARE.1 + 0.6,
            "PW {m}: {square} % at 0 V"
        );
    }
    let closing = r2::pwm_closing_at(&ng, root.path(), b, 6.0, 6.0, 0.02).expect("closing");
    assert!(
        (closing - r2::PWM_SILENT[0].1).abs() < CLOSING_TOLERANCE,
        "PW 6 closes at {closing} V"
    );
    let (slope, _) = r2::pwm_slope_at(&ng, root.path(), b, 10.0, 1.5).expect("PW 10");
    assert!(
        (slope / 19.87 - 1.0 - PW10_SHORTFALL).abs() < 0.01,
        "PW 10: {slope} points per volt"
    );
}
