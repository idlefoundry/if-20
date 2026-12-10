//! Plugin-independent access to IF-20's HI oscillator and loaded filter circuits.
//!
//! The units at this boundary are amperes, volts and fractions of a host sample.
//! Preparation can allocate. Stepping prepared state requires neither a plug-in
//! nor a lab process. See `docs/olifant-phase1.md` for the adapter contract.

use crate::calibration::Calibration;
use crate::hi::shapers::Shapers;
use crate::hi::vco_core::{Blep, Core, CoreMap};
use crate::hi::{rev1, rev2, vco_prep::Boundary};
use ms20_circuit::part::Section;

pub use crate::hi::precomputed::install as install_precomputed;
pub use crate::hi::rev1::Controls as FilterControls;
pub use crate::hi::rev1::{
    Options as FilterOptions, Path as Rev1Filter, Rate as FilterRate, Read as FilterTap,
};
pub use crate::hi::rev2::Path as Rev2Filter;
pub use crate::hi::ring::Ring;
pub use crate::hi::shapers::{Crossings, Outputs as VcoOutputs};
pub use ms20_circuit::{
    Panel,
    panel::{WaveformOne, WaveformTwo},
};

/// The two circuit variants, including each ramp's original buffer load.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VcoKind {
    One,
    Two,
}

impl VcoKind {
    pub(crate) fn core(self, cal: &Calibration, rate: f64) -> Result<Core, String> {
        let (section, boundary) = match self {
            Self::One => (Section::Vco1, Boundary::Core),
            Self::Two => (Section::Vco2, Boundary::Loaded),
        };
        Core::new(CoreMap::shared_at(section, cal, boundary)?, rate)
    }

    pub(crate) fn shapers(
        self,
        panel: &Panel,
        cal: &Calibration,
        rate: f64,
        core: &Core,
        current: f64,
    ) -> Result<Shapers, String> {
        let section = match self {
            Self::One => Section::Vco1,
            Self::Two => Section::Vco2,
        };
        let map = core.map();
        let mut shapers = Shapers::new(section, panel, cal, rate)?;
        shapers.prepare_glitch(panel, cal, map)?;
        let e = map.at(current);
        shapers.start_between(e.threshold, map.end + current / e.capacitance * e.event);
        if self == Self::Two {
            shapers.set_vco2_square(matches!(
                panel.waveform_two,
                WaveformTwo::Square | WaveformTwo::Ring
            ));
        }
        Ok(shapers)
    }
}

/// One host-rate ramp core and its waveshapers.
#[derive(Debug, Clone)]
pub struct Vco {
    core: Core,
    shapers: Shapers,
}

impl Vco {
    /// Delay of the band-limited audio in host samples. Reset and comparator
    /// event times are on the undelayed sample grid.
    pub const LATENCY: usize = Blep::LATENCY;

    /// Prepare at a nominal core current in amperes. This current sets the
    /// waveshapers' resting bias. The ramp starts in its IF-20 power-on state.
    pub fn new(
        kind: VcoKind,
        panel: &Panel,
        cal: &Calibration,
        rate: f64,
        initial_current: f64,
    ) -> Result<Self, String> {
        use crate::hi::vco_core::{I_MAX, I_MIN};
        if !(I_MIN..=I_MAX).contains(&initial_current) {
            return Err("initial VCO current must be within the core map".into());
        }
        let core = kind.core(cal, rate)?;
        let shapers = kind.shapers(panel, cal, rate, &core, initial_current)?;
        Ok(Self { core, shapers })
    }

    /// The core, including its current-to-period map and undelayed segments.
    pub fn core(&self) -> &Core {
        &self.core
    }

    /// Comparator crossings for the ring modulator, when its thresholds are watched.
    pub fn crossings(&self) -> &Crossings {
        self.shapers.crossings()
    }

    /// Circuit controls including live PW, VCO 2 square selection and comparator watch thresholds.
    pub fn shapers_mut(&mut self) -> &mut Shapers {
        &mut self.shapers
    }

    /// Render one sample. The caller supplies the core current in amperes, with any
    /// FM already applied. Hard-sync fractions must be sorted in the interval
    /// `[0, 1]`; pass an empty slice to run freely.
    #[inline]
    pub fn tick(&mut self, current: f64, sync: &[f64]) -> VcoOutputs {
        step_vco(
            &mut self.core,
            Some(&mut self.shapers),
            current,
            None,
            Some(sync),
        )
    }
}

/// IF-20 supplies its converter's cached logarithm when running freely, and
/// uses the synchronized core entry point even in samples without a reset.
#[inline]
pub(crate) fn step_vco(
    core: &mut Core,
    shapers: Option<&mut Shapers>,
    current: f64,
    ln_current: Option<f64>,
    sync: Option<&[f64]>,
) -> VcoOutputs {
    if let Some(fracs) = sync {
        core.tick_synced(current, fracs);
    } else if let Some(ln_current) = ln_current {
        core.tick_with_ln(current, ln_current);
    } else {
        core.tick(current);
    }
    shapers.map_or_else(VcoOutputs::default, |shapers| shapers.tick(core))
}

/// The host-rate interface to a loaded filter path. Both revisions retain their
/// original HP-to-LP-to-VCA circuit and allow probing a selected node.
pub trait FilterPath {
    /// Consume one host-rate sample in volts at the mixer output and return
    /// volts at the selected tap.
    fn tick(&mut self, volts: f64) -> f64;

    /// Audio group delay in host samples, including oversampling.
    fn latency(&self) -> f64;
}

impl FilterPath for rev1::Path {
    #[inline]
    fn tick(&mut self, volts: f64) -> f64 {
        self.process(volts)
    }

    fn latency(&self) -> f64 {
        self.latency()
    }
}

impl FilterPath for rev2::Path {
    #[inline]
    fn tick(&mut self, volts: f64) -> f64 {
        self.process(volts)
    }

    fn latency(&self) -> f64 {
        self.latency()
    }
}
