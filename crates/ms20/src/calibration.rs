//! The circuit a real-time model renders: a build and its trims, as `ms20-circuit` defines them
//! (`circuit::Build`, `Trims`). Every part, trim and law a model uses is read from them as data, and
//! a panel of dial marks becomes the electrical panel the models take through the build's tapers
//! (`ms20_circuit::controls`), so a calibrated build's measured knob laws apply.

use ms20_circuit::circuit::{self, Build, Filters};
use ms20_circuit::controls::{self, AudioLaw};
use ms20_circuit::part::{Part, Section};
use ms20_circuit::{Panel, Trims};

/// A build with the trims it is calibrated with.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Calibration {
    pub build: Build,
    pub trims: Trims,
}

impl Calibration {
    /// The transcription as drawn, with the factory adjustments.
    pub const DRAWING: Calibration = Calibration {
        build: Build::DRAWING,
        trims: Trims::FACTORY,
    };
    /// The hardware reference of 2026-11-06 (D86, D87, D89, D90, D94), FILTER TYPE REV 1.
    pub const REFERENCE_2026_11_06: Calibration = Calibration {
        build: Build::REFERENCE_2026_11_06,
        trims: Trims::REFERENCE_2026_11_06,
    };
    /// The hardware reference of 2026-11-23 (`docs/work/reference-2026-11-23-build-report.md`):
    /// the measured knob laws, PINK's C2, R181, R169, R69, the EG tracks, C6, R55, the KLM-307's VCA
    /// and the PWM IN normal; FILTER TYPE REV 1.
    pub const REFERENCE_2026_11_23: Calibration = Calibration {
        build: Build::REFERENCE_2026_11_23,
        trims: Trims::REFERENCE_2026_11_23,
    };

    /// The same circuit with FILTER TYPE at `filters` (REV 1 the Korg35 pair, REV 2 the
    /// KLM-307's), as `Build::REFERENCE_2026_11_23_REV2` is `REFERENCE_2026_11_23`'s.
    pub const fn with_filters(self, filters: Filters) -> Calibration {
        Calibration {
            build: Build {
                filters,
                ..self.build
            },
            trims: self.trims,
        }
    }

    /// The typed parts of `sections` at `panel` (electrical fractions).
    pub fn parts(&self, sections: &[Section], panel: &Panel) -> Result<Vec<Part>, String> {
        circuit::parts_with(sections, panel, &self.trims, self.build)
    }

    /// The electrical panel for a panel of dial marks (each pot field its mark, 0 to 10; MASTER
    /// TUNE and VCO 2 PITCH -5 to 5), each pot through this build's taper: a measured law on a
    /// calibrated build, the printed letter (the generic two-decade curve for A and C) on a drawn
    /// one. Not for the audio thread (it builds each control's section to read its taper).
    pub fn panel(&self, marks: &Panel) -> Result<Panel, String> {
        controls::electrical_panel(marks, AudioLaw::GenericTwoDecades, self.build)
    }
}

/// The circuit the real-time models render when none is given (D100, D122: the hardware
/// reference's calibration): the session of 2026-11-23, switched together with the KLM-307 VCA's
/// HI model so the default renders the whole path to SIGNAL OUT (the owner's answers of
/// 2026-11-24, `docs/work/reference-2026-11-23-vca.md`). [`Calibration::REFERENCE_2026_11_06`]
/// stays selectable, its renders bit-identical (`examples/rev1_checksum.rs`).
pub const DEFAULT: Calibration = Calibration::REFERENCE_2026_11_23;

impl Calibration {
    /// The calibration a name gives: `drawing`, `2026-11-06` or `2026-11-23` (FILTER TYPE REV 1).
    pub fn named(name: &str) -> Result<Calibration, String> {
        match name {
            "drawing" => Ok(Calibration::DRAWING),
            "2026-11-06" => Ok(Calibration::REFERENCE_2026_11_06),
            "2026-11-23" => Ok(Calibration::REFERENCE_2026_11_23),
            other => Err(format!("unknown calibration {other}")),
        }
    }
}

