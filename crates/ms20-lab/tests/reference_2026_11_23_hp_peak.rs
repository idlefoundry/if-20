//! The high-pass PEAK reading on `REFERENCE_2026_11_23` (the build report's part "High-pass PEAK
//! reading", `docs/work/reference-2026-11-23-hp-peak.md`). The hardware's takes were each divided
//! by their open take at the main output, after both filters, so the open low-pass cancels; the
//! bench now reads the high-pass the same way, relative to its own open take. Each tolerance is the
//! report's stated one.
use ms20_circuit::{Trims, circuit::Build};
use ms20_lab::{
    patches::{AudioLaw, Control},
    reference_2026_11_23::{self as r, Filter},
    reference_2026_11_23_round2 as r2,
};

fn ngspice(test: &str) -> Option<plugin_kit_spice::Ngspice> {
    plugin_kit_spice::for_test(test)
}

/// The reading at CUTOFF 6 and PEAK 6 by each build's laws: the high-pass over its own open take
/// equals the main path's (`lp_out` over the open `lp_out`, as the hardware's takes were read)
/// within 0.01 dB, and round 1's reading (`hp_out` over the open `lp_out`, less a median to
/// 40 kHz) stands 5.68 dB (REV 1) and 3.32 dB (REV 2) under it, within 0.05 dB, on the bench those
/// offsets were measured on (the open dials at fractions 0 and 1; since the part "Open take through
/// the laws" the benches set the laws' marks 0 and 10, where round 1's reading also takes in the open
/// low-pass's roll-off below its 0.93149 on REV 2). At PEAK 0, the
/// track's end, the drawn REV 1 high-pass reads within 0.05 dB of the clone's −0.11 dB re open,
/// where round 1's reading left it 1.03 dB under.
#[test]
fn the_high_pass_is_read_against_its_own_open_take() {
    let Some(ng) = ngspice("the_high_pass_is_read_against_its_own_open_take") else {
        return;
    };
    let root = tempfile::tempdir().expect("temp");
    let t = Trims::REFERENCE_2026_11_23;
    let cases = [
        (Build::REFERENCE_2026_11_23, 1264.3, 5.68),
        (Build::REFERENCE_2026_11_23_REV2, r2::SELF_HP_REV2[6], 3.32),
    ];
    for (b, corner, offset) in cases {
        let dial = |c: Control, m: f64| {
            c.electrical_with(m, AudioLaw::GenericTwoDecades, b)
                .expect("dial")
        };
        let ac = |panel: ms20_circuit::Panel| {
            r::run(
                &ng,
                &r::filter_ac_deck(&panel, &t, b).expect("deck"),
                r::FILTER_AC_ANALYSIS,
                root.path(),
            )
            .expect("run")
        };
        let open = ac(r::open_panel(b).expect("open"));
        let cutoff = dial(Control::HpCutoff, 6.0);
        let plot = ac(
            r::filter_panel(b, Filter::HighPass, cutoff, dial(Control::HpPeak, 6.0))
                .expect("panel"),
        );
        let (_, db) = r::resonance(
            &r::relative_response(&plot, &open, Filter::HighPass).expect("response"),
            Filter::HighPass,
            corner,
        )
        .expect("peak");
        let main = r::relative_response_at(&plot, "lp_out", &open, "lp_out").expect("main");
        let (_, db_main) = r::resonance(&main, Filter::HighPass, corner).expect("peak");
        assert!((db - db_main).abs() < 0.01, "{b:?}: {db} against {db_main}");
        // Round 1's bench: the open dials at the tracks' ends (the low-pass at 1 in both takes, the
        // high-pass at 0 in the open take).
        let ends = |mut p: ms20_circuit::Panel| {
            p.low_pass.cutoff = 1.0;
            p
        };
        let mut open_ends = r::open_panel(b).expect("open");
        open_ends.high_pass.cutoff = 0.0;
        let (open, plot) = (
            ac(ends(open_ends)),
            ac(ends(
                r::filter_panel(b, Filter::HighPass, cutoff, dial(Control::HpPeak, 6.0))
                    .expect("panel"),
            )),
        );
        let (_, db) = r::resonance(
            &r::relative_response(&plot, &open, Filter::HighPass).expect("response"),
            Filter::HighPass,
            corner,
        )
        .expect("peak");
        let old = r::relative_response_at(&plot, "hp_out", &open, "lp_out").expect("old");
        let (_, db_old) =
            r::resonance_above_median(&old, Filter::HighPass, corner).expect("old peak");
        assert!(
            (db - db_old - offset).abs() < 0.05,
            "{b:?}: round 1's reading {db_old} dB, this one {db} dB"
        );
    }
    let b = Build::REFERENCE_2026_11_23;
    let (_, zero) =
        r::peak_at(&ng, root.path(), b, &t, Filter::HighPass, 6.0, 0.0).expect("PEAK 0");
    assert!((zero - -0.11).abs() < 0.05, "REV 1 PEAK 0: {zero} dB");
}
