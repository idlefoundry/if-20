//! Null renders against the original HI circuit primitives, with fixed host-rate inputs.

use ms20::calibration::{Calibration, DEFAULT};
use ms20::hi::pitch::PitchPath;
use ms20::hi::shapers::Shapers;
use ms20::hi::up::{Down2, Up2};
use ms20::hi::vco_core::{Core, CoreMap, I_MAX, I_MIN};
use ms20::hi::vco_prep::Boundary;
use ms20::hi::{rev1, rev2};
use ms20::standalone::{
    FilterControls, FilterOptions, FilterPath, FilterRate, FilterTap, Panel, Rev1Filter,
    Rev2Filter, Ring, Vco, VcoKind, WaveformTwo, install_precomputed,
};
use ms20_circuit::{circuit::Filters, part::Section};
use std::sync::OnceLock;

const RATES: [f64; 3] = [44_100.0, 48_000.0, 96_000.0];
const FRAMES: usize = 2_048;

fn calibration() -> Calibration {
    static CAL: OnceLock<Calibration> = OnceLock::new();
    *CAL.get_or_init(|| {
        let cal = install_precomputed(include_bytes!(
            "../../if20-plugin/assets/ref_2026_11_23.bin"
        ))
        .expect("IF-20's precomputed tables");
        assert_eq!(cal, DEFAULT);
        cal
    })
}

fn null(reference: f64, actual: f64, case: impl std::fmt::Debug, sample: usize) {
    assert!(
        reference.is_finite() && actual.is_finite(),
        "{case:?} at sample {sample}: {reference} vs {actual}"
    );
    assert_eq!(
        reference.to_bits(),
        actual.to_bits(),
        "{case:?} at sample {sample}: {reference} vs {actual}"
    );
}

/// The preparation and stepping used before the VCO boundary was extracted.
fn legacy_vco(
    section: Section,
    boundary: Boundary,
    panel: &Panel,
    rate: f64,
    current: f64,
) -> Result<(Core, Shapers), String> {
    let cal = calibration();
    let map = CoreMap::shared_at(section, &cal, boundary)?;
    let mut shapers = Shapers::new(section, panel, &cal, rate)?;
    shapers.prepare_glitch(panel, &cal, &map)?;
    let entry = map.at(current);
    shapers.start_between(
        entry.threshold,
        map.end + current / entry.capacitance * entry.event,
    );
    if section == Section::Vco2 {
        shapers.set_vco2_square(matches!(
            panel.waveform_two,
            WaveformTwo::Square | WaveformTwo::Ring
        ));
    }
    Ok((Core::new(map, rate)?, shapers))
}

#[test]
fn oscillators_and_ring_null_against_hi_primitives() -> Result<(), String> {
    let cal = calibration();
    let input = [
        (48, 0.25, WaveformTwo::Saw, false, false),
        (57, 0.50, WaveformTwo::Pulse, true, false),
        (72, 0.75, WaveformTwo::Square, false, true),
        (64, 0.40, WaveformTwo::Ring, true, true),
    ];
    for rate in RATES {
        for (note, pw, wave, sync, fm) in input {
            let case = (rate, note, pw, wave, sync, fm);
            let panel = Panel {
                waveform_two: wave,
                pulse_width: pw,
                ..Panel::default()
            };
            let mut pitch = PitchPath::for_voice(&panel, &cal, rate, 1e3, 1e3)?;
            pitch.hold_at(pitch.keys().midi_voltage(note));
            pitch.tick_currents_mod(0.0, 0.0);
            let [i1, i2] = pitch.currents();
            let (mut core1, mut sh1) = legacy_vco(Section::Vco1, Boundary::Core, &panel, rate, i1)?;
            let (mut core2, mut sh2) =
                legacy_vco(Section::Vco2, Boundary::Loaded, &panel, rate, i2)?;
            let mut one = Vco::new(VcoKind::One, &panel, &cal, rate, i1)?;
            let mut two = Vco::new(VcoKind::Two, &panel, &cal, rate, i2)?;

            let mut legacy_ring = Ring::new(&cal, rate)?;
            sh1.watch(legacy_ring.thresholds(0));
            sh2.watch(legacy_ring.thresholds(1));
            let mut ring = legacy_ring.clone();
            one.shapers_mut().watch(ring.thresholds(0));
            two.shapers_mut().watch(ring.thresholds(1));
            legacy_ring.start(sh1.comparator_output(), sh2.comparator_output());
            ring.start(
                one.shapers_mut().comparator_output(),
                two.shapers_mut().comparator_output(),
            );

            let mut last_saw: f64 = 0.0;
            for n in 0..FRAMES {
                if n == FRAMES / 2 {
                    sh1.set_pw(1.0 - pw)?;
                    one.shapers_mut().set_pw(1.0 - pw)?;
                }
                let drive2 = if fm {
                    (i2 * (last_saw * 0.35).clamp(-3.0, 3.0).exp2()).clamp(I_MIN, I_MAX)
                } else {
                    i2
                };
                core1.tick(i1);
                let core1_segment = core1.segment();
                if sync {
                    core2.tick_synced(drive2, &core1_segment.resets[..core1_segment.count]);
                } else {
                    core2.tick(drive2);
                }
                let a = sh1.tick(&core1);
                let b = sh2.tick(&core2);
                last_saw = a.saw;
                let x = one.tick(i1, &[]);
                let segment = one.core().segment();
                assert_eq!(segment.count, core1_segment.count, "{case:?} sample {n}");
                for k in 0..segment.count {
                    null(core1_segment.resets[k], segment.resets[k], case, n);
                }
                let fracs = if sync {
                    &segment.resets[..segment.count]
                } else {
                    &[]
                };
                let y = two.tick(drive2, fracs);
                for (expected, actual) in [(a, x), (b, y)] {
                    null(expected.buffer, actual.buffer, case, n);
                    null(expected.saw, actual.saw, case, n);
                    null(expected.pulse, actual.pulse, case, n);
                }
                null(a.triangle, x.triangle, case, n);
                assert!(b.triangle.is_nan() && y.triangle.is_nan(), "{case:?}");
                null(
                    legacy_ring.step(sh1.crossings(), sh2.crossings()),
                    ring.step(one.crossings(), two.crossings()),
                    case,
                    n,
                );
            }
            assert!(core1.resets > 0 && core2.resets > 0, "{case:?}");
            assert_eq!(ring.dropped, 0, "{case:?}");
        }
    }
    Ok(())
}