/// The calibration `MS20_CALIBRATION` names ([`Calibration::named`]), or [`DEFAULT`] where it is
/// unset: for the examples and cost benches, never the audio thread.
pub fn from_env() -> Result<Calibration, String> {
    match std::env::var("MS20_CALIBRATION") {
        Ok(name) => Calibration::named(&name),
        Err(std::env::VarError::NotPresent) => Ok(DEFAULT),
        Err(e) => Err(format!("MS20_CALIBRATION: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A panel of marks reaches each build's own tapers: on 2026-11-23 LP CUTOFF mark 7 is the
    /// measured law's 0.69636 and LEVEL mark 5 its measured law; on 2026-11-06 CUTOFF is
    /// printed B (the mark over 10) and LEVEL printed A (the generic two-decade curve).
    #[test]
    fn marks_reach_each_builds_tapers() {
        let mut marks = Panel {
            mixer_one: 5.0,
            master_tune: 0.0,
            interval: 0.0,
            ..Panel::default()
        };
        marks.low_pass.cutoff = 7.0;
        marks.low_pass.peak = 0.0;
        let new = Calibration::REFERENCE_2026_11_23
            .panel(&marks)
            .expect("new");
        assert_eq!(new.low_pass.cutoff, 0.69636);
        let level = ms20_circuit::part::MeasuredLaw::Level
            .fraction(5.0)
            .expect("law");
        assert_eq!(new.mixer_one, level);
        let old = Calibration::REFERENCE_2026_11_06
            .panel(&marks)
            .expect("old");
        assert!((old.low_pass.cutoff - 0.7).abs() < 1e-15);
        let a = (10_f64.powf(2.0 * 5.0 / 10.0) - 1.0) / 99.0;
        assert!((old.mixer_one - a).abs() < 1e-15);
        assert_ne!(new.mixer_one, old.mixer_one);
        // The ranges, waveforms and button are copied; a mark off the dial is refused.
        assert_eq!(new.range_one, marks.range_one);
        marks.low_pass.cutoff = 10.5;
        assert!(Calibration::REFERENCE_2026_11_23.panel(&marks).is_err());
        marks.low_pass.cutoff = f64::NAN;
        assert!(Calibration::REFERENCE_2026_11_23.panel(&marks).is_err());
    }

    /// EG2 was accepted on the drawing (D111); its parts on 2026-11-06 are the drawing's, so those
    /// figures are 2026-11-06's. On 2026-11-23 they differ (R181, R169, the tracks).
    #[test]
    fn eg2_of_2026_11_06_is_the_drawings() {
        let p = Panel::default();
        let eg2 = |c: Calibration| c.parts(&[Section::Eg2], &p).expect("EG2");
        assert_eq!(
            eg2(Calibration::DRAWING),
            eg2(Calibration::REFERENCE_2026_11_06)
        );
        assert_ne!(
            eg2(Calibration::DRAWING),
            eg2(Calibration::REFERENCE_2026_11_23)
        );
    }

    #[test]
    fn names_give_the_calibrations() {
        assert_eq!(
            Calibration::named("2026-11-23"),
            Ok(Calibration::REFERENCE_2026_11_23)
        );
        assert_eq!(
            Calibration::named("2026-11-06"),
            Ok(Calibration::REFERENCE_2026_11_06)
        );
        assert_eq!(Calibration::named("drawing"), Ok(Calibration::DRAWING));
        assert!(Calibration::named("2026-11-24").is_err());
    }

    #[test]
    fn filter_type_switches_only_the_filters() {
        let rev2 = Calibration::REFERENCE_2026_11_23.with_filters(Filters::Klm307);
        assert_eq!(rev2.build, Build::REFERENCE_2026_11_23_REV2);
        assert_eq!(rev2.trims, Trims::REFERENCE_2026_11_23);
        let back = rev2.with_filters(Filters::Korg35);
        assert_eq!(back, Calibration::REFERENCE_2026_11_23);
    }
}