fn filter_null(
    case: impl std::fmt::Debug + Copy,
    path: &mut impl FilterPath,
    mut step_native: impl FnMut(f64) -> f64,
) {
    // The existing 2× voice-path recipe, built independently around the native engine.
    let mut up = Up2::new();
    let mut down = Down2::new();
    down.fill(step_native(0.0));
    null(up.delay() + down.delay() as f64, path.latency(), case, 0);
    let mut min = f64::INFINITY;
    let mut max = f64::NEG_INFINITY;
    for n in 0..FRAMES {
        // Deterministic broadband excitation followed by the circuit's tail.
        let sample = if n < 768 {
            ((n * 149 % 257) as f64 / 128.0 - 1.0) * 0.20
        } else {
            0.0
        };
        let (a, b) = up.push(sample);
        let expected = down.push(step_native(a), step_native(b));
        let actual = path.tick(sample);
        null(expected, actual, case, n);
        min = min.min(actual);
        max = max.max(actual);
    }
    assert!(max - min > 1e-6, "silent filter in {case:?}");
}

#[test]
fn loaded_filter_taps_null_against_hi_native_engines() -> Result<(), String> {
    let cal1 = calibration();
    let cal2 = cal1.with_filters(Filters::Klm307);
    let controls = FilterControls {
        eg2_vcf: 0.0,
        to_vcf: 0.0,
        eg2_vca: 3.0,
    };
    let options = FilterOptions::DEFAULT;
    let factor = FilterRate::Fixed(2);
    for rate in RATES {
        for (hp, hp_peak, lp, lp_peak) in [
            (0.10, 0.0, 0.30, 0.20),
            (0.25, 0.35, 0.60, 0.50),
            (0.48, 0.66, 0.80, 0.78),
        ] {
            let mut panel = Panel::default();
            panel.high_pass.cutoff = hp;
            panel.high_pass.peak = hp_peak;
            panel.low_pass.cutoff = lp;
            panel.low_pass.peak = lp_peak;
            for (tap, index) in [
                (FilterTap::HpOut, 0),
                (FilterTap::LpOut, 1),
                (FilterTap::SignalOut, 2),
            ] {
                let mut rev1 = Rev1Filter::on(cal1, tap, rate, factor, &panel, controls, options)?;
                assert_eq!(rev1.read(), tap);
                let mut legacy1 =
                    rev1::Rev1::on(cal1, rate * 2.0, None, &panel, controls, true, 0.0, options)?;
                filter_null((1, rate, hp, hp_peak, lp, lp_peak, tap), &mut rev1, |x| {
                    legacy1.step(x)[index]
                });
                let mut rev2 = Rev2Filter::on(cal2, tap, rate, factor, &panel, controls, options)?;
                assert_eq!(rev2.read(), tap);
                let mut legacy2 = rev2::Rev2::on(cal2, rate * 2.0, &panel, controls, 0.0, options)?;
                filter_null((2, rate, hp, hp_peak, lp, lp_peak, tap), &mut rev2, |x| {
                    legacy2.step(x)[index]
                });
            }
        }
    }
    Ok(())
}
