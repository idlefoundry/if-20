//! The complete real-time mono MS-20 voice at HI:
//! - Keyboard pitch path (portamento, MIDI pitch bend, `TOTAL` modulation bus, both exponential
//!   converters, cores with alias-free K-2 MK II `SYNC` & `FM`, and waveshapers with live PWM),
//! - S-trigger, MG, EG1, EG2, White/Pink Noise, Ring Modulator, Mixer,
//! - Switchable REV 1 (Korg35 HPF/LPF) & REV 2 (KLM-307 LM13600 OTA HPF/LPF) + KLM-307 VCA
//!   with zero-alloc real-time sweeps and clickless 64-sample hot-swap,
//! - Full 37-jack live patchbay routing matrix (`PatchMatrix` / `JackBus`) with break-jack
//!   normals, Sample & Hold (`hi::aux::SampleHold`), optical Modulation VCA
//!   (`hi::aux::ModulationVca`), Wheel (`hi::aux::Wheel`), and KLM-129 External Signal Processor
//!   (`hi::esp::Esp`).
//!
//! Construction (`Voice::new`, `Voice::with_options`, `Voice::enable_rev2`) prepares or fetches
//! cached tables off the audio thread. Audio stepping (`Voice::step`, `Voice::step_with_ext`,
//! `Voice::process_block`) and `Voice::set_panel_realtime` allocate nothing.

use super::{
    aux::{ModulationVca, SampleHold, Wheel},
    eg1::{self, Eg1},
    eg2,
    eg2_events::{self, Envelope as Eg2},
    esp::{Esp, EspOutput},
    mg::{self, Mg},
    mixer::Mixer,
    noise::{self, Noise},
    patchbay::{InJack, JackBus, OutJack, PatchMatrix},
    pitch::PitchPath,
    rev1, rev2,
    ring::Ring,
    trigger::Trigger,
    vco_core::CoreMap,
    vco_expo::Table,
    vco_prep::Boundary,
};
use crate::calibration::Calibration;
use ms20_circuit::{
    Panel,
    circuit::Filters,
    panel::{WaveformOne, WaveformTwo},
    part::Section,
};

/// Aggregated solver and event counters across every real-time block in [`Voice`].
#[derive(Debug, Clone, Copy, Default)]
pub struct Counters {
    pub rev1: rev1::Counters,
    pub rev2: rev1::Counters,
    pub eg1: eg1::Counters,
    pub eg2_events: eg2_events::Counters,
    pub eg2_timing: eg2::Counters,
    pub shapers_newton_caps: [u64; 2],
    pub ring_dropped: u64,
    pub filter_rate_switches: u64,
}

impl Counters {
    /// Total solver iteration caps across the entire voice (must stay 0 in valid runs).
    pub fn total_caps(&self) -> u64 {
        self.rev1.capped
            + self.rev2.capped
            + self.eg1.capped
            + self.eg2_events.capped
            + self.eg2_timing.capped
            + self.shapers_newton_caps[0]
            + self.shapers_newton_caps[1]
    }
}

/// Pre-warms every process-wide cached table needed by [`Voice`] for `cal` (MG grid, VCO core
/// maps, all 4 range exponential-converter tables for VCO 1 and VCO 2, ring character, and
/// real-time HP pole-pair table). Safe to run on a background helper thread at plug-in load.
pub fn warm_shared_tables(cal: &Calibration) -> Result<(), String> {
    let _ = mg::Grid::shared(cal)?;
    let _ = CoreMap::shared_at(Section::Vco1, cal, Boundary::Core)?;
    let _ = CoreMap::shared_at(Section::Vco2, cal, Boundary::Loaded)?;
    for range in [1, 2, 4, 8] {
        let _ = Table::shared(Section::Vco1, range, cal)?;
        let _ = Table::shared(Section::Vco2, range, cal)?;
    }
    let _ = super::ring::Character::of(cal)?;
    rev1::warm_realtime_tables(cal)?;
    rev2::warm_shared_tables(cal)?;
    Ok(())
}

/// Post-VCA trim applied to REV 2 (`Filters::Klm307`) `SIGNAL OUT` when
/// [`Voice::set_rev2_level_match`] is on, so REV 2's steady-state RMS meets REV 1's (`Korg35`)
/// on `Calibration::REFERENCE_2026_11_23`. Measured on a single sawtooth (VCO 1, 16'), MIDI 48,
/// 60 and 69, LPF cutoff 0.7..0.85, PEAK 0.2..0.45, VOLUME 0.7, EG2 sustain 1 (the geometric
/// mean of the REV 1 / REV 2 RMS ratios, 0.198129 or -14.06 dB, spread 0.1941..0.2069 i.e.
/// within +-0.28 dB; see `rev2_level_match_gain_matches_rev1_rms`). It is a pure output scalar:
/// no filter, OTA, diode or VCA element sees it.
pub const REV2_LEVEL_MATCH_GAIN: f64 = 0.198_129;

/// Upper bound of [`Voice::set_drive_db`], dB.
pub const DRIVE_DB_MAX: f64 = 24.0;
/// Bound of [`Voice::set_voice_cutoff_offset`] (panel cutoff fraction).
pub const CUTOFF_OFFSET_MAX: f64 = 0.08;
/// Bound of [`Voice::set_voice_detune_cents`], cents.
pub const DETUNE_CENTS_MAX: f64 = 1200.0;
/// Time constant of the per-sample DRIVE and REV 2 level-match smoothers, s.
const SMOOTH_TAU_S: f64 = 0.005;
/// Gate-low gap forced by [`Voice::reset_for_note`] (`retrigger = true`) before the next
/// `note_on` gates again, s. After a long-held key the S-trigger (C17 through R85 into IC13.b's
/// Schmitt trigger) returns high 8.27 ms after the gate drops (397 samples at 48 kHz) and EG2
/// retriggers from a 404-sample gap; 9.5 ms leaves ~15% margin.
pub const RETRIGGER_GAP_S: f64 = 0.0095;

/// Complete real-time mono MS-20 voice (`SIGNAL OUT` in volts).
///
/// `Clone` deep-copies every block's state (shared prepared tables stay behind their `Arc`s),
/// so a fully built voice can be duplicated for polyphony off the audio thread far faster than
/// building one; the copy does not alias the original.
#[derive(Debug, Clone)]
pub struct Voice {
    cal: Calibration,
    rate: f64,
    dt: f64,
    panel: Panel,
    key_held: bool,
    trig_sw_held: bool,
    last_trigger: f64,
    last_eg1_trigger: f64,
    trigger: Trigger,
    mg: Mg,
    eg1: Eg1,
    eg2: Eg2,
    pitch: PitchPath,
    noise: Noise,
    ring: Ring,
    ring_watching: bool,
    mixer: Mixer,
    filters: rev1::Path,
    filters_rev2: Option<Box<rev2::Path>>,
    use_rev2: bool,
    filter_rate: rev1::Rate,
    sh: SampleHold,
    mvca: ModulationVca,
    wheel: Wheel,
    esp: Esp,
    patch: PatchMatrix,
    jacks: JackBus,
    /// Bitmask of patchbay input jacks receiving external CV (e.g. host LFOs patched to jacks).
    ext_in_mask: u32,
    /// Per-input-jack external voltages (V), read whenever the matching bit in `ext_in_mask` is set.
    ext_in_volts: [f64; InJack::COUNT],
    sync: bool,
    fm: bool,
    mod_wheel: f64,
    last_controls: rev1::Controls,
    last_mg: mg::Output,
    last_esp: EspOutput,
    last_out: f64,
    last_pw_patched: bool,
    xfade_from: f64,
    xfade_rem: usize,
    /// One-pole smoothing coefficient for DRIVE and the REV 2 level-match trim.
    smooth_coef: f64,
    /// Pre-filter DRIVE: dial (dB), target and smoothed linear gain.
    drive_db: f64,
    drive_target: f64,
    drive_lin: f64,
    /// MIDI pitch bend (semitones) and per-voice detune (cents), summed into the pitch path.
    pitch_bend_st: f64,
    detune_cents: f64,
    /// Per-voice HP/LP cutoff offset (panel fraction) applied to both filter revisions.
    cutoff_offset: f64,
    /// Post-VCA REV 2 level matching: switch and smoothed trim.
    rev2_level_match: bool,
    rev2_trim: f64,
    /// Forced gate-low samples left before a deferred `note_on` gates (see `reset_for_note`).
    regate_rem: usize,
    regate_pending: bool,
    regate_gap: usize,
}

impl Voice {
    /// Builds a mono MS-20 voice on `cal` at `rate` Hz with the live white noise source and HI
    /// switching filter path (`rev1::Rate::Hi`). Call off the audio thread.
    pub fn new(panel: &Panel, cal: &Calibration, rate: f64) -> Result<Self, String> {
        Self::with_options(panel, cal, rate, noise::Source::White, rev1::Rate::Hi)
    }

    /// Builds a mono MS-20 voice with explicit noise source (`Source::White` for live play,
    /// `Source::Reference` for ngspice parity) and filter rate mode. Call off the audio thread.
    pub fn with_options(
        panel: &Panel,
        cal: &Calibration,
        rate: f64,
        noise_source: noise::Source,
        filter_rate: rev1::Rate,
    ) -> Result<Self, String> {
        if !rate.is_finite() || rate < 32_000.0 {
            return Err("invalid voice sample rate".into());
        }
        let trigger = Trigger::new(panel, cal, rate, 1e6)?;
        let last_trigger = trigger.output();
        let mg = Mg::new(panel, cal, rate)?;
        let mut eg1 = Eg1::new(panel, cal, rate)?;
        eg1.rest()?;
        let eg1_source_r = eg1.output_nodes().vco.r;
        let eg2 = Eg2::new(panel, &cal.trims, cal.build, rate)?;
        let pitch = PitchPath::for_voice(panel, cal, rate, mg::TRIANGLE_SOURCE, eg1_source_r)?
            .with_shapers(panel, cal, rate)?;
        let mut noise = Noise::new(cal, rate, noise_source)?;
        noise.start();
        let ring = Ring::new(cal, rate)?;
        let mixer = Mixer::new(cal, panel, rate)?;

        let last_mg = mg.output();
        let (_, to_vcf) = pitch.bus().eval(last_mg.triangle, eg1.output().vco);
        let eg2_out = eg2.present();
        let controls = rev1::Controls {
            eg2_vcf: -eg2_out.reverse,
            to_vcf,
            eg2_vca: eg2_out.vca,
        };
        let mut filters = rev1::Path::on(
            *cal,
            rev1::Read::SignalOut,
            rate,
            filter_rate,
            panel,
            controls,
            rev1::Options::DEFAULT,
        )?;
        filters.enable_realtime_pots(panel)?;

        let sh = SampleHold::new(cal, rate)?;
        let mvca = ModulationVca::new(cal, rate)?;
        let wheel = Wheel::new(cal)?;
        let esp = Esp::new(panel, cal, rate)?;

        let mut v = Self {
            cal: *cal,
            rate,
            dt: 1.0 / rate,
            panel: *panel,
            key_held: false,
            trig_sw_held: false,
            last_trigger,
            last_eg1_trigger: last_trigger,
            trigger,
            mg,
            eg1,
            eg2,
            pitch,
            noise,
            ring,
            ring_watching: false,
            mixer,
            filters,
            filters_rev2: None,
            use_rev2: false,
            filter_rate,
            sh,
            mvca,
            wheel,
            esp,
            patch: PatchMatrix::new(),
            jacks: JackBus::default(),
            ext_in_mask: 0,
            ext_in_volts: [0.0; InJack::COUNT],
            sync: false,
            fm: false,
            mod_wheel: 0.0,
            last_controls: controls,
            last_mg,
            last_esp: EspOutput::default(),
            last_out: 0.0,
            last_pw_patched: false,
            xfade_from: 0.0,
            xfade_rem: 0,
            smooth_coef: 1.0 - libm::exp(-1.0 / (SMOOTH_TAU_S * rate)),
            drive_db: 0.0,
            drive_target: 1.0,
            drive_lin: 1.0,
            pitch_bend_st: 0.0,
            detune_cents: 0.0,
            cutoff_offset: 0.0,
            rev2_level_match: false,
            rev2_trim: 1.0,
            regate_rem: 0,
            regate_pending: false,
            regate_gap: (RETRIGGER_GAP_S * rate).ceil() as usize,
        };
        v.sync_mixer_and_ring(panel);
        Ok(v)
    }

    // --- Polyphony helpers ---------------------------------------------------------------------

    /// Pre-filter DRIVE, `0..=24` dB: the mixed VCO/noise signal entering the filters (both the
    /// unpatched and patched paths, REV 1 and REV 2) is scaled by `10^(db/20)`, smoothed by a
    /// ~5 ms one-pole per sample (no zipper noise), so the Korg35 diodes / LM13600 OTAs are
    /// driven harder without touching any circuit element. Zero allocations.
    pub fn set_drive_db(&mut self, db: f64) {
        let db = if db.is_finite() {
            db.clamp(0.0, DRIVE_DB_MAX)
        } else {
            0.0
        };
        self.drive_db = db;
        self.drive_target = if db == 0.0 {
            1.0
        } else {
            libm::pow(10.0, db / 20.0)
        };
    }

    /// Current DRIVE dial (dB).
    pub fn drive_db(&self) -> f64 {
        self.drive_db
    }

    /// Per-voice pitch offset in cents (`±1200`), added on top of MIDI pitch bend (for
    /// `UNISON`, `DOUBLE` and `ENTROPY` spread). Zero allocations.
    pub fn set_voice_detune_cents(&mut self, cents: f64) {
        self.detune_cents = if cents.is_finite() {
            cents.clamp(-DETUNE_CENTS_MAX, DETUNE_CENTS_MAX)
        } else {
            0.0
        };
        self.apply_pitch_bend();
    }

    /// Current per-voice detune (cents).
    pub fn voice_detune_cents(&self) -> f64 {
        self.detune_cents
    }

    #[inline]
    fn apply_pitch_bend(&mut self) {
        self.pitch
            .set_pitch_bend(self.pitch_bend_st + self.detune_cents / 100.0);
    }

    /// Per-voice HP and LP cutoff offset (panel fraction, clamped to `±0.08`) for `ENTROPY`
    /// unit-to-unit filter spread. Applied in place to both REV 1 and REV 2 (zero allocations)
    /// and kept on every later [`Voice::set_panel`] / [`Voice::set_panel_realtime`].
    pub fn set_voice_cutoff_offset(&mut self, offset: f64) -> Result<(), String> {
        let off = if offset.is_finite() {
            offset.clamp(-CUTOFF_OFFSET_MAX, CUTOFF_OFFSET_MAX)
        } else {
            0.0
        };
        if off == self.cutoff_offset {
            return Ok(());
        }
        self.cutoff_offset = off;
        let fp = self.filter_panel(&self.panel);
        self.filters.set_panel_realtime(&fp)?;
        if let Some(f2) = self.filters_rev2.as_mut() {
            f2.set_panel_realtime(&fp)?;
        }
        Ok(())
    }

    /// Current per-voice cutoff offset.
    pub fn voice_cutoff_offset(&self) -> f64 {
        self.cutoff_offset
    }

    /// The panel the filters see: `panel` with this voice's cutoff offset (identical when the
    /// offset is zero).
    #[inline]
    fn filter_panel(&self, panel: &Panel) -> Panel {
        let mut p = *panel;
        if self.cutoff_offset != 0.0 {
            p.high_pass.cutoff = (p.high_pass.cutoff + self.cutoff_offset).clamp(0.0, 1.0);
            p.low_pass.cutoff = (p.low_pass.cutoff + self.cutoff_offset).clamp(0.0, 1.0);
        }
        p
    }

    /// Reseeds the white/pink noise generator so cloned voices do not comb-filter on identical
    /// noise. Zero allocations.
    pub fn reseed_noise(&mut self, seed: u64) {
        self.noise.reseed(seed);
    }

    /// Enables the post-VCA REV 2 level match ([`REV2_LEVEL_MATCH_GAIN`], smoothed ~5 ms, and
    /// carried through the 64-sample REV 1 <-> REV 2 crossfade). Off by default so circuit tests
    /// see raw `SIGNAL OUT` volts; the plug-in turns it on.
    pub fn set_rev2_level_match(&mut self, enabled: bool) {
        self.rev2_level_match = enabled;
    }

    /// Whether the REV 2 level match is on.
    pub fn rev2_level_match(&self) -> bool {
        self.rev2_level_match
    }

    /// `true` while the voice can still sound: key or `TRIG SW` held, EG2's VCA control above
    /// 0.1 mV, output above 10 uV, a forced retrigger gap pending, or a crossfade running.
    /// Idle polyphonic voices can stop being stepped once this is `false`.
    pub fn is_audible(&self) -> bool {
        self.key_held
            || self.trig_sw_held
            || self.regate_pending
            || self.last_controls.eg2_vca > 1e-4
            || self.last_out.abs() > 1e-5
            || self.xfade_rem > 0
    }

    /// EG2's present VCA control (V): for quietest-voice stealing and visualizer brightness.
    pub fn eg2_vca_now(&self) -> f64 {
        self.last_controls.eg2_vca
    }

    /// Whether the key gate is held.
    pub fn key_held(&self) -> bool {
        self.key_held
    }

    /// Prepares the voice for a new (possibly stolen) note. With `retrigger` and a key already
    /// held (or released too recently for the S-trigger to have recovered), the gate is forced low for [`RETRIGGER_GAP_S`] (9.5 ms) so the S-trigger returns high and the following
    /// [`Voice::note_on`] / [`Voice::key_on`] fires both envelopes again (the new pitch is
    /// taken at once; only the gate waits). Without `retrigger` the next note is legato. Any
    /// running crossfade is kept. Zero allocations.
    pub fn reset_for_note(&mut self, retrigger: bool) {
        // Also when the key was released only moments ago and the S-trigger has not yet
        // recovered (it rests high, ~5.09 V).
        if retrigger && (self.key_held || self.regate_pending || self.last_trigger < 2.5) {
            self.key_held = false;
            self.regate_rem = self.regate_gap.max(1);
            self.regate_pending = false;
        }
    }

    #[inline]
    fn gate_on(&mut self) {
        if self.regate_rem > 0 {
            self.regate_pending = true;
        } else {
            self.key_held = true;
        }
    }

    /// Counts down a forced retrigger gap, gating a deferred note when it ends.
    #[inline]
    fn tick_regate(&mut self) {
        if self.regate_rem > 0 {
            self.regate_rem -= 1;
            if self.regate_rem == 0 && self.regate_pending {
                self.regate_pending = false;
                self.key_held = true;
            }
        }
    }

    /// The mixed signal scaled by the smoothed DRIVE gain.
    #[inline]
    fn drive(&mut self, mixed: f64) -> f64 {
        if self.drive_lin != self.drive_target {
            let d = self.drive_target - self.drive_lin;
            self.drive_lin = if d.abs() < 1e-7 {
                self.drive_target
            } else {
                self.drive_lin + d * self.smooth_coef
            };
        }
        if self.drive_lin == 1.0 {
            mixed
        } else {
            mixed * self.drive_lin
        }
    }

    /// Advances the smoothed REV 2 trim (every sample, whichever revision plays, so a REV 1 ->
    /// REV 2 swap already sees the settled trim) and applies it to `y` when REV 2 produced it.
    #[inline]
    fn rev2_trim(&mut self, y: f64, rev2_active: bool) -> f64 {
        let target = if self.rev2_level_match {
            REV2_LEVEL_MATCH_GAIN
        } else {
            1.0
        };
        if self.rev2_trim != target {
            let d = target - self.rev2_trim;
            self.rev2_trim = if d.abs() < 1e-7 {
                target
            } else {
                self.rev2_trim + d * self.smooth_coef
            };
        }
        if rev2_active && self.rev2_trim != 1.0 {
            y * self.rev2_trim
        } else {
            y
        }
    }

    /// Pre-builds the real-time REV 2 (`LM13600` OTA) filter + VCA path off the audio thread so
    /// [`Voice::set_filter_type`] / [`Voice::set_switches`] hot-swaps instantaneously with zero
    /// allocations and a clickless 64-sample crossfade.
    /// Builds a real-time REV 2 filter + VCA path off the audio thread, ready to be swapped in via
    /// [`Voice::install_rev2`].
    pub fn build_rev2(
        panel: &Panel,
        cal: &Calibration,
        rate: f64,
        filter_rate: rev1::Rate,
        controls: rev1::Controls,
    ) -> Result<Box<rev2::Path>, String> {
        let rev2_cal = cal.with_filters(Filters::Klm307);
        let mut p2 = rev2::Path::on(
            rev2_cal,
            rev1::Read::SignalOut,
            rate,
            filter_rate,
            panel,
            controls,
            rev1::Options::DEFAULT,
        )?;
        p2.enable_realtime_pots(panel)?;
        Ok(Box::new(p2))
    }

    /// Swaps a pre-built REV 2 path into the voice on the audio thread (zero allocations) and
    /// returns any previous REV 2 path to drop off-thread.
    pub fn install_rev2(&mut self, mut p2: Box<rev2::Path>) -> Option<Box<rev2::Path>> {
        let _ = p2.set_panel_realtime(&self.filter_panel(&self.panel));
        let _ = p2.set_controls(self.last_controls);
        self.filters_rev2.replace(p2)
    }

    pub fn enable_rev2(&mut self) -> Result<(), String> {
        if self.filters_rev2.is_some() {
            return Ok(());
        }
        let p2 = Self::build_rev2(
            &self.filter_panel(&self.panel),
            &self.cal,
            self.rate,
            self.filter_rate,
            self.last_controls,
        )?;
        self.filters_rev2 = Some(p2);
        Ok(())
    }

    /// Switches between REV 1 (`false`, Korg35) and REV 2 (`true`, KLM-307 LM13600 OTA) with a
    /// clickless 64-sample crossfade (zero allocations; requires [`Voice::enable_rev2`]).
    pub fn set_filter_type(&mut self, use_rev2: bool) {
        let want = use_rev2 && self.filters_rev2.is_some();
        if want != self.use_rev2 {
            self.use_rev2 = want;
            self.xfade_from = self.last_out;
            self.xfade_rem = 64;
        }
    }

    /// Active filter revision (`Filters::Korg35` or `Filters::Klm307`).
    pub fn filter_type(&self) -> Filters {
        if self.use_rev2 {
            Filters::Klm307
        } else {
            Filters::Korg35
        }
    }

    /// Updates K-2 MK II front-panel slide switches (`SYNC`, `FM`, `FILTER TYPE REV 2`) with zero
    /// allocations.
    pub fn set_switches(&mut self, sync: bool, fm: bool, use_rev2: bool) {
        self.sync = sync;
        self.fm = fm;
        self.pitch.set_sync_fm(sync, fm);
        self.set_filter_type(use_rev2);
    }

    /// Updates MIDI Pitch Bend (`semitones`, e.g. `±2.0`) and Mod Wheel (`0.0..=1.0`), zero allocs.
    pub fn set_midi_controllers(&mut self, pitch_bend_semitones: f64, mod_wheel: f64) {
        self.pitch_bend_st = if pitch_bend_semitones.is_finite() {
            pitch_bend_semitones
        } else {
            0.0
        };
        self.apply_pitch_bend();
        let mw = if mod_wheel.is_finite() {
            mod_wheel.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.mod_wheel = mw;
        // Map MIDI Mod Wheel [0..1] to upper half of centre-tapped wheel [0.5..1.0] (0..+15 V).
        self.wheel.set_position(0.5 + 0.5 * mw);
    }

    /// Updates momentary `TRIG SW` / Wheel button state (drives `OutJack::TrigSwOut`).
    pub fn set_trig_sw(&mut self, held: bool) {
        self.trig_sw_held = held;
        self.wheel.set_button(held);
    }

    /// Replaces the live 37-jack patchbay routing table (zero allocations).
    pub fn set_patch(&mut self, patch: PatchMatrix) {
        self.patch = patch;
        if !self.is_in_plugged(InJack::HzvIn) && !self.is_in_plugged(InJack::VOctIn) {
            self.pitch.set_cv_override(None);
        }
        if !self.is_in_plugged(InJack::PwmIn) && self.last_pw_patched {
            let _ = self.pitch.set_pw_effective(self.panel.pulse_width);
            self.last_pw_patched = false;
        }
    }

    /// Injects external per-input-jack voltages (e.g. host LFOs patched into MS-20 input jacks).
    /// Bit `jack as u8` of `mask` marks that input jack as plugged with `volts[jack as usize]`
    /// (in volts, clamped to `±15 V`). Zero allocations.
    #[inline]
    pub fn set_external_inputs(&mut self, mask: u32, volts: [f64; InJack::COUNT]) {
        let prev_mask = self.ext_in_mask;
        self.ext_in_mask = mask;
        self.ext_in_volts = volts;
        if prev_mask != mask {
            if !self.is_in_plugged(InJack::HzvIn) && !self.is_in_plugged(InJack::VOctIn) {
                self.pitch.set_cv_override(None);
            }
            if !self.is_in_plugged(InJack::PwmIn) && self.last_pw_patched {
                let _ = self.pitch.set_pw_effective(self.panel.pulse_width);
                self.last_pw_patched = false;
            }
        }
    }

    #[inline]
    fn is_in_plugged(&self, jack: InJack) -> bool {
        self.patch.is_plugged(jack) || (self.ext_in_mask & (1u32 << (jack as u8))) != 0
    }

    #[inline]
    fn read_in(&self, jack: InJack) -> Option<f64> {
        let phys = self.patch.read(jack, &self.jacks);
        let ext = if (self.ext_in_mask & (1u32 << (jack as u8))) != 0 {
            let v = self.ext_in_volts[jack as usize];
            Some(if v.is_finite() { v.clamp(-15.0, 15.0) } else { 0.0 })
        } else {
            None
        };
        match (phys, ext) {
            (Some(a), Some(b)) => Some((a + b).clamp(-15.0, 15.0)),
            (Some(a), None) => Some(a),
            (None, Some(b)) => Some(b),
            (None, None) => None,
        }
    }

    #[inline]
    fn read_in_or(&self, jack: InJack, normal: f64) -> f64 {
        self.read_in(jack).unwrap_or(normal)
    }

    /// Active patchbay routing matrix.
    pub fn patch(&self) -> &PatchMatrix {
        &self.patch
    }

    /// Live output voltages of all 21 patchbay output jacks (V).
    pub fn jacks(&self) -> &JackBus {
        &self.jacks
    }

    /// Syncs mixer source loads onto the saw shapers and ring mod, and enables comparator watching
    /// only while `WaveformTwo::Ring` is selected.
    fn sync_mixer_and_ring(&mut self, panel: &Panel) {
        let loads = self.mixer.source_loads();
        let ring_on = panel.waveform_two == WaveformTwo::Ring;
        if let Some(sh) = self.pitch.shapers_mut() {
            sh[0].set_saw_load(if panel.waveform_one == WaveformOne::Saw {
                loads[0]
            } else {
                0.0
            });
            sh[1].set_saw_load(if panel.waveform_two == WaveformTwo::Saw {
                loads[1]
            } else {
                0.0
            });
            self.ring.set_load(if ring_on { loads[1] } else { 0.0 });
            if ring_on {
                if !self.ring_watching {
                    sh[0].watch(self.ring.thresholds(0));
                    sh[1].watch(self.ring.thresholds(1));
                    self.ring
                        .start(sh[0].comparator_output(), sh[1].comparator_output());
                    self.ring_watching = true;
                }
            } else if self.ring_watching {
                sh[0].clear_watch();
                sh[1].clear_watch();
                self.ring_watching = false;
            }
        }
    }

    /// Presses a 37-key bed key (`0..=36`, C2..C5) and gates both envelopes.
    pub fn key_on(&mut self, key: usize) {
        self.pitch.key(key);
        self.gate_on();
    }

    /// Releases the key (C6 holds pitch; S-trigger returns high).
    pub fn key_off(&mut self) {
        self.pitch.release();
        self.key_held = false;
        self.regate_pending = false;
    }

    /// Presses a MIDI note (exact on C2..C5 = 36..=72, extrapolated in Hz/V outside) and gates
    /// both envelopes (after the gap, if [`Voice::reset_for_note`] forced one).
    pub fn note_on(&mut self, note: u8) {
        self.pitch.midi_note(note);
        self.gate_on();
    }

    /// Releases the current MIDI note.
    pub fn note_off(&mut self) {
        self.pitch.release();
        self.key_held = false;
        self.regate_pending = false;
    }

    /// Immediately sets keyboard CV (C6) to `key` (`0..=36`) without portamento glide or gate
    /// change (useful for settled test startup).
    pub fn hold_key_at(&mut self, key: usize) {
        let v = self.pitch.keys().buffered[key.min(36)];
        self.pitch.hold_at(v);
    }

    /// Immediately sets keyboard CV (C6) to `note` without portamento glide or gate change.
    pub fn hold_midi_at(&mut self, note: u8) {
        let v = self.pitch.keys().midi_voltage(note);
        self.pitch.hold_at(v);
    }

    /// Applies an electrical `Panel`. Pitch, MG, EG1, EG2 ADSR, ESP, mixer and waveshapers update
    /// without allocation; filter/VCA and EG2 HOLD rebuild only when those fields change.
    pub fn set_panel(&mut self, panel: &Panel) -> Result<(), String> {
        self.pitch.set_panel(panel)?;
        self.mg.set_panel(panel)?;
        self.eg1.set_panel(panel)?;
        self.eg2.set_panel(panel)?;
        self.mixer.set_panel(panel)?;
        self.esp.set_panel(panel)?;
        self.sync_mixer_and_ring(panel);
        let filter_changed = panel.high_pass != self.panel.high_pass
            || panel.low_pass != self.panel.low_pass
            || (panel.volume - self.panel.volume).abs() > 1e-12;
        if filter_changed {
            let fp = self.filter_panel(panel);
            self.filters.set_panel(&fp)?;
            if let Some(f2) = self.filters_rev2.as_mut() {
                f2.set_panel(&fp)?;
            }
        }
        self.panel = *panel;
        Ok(())
    }

    /// Applies all real-time-safe controls (pitch, scale, waveforms, PW, FM depths, portamento,
    /// MG, EG1, EG2 ADSR, ESP, mixer, ring mod, HPF/LPF Cutoff/Peak/Mod/EG, and Volume on both
    /// REV 1 and REV 2) with zero allocations. Leaves only `eg2.hold` untouched so HOLD tables
    /// can be prepared on a background thread and swapped in via [`Voice::swap_eg2_hold`].
    pub fn set_panel_realtime(&mut self, panel: &Panel) -> Result<(), String> {
        self.pitch.set_panel(panel)?;
        self.mg.set_panel(panel)?;
        self.eg1.set_panel(panel)?;
        self.eg2.set_adsr_panel(panel)?;
        self.mixer.set_panel(panel)?;
        self.esp.set_panel(panel)?;
        self.sync_mixer_and_ring(panel);
        let filter_changed = panel.high_pass != self.panel.high_pass
            || panel.low_pass != self.panel.low_pass
            || (panel.volume - self.panel.volume).abs() > 1e-12;
        if filter_changed {
            let fp = self.filter_panel(panel);
            self.filters.set_panel_realtime(&fp)?;
            if let Some(f2) = self.filters_rev2.as_mut() {
                f2.set_panel_realtime(&fp)?;
            }
        }
        let kept_hold = self.panel.eg2.hold;
        self.panel = *panel;
        self.panel.eg2.hold = kept_hold;
        Ok(())
    }

    /// Last modulation/envelope controls applied to the filter + VCA path.
    pub fn controls_now(&self) -> rev1::Controls {
        self.last_controls
    }

    /// Last modulation generator outputs (`triangle`, `square`, `inverted`, `pulse`, in volts)
    /// produced by [`Voice::step`]. Hardware `LED1` is driven by `inverted` through `R152`.
    pub fn mg_output(&self) -> mg::Output {
        self.last_mg
    }

    /// Last External Signal Processor outputs (`amp_out`, `bpf_out`, `env_out`, `trig_out`,
    /// `cv_out`, `peak_led`, `trig_led`).
    pub fn esp_output(&self) -> EspOutput {
        self.last_esp
    }

    /// Builds a replacement REV 1 filter + VCA path off the audio thread at `panel` and `controls`.
    pub fn build_filters(
        cal: &Calibration,
        rate: f64,
        panel: &Panel,
        controls: rev1::Controls,
    ) -> Result<rev1::Path, String> {
        let mut p = rev1::Path::on(
            *cal,
            rev1::Read::SignalOut,
            rate,
            rev1::Rate::Hi,
            panel,
            controls,
            rev1::Options::DEFAULT,
        )?;
        p.enable_realtime_pots(panel)?;
        Ok(p)
    }

    /// Swaps in a filter + VCA path built off the audio thread, returning the previous path so the
    /// caller can drop it off the audio thread, and crossfading briefly to avoid any step click.
    pub fn swap_filters(
        &mut self,
        mut next: rev1::Path,
        panel: &Panel,
    ) -> Result<rev1::Path, String> {
        next.set_controls(self.last_controls)?;
        if self.cutoff_offset != 0.0 {
            next.set_panel_realtime(&self.filter_panel(panel))?;
        }
        let old = std::mem::replace(&mut self.filters, next);
        self.panel.high_pass = panel.high_pass;
        self.panel.low_pass = panel.low_pass;
        self.panel.volume = panel.volume;
        self.xfade_from = self.last_out;
        self.xfade_rem = 64;
        Ok(old)
    }

    /// Prepares EG2 HOLD tables off the audio thread for [`Voice::swap_eg2_hold`].
    pub fn prepare_eg2_hold(
        cal: &Calibration,
        panel: &Panel,
    ) -> Result<eg2_events::PreparedHold, String> {
        eg2_events::Envelope::prepare_hold(panel, &cal.trims, cal.build)
    }

    /// Swaps in EG2 HOLD tables prepared off the audio thread, returning the old tables to drop
    /// off the audio thread.
    pub fn swap_eg2_hold(
        &mut self,
        prepared: eg2_events::PreparedHold,
        hold: f64,
    ) -> Result<eg2_events::PreparedHold, String> {
        let old = self.eg2.swap_hold(prepared)?;
        self.panel.eg2.hold = hold;
        Ok(old)
    }

    /// Converts dial `marks` through this voice's calibration tapers and applies them.
    pub fn set_marks(&mut self, marks: &Panel) -> Result<(), String> {
        let panel = self.cal.panel(marks)?;
        self.set_panel(&panel)
    }

    /// Advances the entire voice by one host sample (allocates nothing); returns `SIGNAL OUT` (V).
    #[inline]
    pub fn step(&mut self) -> Result<f64, String> {
        self.step_with_ext(0.0)
    }

    /// Advances the entire voice by one host sample with an external audio input `ext_audio_v`
    /// (in volts, feeding `ESP SIGNAL IN` unless overridden by a patch cable). Allocates nothing.
    #[inline]
    pub fn step_with_ext(&mut self, ext_audio_v: f64) -> Result<f64, String> {
        self.tick_regate();
        let rev2_active = self.use_rev2 && self.filters_rev2.is_some();
        // Fast unpatched path: identical execution and CPU budget to REV 1/2 voice when no patch
        // cables, external audio, or ESP signal level are active.
        let esp_active = ext_audio_v.abs() > 1e-9
            || self.panel.esp_gain > 1e-6
            || self.is_in_plugged(InJack::EspIn);
        if self.patch.is_empty() && self.ext_in_mask == 0 && !esp_active && self.mod_wheel == 0.0 {
            let trig = self.trigger.tick(self.key_held);
            let prev_trig = self.last_trigger;
            self.last_trigger = trig;
            self.last_eg1_trigger = trig;

            let eg1_out = self.eg1.advance(prev_trig, trig, self.dt)?;
            let eg2_out = self.eg2.advance(prev_trig, trig, self.dt)?;
            let mg_out = self.mg.step();
            self.last_mg = mg_out;
            let (vcos, to_vcf) = self.pitch.tick_outputs_mod(mg_out.triangle, eg1_out.vco);

            let one = match self.panel.waveform_one {
                WaveformOne::Noise => self.noise.step()[0],
                WaveformOne::Pulse => vcos[0].pulse,
                WaveformOne::Saw => vcos[0].saw,
                WaveformOne::Triangle => vcos[0].triangle,
            };
            let two = match self.panel.waveform_two {
                WaveformTwo::Ring => {
                    let sh = self.pitch.shapers().ok_or("voice waveshapers missing")?;
                    self.ring.step(sh[0].crossings(), sh[1].crossings())
                }
                WaveformTwo::Pulse | WaveformTwo::Square => vcos[1].pulse,
                WaveformTwo::Saw => vcos[1].saw,
            };

            let mixed = self.mixer.step(one, two);
            let mixed = self.drive(mixed);
            let controls = rev1::Controls {
                eg2_vcf: -eg2_out.reverse,
                to_vcf,
                eg2_vca: eg2_out.vca,
            };
            self.last_controls = controls;
            let mut y = if self.use_rev2 {
                if let Some(f2) = self.filters_rev2.as_mut() {
                    f2.set_controls(controls)?;
                    f2.process(mixed)
                } else {
                    self.filters.set_controls(controls)?;
                    self.filters.process(mixed)
                }
            } else {
                self.filters.set_controls(controls)?;
                self.filters.process(mixed)
            };
            y = self.rev2_trim(y, rev2_active);
            if self.xfade_rem > 0 {
                let alpha = (64 - self.xfade_rem) as f64 / 64.0;
                y = self.xfade_from * (1.0 - alpha) + y * alpha;
                self.xfade_rem -= 1;
            }
            self.last_out = y;
            return Ok(y);
        }

        // --- Full patchbay + ESP + Sample&Hold + Modulation VCA + Wheel path ---
        // 1. Trigger resolution (keyboard + V-TRIG IN + S-TRIG IN + independent EG1 TRIG IN).
        let vtrig_high = self.read_in(InJack::VTrig).is_some_and(|v| v > 1.5);
        let strig_low = self.read_in(InJack::STrig).is_some_and(|v| v < 1.0);
        let main_gate = self.key_held || vtrig_high || strig_low;
        let trig = self.trigger.tick(main_gate);
        let prev_trig = self.last_trigger;
        self.last_trigger = trig;

        // EG1 trigger: normalled to main S-trigger, or overridden by `eg1_trig` jack.
        let eg1_trig = match self.read_in(InJack::Eg1Trig) {
            Some(v) => {
                // Accepts both V-trig (> +1.5 V) and S-trig (< 1.0 V from ESP/TRIG OUT).
                let is_strig_src = (self.ext_in_mask & (1u32 << (InJack::Eg1Trig as u8))) == 0
                    && matches!(
                        self.patch.source(InJack::Eg1Trig),
                        Some(OutJack::EspTrig | OutJack::TrigOut)
                    );
                let fired = if is_strig_src { v < 1.0 } else { v > 1.5 };
                if fired { 0.0 } else { 5.09 }
            }
            None => trig,
        };
        let prev_eg1_trig = self.last_eg1_trigger;
        self.last_eg1_trigger = eg1_trig;

        // 2. Step envelopes, MG, and noise (always stepped so White/Pink jacks are live).
        let eg1_out = self.eg1.advance(prev_eg1_trig, eg1_trig, self.dt)?;
        let eg2_out = self.eg2.advance(prev_trig, trig, self.dt)?;
        let mg_out = self.mg.step();
        self.last_mg = mg_out;
        let noise_out = self.noise.step();

        // Publish primary modulation/source outputs onto JackBus.
        self.jacks.set(OutJack::MgTri, mg_out.triangle);
        self.jacks.set(OutJack::MgSq, mg_out.pulse);
        self.jacks.set(OutJack::Eg1Out, eg1_out.j12);
        self.jacks.set(OutJack::Eg1Rev, eg1_out.reverse);
        self.jacks.set(OutJack::Eg2Out, eg2_out.vca);
        self.jacks.set(OutJack::Eg2Rev, -eg2_out.reverse);
        self.jacks.set(OutJack::TrigOut, trig);
        self.jacks.set(OutJack::White, noise_out[0]);
        self.jacks.set(OutJack::Pink, noise_out[1]);
        self.jacks
            .set(OutJack::TrigSwOut, if self.trig_sw_held { 5.0 } else { 0.0 });
        self.jacks.set(OutJack::Wheel, self.wheel.output().0);

        // 3. Step ESP (External Signal Processor).
        let esp_in = self.read_in_or(InJack::EspIn, ext_audio_v);
        let esp_out = self.esp.step(esp_in);
        self.last_esp = esp_out;
        self.jacks.set(OutJack::EspAmp, esp_out.amp_out);
        self.jacks.set(OutJack::EspBpf, esp_out.bpf_out);
        self.jacks.set(OutJack::EspCvOut, esp_out.cv_out);
        self.jacks.set(OutJack::EspEnv, esp_out.env_out);
        self.jacks.set(OutJack::EspTrig, esp_out.trig_out);

        // 4. Step Sample & Hold and optical Modulation VCA.
        let sh_in = self.read_in_or(InJack::ShIn, noise_out[1]);
        let sh_clk = self.read_in_or(InJack::ShClock, mg_out.pulse);
        let sh_v = self.sh.step(sh_in, sh_clk);
        self.jacks.set(OutJack::ShOut, sh_v);

        let vca_in = self.read_in_or(InJack::VcaIn, 0.0);
        let vca_cv = self.read_in_or(InJack::VcaCv, eg1_out.mvca);
        let mvca_v = self.mvca.step(vca_in, vca_cv);
        self.jacks.set(OutJack::VcaOut, mvca_v);

        // 5. Pitch CV overrides (`hzv_in` or K-2 MK II `voct_in`) and `PWM IN`.
        if let Some(hzv) = self.read_in(InJack::HzvIn) {
            self.pitch.set_cv_override(Some(hzv));
        } else if let Some(voct) = self.read_in(InJack::VOctIn) {
            // 1 V/Oct -> Hz/V (0 V = C2 ~ 1.0 V Hz/V, +1 V = +1 octave).
            let hzv = libm::exp2(voct.clamp(-3.0, 4.0));
            self.pitch.set_cv_override(Some(hzv));
        } else {
            self.pitch.set_cv_override(None);
        }
        if let Some(pwm_v) = self.read_in(InJack::PwmIn) {
            let eff_pw = (self.panel.pulse_width + pwm_v / 10.0).clamp(0.0, 1.0);
            let _ = self.pitch.set_pw_effective(eff_pw);
            self.last_pw_patched = true;
        } else if self.last_pw_patched {
            let _ = self.pitch.set_pw_effective(self.panel.pulse_width);
            self.last_pw_patched = false;
        }

        // 6. Break-normal `TOTAL` (T.EXT) and `FREQ` (EG1/EXT) into PitchPath + VCOs.
        let total_in = if self.is_in_plugged(InJack::Total) {
            self.read_in_or(InJack::Total, mg_out.triangle)
        } else {
            // MIDI Mod Wheel gently offsets T.EXT when Total is unplugged & mod wheel > 0.
            mg_out.triangle + self.mod_wheel * 4.0
        };
        let freq_in = self.read_in_or(InJack::Freq, eg1_out.vco);
        let (vcos, to_vcf) = self.pitch.tick_outputs_mod(total_in, freq_in);
        self.jacks.set(OutJack::KbdCv, self.pitch.cv_now());

        // 7. Mixer + `EXT SIGNAL IN` audio injection (including feedback-safe `sig_out -> ext_in`).
        let one = match self.panel.waveform_one {
            WaveformOne::Noise => noise_out[0],
            WaveformOne::Pulse => vcos[0].pulse,
            WaveformOne::Saw => vcos[0].saw,
            WaveformOne::Triangle => vcos[0].triangle,
        };
        let two = match self.panel.waveform_two {
            WaveformTwo::Ring => {
                let sh = self.pitch.shapers().ok_or("voice waveshapers missing")?;
                self.ring.step(sh[0].crossings(), sh[1].crossings())
            }
            WaveformTwo::Pulse | WaveformTwo::Square => vcos[1].pulse,
            WaveformTwo::Saw => vcos[1].saw,
        };
        let mut mixed = self.mixer.step(one, two);
        if let Some(ext_v) = self.read_in(InJack::ExtIn) {
            // Soft-clamped external injection scaled to mixer bus impedance (~0.35x).
            mixed += (ext_v * 0.35).clamp(-5.0, 5.0);
        }
        let mixed = self.drive(mixed);

        // 8. Independent HPF / LPF EG CV break jacks (`hp_cv`, `lp_cv`) and `INITIAL GAIN` OR-diode.
        let default_eg2_vcf = -eg2_out.reverse;
        let hp_eg = self.read_in_or(InJack::HpCv, default_eg2_vcf);
        let lp_eg = self.read_in_or(InJack::LpCv, default_eg2_vcf);
        let init_gain_v = self.read_in_or(InJack::InitGain, 0.0);
        let vca_ctrl = eg2_out.vca.max(init_gain_v.max(0.0));

        let controls = rev1::Controls {
            eg2_vcf: lp_eg,
            to_vcf,
            eg2_vca: vca_ctrl,
        };
        self.last_controls = controls;

        let mut y = if self.use_rev2 {
            if let Some(f2) = self.filters_rev2.as_mut() {
                f2.set_controls_split(hp_eg, lp_eg, to_vcf, vca_ctrl)?;
                f2.process(mixed)
            } else {
                self.filters.set_controls_split(hp_eg, lp_eg, to_vcf, vca_ctrl)?;
                self.filters.process(mixed)
            }
        } else {
            self.filters.set_controls_split(hp_eg, lp_eg, to_vcf, vca_ctrl)?;
            self.filters.process(mixed)
        };
        y = self.rev2_trim(y, rev2_active);
        if self.xfade_rem > 0 {
            let alpha = (64 - self.xfade_rem) as f64 / 64.0;
            y = self.xfade_from * (1.0 - alpha) + y * alpha;
            self.xfade_rem -= 1;
        }
        self.last_out = y;
        self.jacks.set(OutJack::SigOut, y);
        self.jacks.set(OutJack::Phones, y);
        Ok(y)
    }

    /// Fills `out` with `SIGNAL OUT` samples in volts (allocates nothing).
    pub fn process_block(&mut self, out: &mut [f64]) -> Result<(), String> {
        for s in out.iter_mut() {
            *s = self.step()?;
        }
        Ok(())
    }

    /// Sample rate, Hz.
    pub fn rate(&self) -> f64 {
        self.rate
    }

    /// Circuit calibration.
    pub fn calibration(&self) -> Calibration {
        self.cal
    }

    /// Active electrical panel.
    pub fn panel(&self) -> &Panel {
        &self.panel
    }

    /// Filter path group latency in host samples.
    pub fn latency(&self) -> f64 {
        if self.use_rev2
            && let Some(f2) = self.filters_rev2.as_ref()
        {
            return f2.latency();
        }
        self.filters.latency()
    }

    /// Solver and event counters across every sub-block.
    pub fn counters(&self) -> Counters {
        let shapers_newton_caps = self
            .pitch
            .shapers()
            .map_or([0, 0], |sh| [sh[0].newton_caps, sh[1].newton_caps]);
        Counters {
            rev1: self.filters.total(),
            rev2: self
                .filters_rev2
                .as_ref()
                .map_or(rev1::Counters::default(), |f2| f2.total()),
            eg1: self.eg1.counters,
            eg2_events: self.eg2.counters,
            eg2_timing: self.eg2.contour_counters(),
            shapers_newton_caps,
            ring_dropped: self.ring.dropped,
            filter_rate_switches: self.filters.switches(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn playable_panel() -> Panel {
        let mut p = Panel::default();
        p.high_pass.cutoff = 0.0;
        p.low_pass.cutoff = 1.0;
        p.eg2.sustain = 1.0;
        p.eg2.release = 0.02;
        p.volume = 0.5;
        p
    }

    #[test]
    fn voice_plays_note_stays_quiet_at_idle_and_has_zero_caps() {
        let cal = Calibration::REFERENCE_2026_11_23;
        let panel = playable_panel();
        let mut v = Voice::new(&panel, &cal, 48_000.0).unwrap();
        // Idle voice: quiet and finite.
        let mut idle = vec![0.0; 512];
        v.process_block(&mut idle).unwrap();
        let idle_rms = (idle.iter().map(|x| x * x).sum::<f64>() / idle.len() as f64).sqrt();
        assert!(idle.iter().all(|x| x.is_finite()));
        assert!(idle_rms < 0.02, "idle rms too high: {idle_rms} V");

        // Trigger A4 (MIDI 69) and verify substantial finite audio.
        v.note_on(69);
        let mut active = vec![0.0; 4800];
        v.process_block(&mut active).unwrap();
        let peak = active.iter().fold(0.0_f64, |m, &x| m.max(x.abs()));
        assert!(active.iter().all(|x| x.is_finite()));
        assert!(peak > 0.1, "active note peak too small: {peak} V");

        // Release (tau ~ 94 ms at release=0.02) and verify amplitude decays over 350 ms.
        v.note_off();
        let mut tail = vec![0.0; 16_800];
        v.process_block(&mut tail).unwrap();
        let end_rms = (tail[16_000..].iter().map(|x| x * x).sum::<f64>() / 800.0).sqrt();
        assert!(
            end_rms < peak * 0.15,
            "release did not decay: end_rms={end_rms}, peak={peak}"
        );

        assert_eq!(v.counters().total_caps(), 0, "caps: {:?}", v.counters());
    }

    #[test]
    fn voice_handles_noise_ring_and_live_panel_changes() {
        let cal = Calibration::REFERENCE_2026_11_23;
        let mut panel = playable_panel();
        let mut v = Voice::new(&panel, &cal, 48_000.0).unwrap();
        v.note_on(60);
        let mut buf = vec![0.0; 2400];
        v.process_block(&mut buf).unwrap();

        // Switch live to Noise + Ring + modulation + resonant LP.
        panel.waveform_one = WaveformOne::Noise;
        panel.waveform_two = WaveformTwo::Ring;
        panel.pitch_mg_depth = 0.4;
        panel.pitch_eg_depth = 0.4;
        panel.low_pass.cutoff = 0.65;
        panel.low_pass.peak = 0.6;
        panel.low_pass.eg_depth = 0.5;
        panel.low_pass.modulation_depth = 0.3;
        panel.eg1.attack = 0.05;
        panel.eg1.release = 0.05;
        panel.range_one = 1;
        panel.range_two = 2;
        v.set_panel(&panel).unwrap();
        v.process_block(&mut buf).unwrap();
        assert!(buf.iter().all(|x| x.is_finite()));
        let peak = buf.iter().fold(0.0_f64, |m, &x| m.max(x.abs()));
        assert!(peak > 0.05, "noise+ring peak too small: {peak} V");
        assert_eq!(v.counters().total_caps(), 0);
    }

    #[test]
    fn voice_realtime_filter_sweep_and_mg_output() {
        let cal = Calibration::REFERENCE_2026_11_23;
        let mut panel = playable_panel();
        panel.mg_rate = 0.7;
        panel.low_pass.cutoff = 0.9;
        panel.low_pass.peak = 0.3;
        panel.volume = 0.7;
        let mut v = Voice::new(&panel, &cal, 48_000.0).unwrap();
        v.note_on(60);

        let mut min_mg_inv = f64::INFINITY;
        let mut max_mg_inv = f64::NEG_INFINITY;
        let mut open_rms_sq = 0.0;
        let mut closed_rms_sq = 0.0;
        for i in 0..4800 {
            let y = v.step().unwrap();
            assert!(y.is_finite());
            let inv = v.mg_output().inverted;
            min_mg_inv = min_mg_inv.min(inv);
            max_mg_inv = max_mg_inv.max(inv);
            if i >= 1200 {
                open_rms_sq += y * y;
            }
        }
        for step in 0..100 {
            let f = step as f64 / 99.0;
            panel.low_pass.cutoff = 0.9 * (1.0 - f) + 0.1 * f;
            panel.low_pass.peak = 0.3 + 0.5 * f;
            panel.volume = 0.7 - 0.1 * f;
            v.set_panel_realtime(&panel).unwrap();
            for _ in 0..32 {
                let y = v.step().unwrap();
                assert!(y.is_finite());
            }
        }
        panel.low_pass.cutoff = 0.1;
        panel.low_pass.peak = 0.8;
        panel.volume = 0.7;
        v.set_panel_realtime(&panel).unwrap();
        for _ in 0..3600 {
            let y = v.step().unwrap();
            assert!(y.is_finite());
            closed_rms_sq += y * y;
        }
        let open_rms = (open_rms_sq / 3600.0).sqrt();
        let closed_rms = (closed_rms_sq / 3600.0).sqrt();
        assert!(
            closed_rms < open_rms * 0.5,
            "LP realtime sweep did not attenuate: open={open_rms} closed={closed_rms}"
        );
        assert!(
            max_mg_inv - min_mg_inv > 10.0,
            "MG inverted output did not swing: min={min_mg_inv} max={max_mg_inv}"
        );
        assert_eq!(v.counters().total_caps(), 0);
    }

    #[test]
    fn voice_rev2_hotswap_sync_fm_patchbay_and_esp_zero_caps() {
        let cal = Calibration::REFERENCE_2026_11_23;
        let mut panel = playable_panel();
        panel.low_pass.cutoff = 0.7;
        panel.low_pass.peak = 0.6;
        panel.low_pass.eg_depth = 0.5;
        panel.mg_rate = 0.6;
        panel.esp_gain = 0.6;
        panel.esp_low_cut = 0.1;
        panel.esp_high_cut = 0.8;
        panel.esp_threshold = 0.3;
        panel.esp_cv_adjust = 0.6;
        let mut v = Voice::new(&panel, &cal, 48_000.0).unwrap();
        v.enable_rev2().unwrap();
        v.note_on(57);

        // 1. Live hot-swap REV 1 -> REV 2 + K-2 MK II SYNC + FM + Pitch Bend.
        v.set_switches(true, true, true);
        v.set_midi_controllers(1.5, 0.3);
        let mut rev2_peak = 0.0_f64;
        for _ in 0..2400 {
            let y = v.step().unwrap();
            assert!(y.is_finite());
            rev2_peak = rev2_peak.max(y.abs());
        }
        assert!(rev2_peak > 0.05, "REV 2 peak too low: {rev2_peak}");

        // 2. Patchbay: S&H random filter + PWM IN + Feedback overdrive (`sig_out -> ext_in`) + ESP sidechain.
        let mut patch = PatchMatrix::new();
        assert!(patch.connect_ids("mg_tri", "pwm_in"));
        assert!(patch.connect_ids("pink", "sh_in"));
        assert!(patch.connect_ids("mg_sq", "sh_clock"));
        assert!(patch.connect_ids("sh_out", "lp_cv"));
        assert!(patch.connect_ids("sig_out", "ext_in"));
        assert!(patch.connect_ids("eg1_out", "vca_cv"));
        assert!(patch.connect_ids("mg_tri", "vca_in"));
        assert!(patch.connect_ids("vca_out", "freq"));
        v.set_patch(patch);

        let mut patched_peak = 0.0_f64;
        let mut esp_env_max = 0.0_f64;
        for i in 0..4800 {
            let t = i as f64 / 48_000.0;
            let ext_in = 0.4 * (std::f64::consts::TAU * 220.0 * t).sin();
            let y = v.step_with_ext(ext_in).unwrap();
            assert!(y.is_finite(), "non-finite patched sample at {i}");
            patched_peak = patched_peak.max(y.abs());
            esp_env_max = esp_env_max.max(v.esp_output().env_out);
        }
        assert!(patched_peak > 0.05, "patched peak too low: {patched_peak}");
        assert!(esp_env_max > 0.2, "ESP envelope did not respond: {esp_env_max}");

        // 3. Hot-swap back to REV 1 cleanly.
        v.set_switches(false, false, false);
        for _ in 0..1200 {
            let y = v.step().unwrap();
            assert!(y.is_finite());
        }
        assert_eq!(v.counters().total_caps(), 0, "caps: {:?}", v.counters());
    }

    // --- Polyphony preparation ------------------------------------------------------------------

    /// This thread's heap allocations (the lib test binary's counting allocator; test-only, as in
    /// `tests/hi_aux.rs`).
    #[allow(unsafe_code)]
    mod audit {
        use std::alloc::{GlobalAlloc, Layout, System};
        use std::cell::Cell;
        thread_local! {
            static COUNT: Cell<u64> = const { Cell::new(0) };
        }
        pub struct Allocator;
        unsafe impl GlobalAlloc for Allocator {
            unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
                let _ = COUNT.try_with(|c| c.set(c.get() + 1));
                unsafe { System.alloc(layout) }
            }
            unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
                unsafe { System.dealloc(ptr, layout) }
            }
            unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
                let _ = COUNT.try_with(|c| c.set(c.get() + 1));
                unsafe { System.realloc(ptr, layout, size) }
            }
        }
        pub fn count() -> u64 {
            COUNT.with(|c| c.get())
        }
    }
    #[global_allocator]
    static ALLOCATOR: audit::Allocator = audit::Allocator;

    const RATE: f64 = 48_000.0;

    /// One sawtooth (VCO 1, 16'), open-ish resonant LPF, HPF open, EG2 sustain 1.
    fn saw_panel(cutoff: f64, peak: f64) -> Panel {
        let mut p = playable_panel();
        p.waveform_one = WaveformOne::Saw;
        p.mixer_one = 1.0;
        p.mixer_two = 0.0;
        p.low_pass.cutoff = cutoff;
        p.low_pass.peak = peak;
        p.volume = 0.7;
        p.esp_gain = 0.0;
        p
    }

    fn rms(x: &[f64]) -> f64 {
        let m = x.iter().sum::<f64>() / x.len() as f64;
        (x.iter().map(|v| (v - m) * (v - m)).sum::<f64>() / x.len() as f64).sqrt()
    }

    /// Steady-state RMS of `note` on `panel` (0.25 s settle, 0.25 s measured) and the caps.
    fn steady(panel: &Panel, note: u8, rev2: bool, level_match: bool) -> (f64, u64) {
        let cal = Calibration::REFERENCE_2026_11_23;
        let mut v = Voice::new(panel, &cal, RATE).unwrap();
        if rev2 {
            v.enable_rev2().unwrap();
            v.set_filter_type(true);
        }
        v.set_rev2_level_match(level_match);
        v.note_on(note);
        let mut buf = vec![0.0; 12_000];
        v.process_block(&mut buf).unwrap();
        v.process_block(&mut buf).unwrap();
        assert!(buf.iter().all(|x| x.is_finite()));
        (rms(&buf), v.counters().total_caps())
    }

    /// Rising zero crossings per second of the mean-removed signal (with hysteresis).
    fn freq(x: &[f64]) -> f64 {
        let m = x.iter().sum::<f64>() / x.len() as f64;
        let h = 0.2 * rms(x);
        let (mut armed, mut first, mut last, mut n) = (false, None, 0usize, 0usize);
        for (i, &v) in x.iter().enumerate() {
            let v = v - m;
            if v < -h {
                armed = true;
            } else if armed && v > 0.0 {
                armed = false;
                if first.is_none() {
                    first = Some(i);
                } else {
                    n += 1;
                }
                last = i;
            }
        }
        n as f64 * RATE / (last - first.unwrap()) as f64
    }

    #[test]
    fn voice_clone_is_fast_and_independent() {
        let cal = Calibration::REFERENCE_2026_11_23;
        let mut panel = saw_panel(0.75, 0.35);
        panel.waveform_two = WaveformTwo::Ring;
        panel.mixer_two = 0.6;
        let mut v = Voice::new(&panel, &cal, RATE).unwrap();
        v.enable_rev2().unwrap();
        v.set_switches(false, false, true);
        v.note_on(60);
        let mut buf = vec![0.0; 2400];
        v.process_block(&mut buf).unwrap();

        // Fastest of a few clones (the first also warms the allocator).
        let mut best = f64::INFINITY;
        let mut clones = Vec::new();
        for _ in 0..8 {
            let t = std::time::Instant::now();
            let c = v.clone();
            best = best.min(t.elapsed().as_secs_f64());
            clones.push(c);
        }
        println!("Voice::clone (REV 1 + REV 2 built): {:.1} us", best * 1e6);
        let limit = if cfg!(debug_assertions) { 50e-3 } else { 2e-3 };
        assert!(best < limit, "clone took {:.3} ms", best * 1e3);

        // Drive one clone somewhere else entirely; the original and an untouched clone must stay
        // sample-for-sample identical.
        let mut a = clones.pop().unwrap();
        let mut b = clones.pop().unwrap();
        a.note_off();
        a.note_on(72);
        a.set_drive_db(18.0);
        a.reseed_noise(7);
        a.set_voice_detune_cents(-35.0);
        a.set_voice_cutoff_offset(-0.05).unwrap();
        a.set_switches(true, true, false);
        let mut pa = panel;
        pa.low_pass.cutoff = 0.4;
        a.set_panel_realtime(&pa).unwrap();
        let mut differ = 0usize;
        for _ in 0..4800 {
            let ya = a.step().unwrap();
            let yv = v.step().unwrap();
            let yb = b.step().unwrap();
            assert_eq!(yv.to_bits(), yb.to_bits(), "clone aliases the original");
            if ya.to_bits() != yv.to_bits() {
                differ += 1;
            }
        }
        assert!(differ > 4000, "mutated clone did not diverge: {differ}");
        assert_eq!(v.panel().low_pass.cutoff, panel.low_pass.cutoff);
        assert_eq!(v.voice_cutoff_offset(), 0.0);
        assert_eq!(v.counters().total_caps(), 0);
        assert_eq!(a.counters().total_caps(), 0);
    }

    #[test]
    fn rev2_level_match_gain_matches_rev1_rms() {
        let mut ratios = Vec::new();
        let mut worst = 0.0_f64;
        for (cutoff, peak) in [(0.7, 0.2), (0.78, 0.3), (0.85, 0.45)] {
            let panel = saw_panel(cutoff, peak);
            for note in [48u8, 60, 69] {
                let (r1, c1) = steady(&panel, note, false, false);
                let (r2, c2) = steady(&panel, note, true, false);
                let (r2m, c3) = steady(&panel, note, true, true);
                assert_eq!(c1 + c2 + c3, 0, "caps at note {note}");
                let raw_db = 20.0 * (r2 / r1).log10();
                let matched_db = 20.0 * (r2m / r1).log10();
                println!(
                    "cutoff {cutoff:.2} peak {peak:.2} note {note}: REV1 {r1:.5} V, REV2 {r2:.5} V \
                     (REV1/REV2 {:.5}, raw {raw_db:+.3} dB), matched {r2m:.5} V ({matched_db:+.3} dB)",
                    r1 / r2
                );
                ratios.push(r1 / r2);
                worst = worst.max(matched_db.abs());
            }
        }
        let geo = (ratios.iter().map(|r| r.ln()).sum::<f64>() / ratios.len() as f64).exp();
        println!(
            "geometric-mean REV1/REV2 RMS ratio {geo:.6} ({:+.3} dB); REV2_LEVEL_MATCH_GAIN {REV2_LEVEL_MATCH_GAIN}; \
             worst matched error {worst:.3} dB",
            20.0 * geo.log10()
        );
        assert!(worst <= 0.8, "REV 2 matched level off by up to {worst:.3} dB");
    }

    #[test]
    fn rev2_level_match_is_smooth_across_hotswap() {
        let cal = Calibration::REFERENCE_2026_11_23;
        let panel = saw_panel(0.78, 0.3);
        let max_jump = |x: &[f64]| x.windows(2).fold(0.0_f64, |m, w| m.max((w[1] - w[0]).abs()));
        // Each revision's own largest sample-to-sample move (the saw's reset), steady state.
        let mut steady_jump = [0.0; 2];
        for (k, rev2) in [false, true].into_iter().enumerate() {
            let mut r = Voice::new(&panel, &cal, RATE).unwrap();
            r.enable_rev2().unwrap();
            r.set_filter_type(rev2);
            r.set_rev2_level_match(true);
            r.note_on(60);
            let mut buf = vec![0.0; 9600];
            r.process_block(&mut buf).unwrap();
            r.process_block(&mut buf).unwrap();
            steady_jump[k] = max_jump(&buf);
        }
        let bound = steady_jump[0].max(steady_jump[1]) * 1.25 + 1e-3;

        let mut v = Voice::new(&panel, &cal, RATE).unwrap();
        v.enable_rev2().unwrap();
        v.set_rev2_level_match(true);
        v.note_on(60);
        let mut buf = vec![0.0; 9600];
        v.process_block(&mut buf).unwrap();
        // REV 1 -> REV 2 (trim already settled) and back: no step beyond either revision's own.
        let mut worst = 0.0_f64;
        for rev2 in [true, false] {
            let mut prev = v.last_out;
            v.set_filter_type(rev2);
            for _ in 0..4800 {
                let y = v.step().unwrap();
                worst = worst.max((y - prev).abs());
                prev = y;
            }
        }
        println!(
            "hot-swap worst step {worst:.4} V (steady REV 1 {:.4} V, REV 2 matched {:.4} V)",
            steady_jump[0], steady_jump[1]
        );
        assert!(worst <= bound, "REV 1 <-> REV 2 click: {worst} > {bound}");

        // Toggling the trim on REV 2 ramps it (one-pole, ~5 ms), never steps it.
        v.set_filter_type(true);
        v.process_block(&mut buf[..4800]).unwrap();
        assert_eq!(v.rev2_trim, REV2_LEVEL_MATCH_GAIN);
        v.set_rev2_level_match(false);
        let mut prev = v.rev2_trim;
        let max_step = (1.0 - REV2_LEVEL_MATCH_GAIN) * v.smooth_coef * (1.0 + 1e-9);
        for _ in 0..4800 {
            assert!(v.step().unwrap().is_finite());
            assert!(v.rev2_trim >= prev && v.rev2_trim - prev <= max_step);
            prev = v.rev2_trim;
        }
        assert_eq!(v.rev2_trim, 1.0, "trim did not settle within 100 ms");
        assert_eq!(v.counters().total_caps(), 0);
    }

    #[test]
    fn drive_saturates_filters_cleanly_without_allocating() {
        let cal = Calibration::REFERENCE_2026_11_23;
        let panel = saw_panel(0.75, 0.4);
        let run = |db: f64, rev2: bool| -> (Vec<f64>, u64, u64) {
            let mut v = Voice::new(&panel, &cal, RATE).unwrap();
            if rev2 {
                v.enable_rev2().unwrap();
                v.set_filter_type(true);
            }
            v.note_on(48);
            let mut buf = vec![0.0; 12_000];
            let before = audit::count();
            v.set_drive_db(db);
            v.process_block(&mut buf).unwrap();
            v.process_block(&mut buf).unwrap();
            let allocs = audit::count() - before;
            assert!(buf.iter().all(|x| x.is_finite()));
            (buf, v.counters().total_caps(), allocs)
        };
        for rev2 in [false, true] {
            let (y0, c0, a0) = run(0.0, rev2);
            let (y12, c12, a12) = run(12.0, rev2);
            let (y24, c24, a24) = run(24.0, rev2);
            assert_eq!(c0 + c12 + c24, 0, "caps (rev2 {rev2})");
            assert_eq!(a0 + a12 + a24, 0, "allocations (rev2 {rev2})");
            let (r0, r12, r24) = (rms(&y0), rms(&y12), rms(&y24));
            // A linear path would give exactly 10^(12/20) = 3.981x; a nonlinear one compresses,
            // and its normalized waveform departs from the undriven one.
            let gain12 = r12 / r0;
            let shape = |y: &[f64], r: f64| -> f64 {
                let d: Vec<f64> = y.iter().zip(&y0).map(|(a, b)| a / r - b / r0).collect();
                rms(&d)
            };
            let (dev12, dev24) = (shape(&y12, r12), shape(&y24, r24));
            println!(
                "rev2 {rev2}: rms 0 dB {r0:.4} V, 12 dB {r12:.4} V (x{gain12:.3}), 24 dB {r24:.4} V \
                 (x{:.3}); normalized waveform deviation 12 dB {dev12:.4}, 24 dB {dev24:.4}",
                r24 / r0
            );
            assert!(gain12 > 1.2, "drive did not raise the level: x{gain12}");
            assert!(gain12 < 3.9, "drive did not saturate (linear x{gain12})");
            assert!(dev12 > 0.02, "drive did not change the waveform: {dev12}");
            assert!(dev24 > dev12, "24 dB not harder than 12 dB: {dev24} vs {dev12}");
        }
        // 0 dB is the raw path, bit for bit.
        let (y0, _, _) = run(0.0, false);
        let mut v = Voice::new(&panel, &cal, RATE).unwrap();
        v.note_on(48);
        let mut buf = vec![0.0; 12_000];
        v.process_block(&mut buf).unwrap();
        v.process_block(&mut buf).unwrap();
        assert!(buf.iter().zip(&y0).all(|(a, b)| a.to_bits() == b.to_bits()));
    }

    #[test]
    fn detune_reseed_and_audibility() {
        let cal = Calibration::REFERENCE_2026_11_23;
        let mut panel = saw_panel(0.9, 0.0);
        panel.esp_gain = 0.0;
        let tone = |note: u8, cents: f64, bend: f64| -> f64 {
            let mut v = Voice::new(&panel, &cal, RATE).unwrap();
            v.set_midi_controllers(bend, 0.0);
            v.set_voice_detune_cents(cents);
            v.hold_midi_at(note);
            v.note_on(note);
            let mut buf = vec![0.0; 48_000];
            v.process_block(&mut buf).unwrap();
            assert_eq!(v.counters().total_caps(), 0);
            freq(&buf[4800..])
        };
        let f60 = tone(60, 0.0, 0.0);
        let f61 = tone(61, 0.0, 0.0);
        let f60_up = tone(60, 100.0, 0.0);
        let f60_down = tone(60, -50.0, 0.0);
        let f60_bend = tone(60, 25.0, 0.75);
        let cents = |a: f64, b: f64| 1200.0 * (a / b).log2();
        println!(
            "f60 {f60:.3} Hz, f61 {f61:.3} Hz, +100c {f60_up:.3} Hz ({:+.2} c), -50c {f60_down:.3} \
             Hz ({:+.2} c), +25c & +0.75 st {f60_bend:.3} Hz ({:+.2} c)",
            cents(f60_up, f60),
            cents(f60_down, f60),
            cents(f60_bend, f60)
        );
        assert!((cents(f60_up, f60) - 100.0).abs() < 2.0);
        assert!((cents(f60_down, f60) + 50.0).abs() < 2.0);
        assert!((cents(f60_bend, f60) - 100.0).abs() < 2.0);
        assert!(cents(f60_up, f61).abs() < 5.0, "+100 c vs note 61");

        // Detune 0 is the raw path, bit for bit.
        let mut a = Voice::new(&panel, &cal, RATE).unwrap();
        let mut b = a.clone();
        b.set_voice_detune_cents(0.0);
        b.set_drive_db(0.0);
        b.set_voice_cutoff_offset(0.0).unwrap();
        a.note_on(57);
        b.note_on(57);
        for _ in 0..4800 {
            assert_eq!(a.step().unwrap().to_bits(), b.step().unwrap().to_bits());
        }

        // Reseeded noise decorrelates cloned voices; unreseeded clones are identical.
        let mut np = panel;
        np.waveform_one = WaveformOne::Noise;
        let mut n0 = Voice::new(&np, &cal, RATE).unwrap();
        n0.note_on(60);
        let mut n1 = n0.clone();
        let mut n2 = n0.clone();
        n1.reseed_noise(1);
        n2.reseed_noise(2);
        let (mut x0, mut x1, mut x2) = (vec![0.0; 24_000], vec![0.0; 24_000], vec![0.0; 24_000]);
        let mut n3 = n0.clone();
        let mut x3 = vec![0.0; 24_000];
        n0.process_block(&mut x0).unwrap();
        n1.process_block(&mut x1).unwrap();
        n2.process_block(&mut x2).unwrap();
        n3.process_block(&mut x3).unwrap();
        assert!(x0.iter().zip(&x3).all(|(a, b)| a.to_bits() == b.to_bits()));
        let corr = |a: &[f64], b: &[f64]| -> f64 {
            let (a, b) = (&a[4800..], &b[4800..]);
            let ma = a.iter().sum::<f64>() / a.len() as f64;
            let mb = b.iter().sum::<f64>() / b.len() as f64;
            let ab: f64 = a.iter().zip(b).map(|(x, y)| (x - ma) * (y - mb)).sum();
            let aa: f64 = a.iter().map(|x| (x - ma) * (x - ma)).sum();
            let bb: f64 = b.iter().map(|y| (y - mb) * (y - mb)).sum();
            ab / (aa * bb).sqrt()
        };
        let (c01, c12) = (corr(&x0, &x1), corr(&x1, &x2));
        println!("noise correlation: seed default vs 1 {c01:.4}, 1 vs 2 {c12:.4}");
        assert!(c01.abs() < 0.2 && c12.abs() < 0.2);
        assert!((rms(&x1[4800..]) / rms(&x0[4800..]) - 1.0).abs() < 0.1);

        // Audibility: on during the note, off once the release has settled.
        let mut v = Voice::new(&panel, &cal, RATE).unwrap();
        let mut buf = vec![0.0; 4800];
        v.process_block(&mut buf).unwrap();
        println!(
            "idle: eg2_vca {:.3e} V, out {:.3e} V, audible {}",
            v.eg2_vca_now(),
            v.last_out,
            v.is_audible()
        );
        v.note_on(60);
        v.process_block(&mut buf).unwrap();
        assert!(v.is_audible());
        assert!(v.eg2_vca_now() > 1.0);
        v.note_off();
        let mut settled_at = None;
        for i in 0..(3.0 * RATE) as usize {
            v.step().unwrap();
            if !v.is_audible() {
                settled_at = Some(i);
                break;
            }
        }
        let at = settled_at.expect("voice never became inaudible after release");
        println!(
            "inaudible {:.1} ms after note_off (eg2_vca {:.3e} V, out {:.3e} V)",
            at as f64 / RATE * 1e3,
            v.eg2_vca_now(),
            v.last_out
        );
        assert!(at > 100, "went silent too early: {at}");
    }

    #[test]
    fn cutoff_offset_moves_both_revisions_without_allocating() {
        let cal = Calibration::REFERENCE_2026_11_23;
        let panel = saw_panel(0.45, 0.2);
        // Brightness: RMS of the first difference (weights the upper harmonics the LPF trims).
        let bright = |x: &[f64]| -> f64 {
            let d: Vec<f64> = x.windows(2).map(|w| w[1] - w[0]).collect();
            rms(&d)
        };
        for rev2 in [false, true] {
            let level = |off: f64| -> f64 {
                let mut v = Voice::new(&panel, &cal, RATE).unwrap();
                if rev2 {
                    v.enable_rev2().unwrap();
                    v.set_filter_type(true);
                }
                v.note_on(48);
                let mut buf = vec![0.0; 12_000];
                let a0 = audit::count();
                v.set_voice_cutoff_offset(off).unwrap();
                let a1 = audit::count();
                // Survives later realtime panel updates.
                let mut p = panel;
                p.volume = 0.69;
                v.set_panel_realtime(&p).unwrap();
                let a2 = audit::count();
                v.process_block(&mut buf).unwrap();
                v.process_block(&mut buf).unwrap();
                let a3 = audit::count();
                assert_eq!(
                    (a1 - a0, a2 - a1, a3 - a2),
                    (0, 0, 0),
                    "allocations (offset, set_panel_realtime, steps) rev2 {rev2} off {off}"
                );
                assert_eq!(v.counters().total_caps(), 0);
                assert_eq!(v.voice_cutoff_offset(), off.clamp(-0.08, 0.08));
                bright(&buf)
            };
            let (lo, mid, hi) = (level(-0.2), level(0.0), level(0.08));
            println!(
                "rev2 {rev2}: brightness at cutoff offset -0.08 {lo:.5} V, 0 {mid:.5} V, +0.08 {hi:.5} V"
            );
            assert!(lo < mid && mid < hi, "offset did not move the cutoff");
        }
    }

    #[test]
    fn reset_for_note_retriggers_envelopes() {
        let cal = Calibration::REFERENCE_2026_11_23;
        let mut panel = saw_panel(0.8, 0.2);
        panel.eg2.attack = 0.0;
        panel.eg2.sustain = 0.3;
        panel.eg2.decay = 0.3;
        let mut v = Voice::new(&panel, &cal, RATE).unwrap();
        v.note_on(60);
        let mut buf = vec![0.0; 48_000];
        v.process_block(&mut buf).unwrap();
        let sustained = v.eg2_vca_now();
        let held_trig = v.last_trigger;

        // Legato: no retrigger, EG2 stays at sustain.
        let mut legato = v.clone();
        legato.reset_for_note(false);
        legato.note_on(64);
        let mut peak_legato = 0.0_f64;
        for _ in 0..4800 {
            legato.step().unwrap();
            peak_legato = peak_legato.max(legato.eg2_vca_now());
        }

        // Retrigger: the S-trigger returns high during the gap and EG2 attacks again past sustain.
        v.reset_for_note(true);
        v.note_on(64);
        assert!(v.is_audible());
        let mut max_trig = f64::NEG_INFINITY;
        let mut peak = 0.0_f64;
        let mut gated_at = None;
        for i in 0..4800 {
            v.step().unwrap();
            max_trig = max_trig.max(v.last_trigger);
            peak = peak.max(v.eg2_vca_now());
            if gated_at.is_none() && v.key_held() {
                gated_at = Some(i);
            }
        }
        println!(
            "held trigger {held_trig:.3} V, gap max {max_trig:.3} V, gated after {:?} samples; \
             EG2 sustain {sustained:.3} V, retrigger peak {peak:.3} V, legato peak {peak_legato:.3} V",
            gated_at
        );
        assert!(gated_at.is_some());
        assert!(max_trig > held_trig + 2.0, "S-trigger did not return high");
        assert!(peak > sustained + 0.5, "EG2 did not retrigger");
        assert!(peak_legato < sustained + 0.05, "legato retriggered");

        // Released 2 ms ago (S-trigger still low): a stolen-voice retrigger still fires EG2.
        let mut w = Voice::new(&panel, &cal, RATE).unwrap();
        w.note_on(60);
        w.process_block(&mut buf).unwrap();
        w.note_off();
        w.process_block(&mut buf[..96]).unwrap();
        assert!(w.last_trigger < 2.5);
        let before = w.eg2_vca_now();
        w.reset_for_note(true);
        w.note_on(67);
        let mut peak_w = 0.0_f64;
        for _ in 0..4800 {
            w.step().unwrap();
            peak_w = peak_w.max(w.eg2_vca_now());
        }
        assert!(peak_w > before + 0.5, "recently released voice did not retrigger");
        assert_eq!(v.counters().total_caps(), 0);
    }

    #[test]
    fn external_inputs_modulate_patchbay_and_restore_normal() {
        let cal = Calibration::REFERENCE_2026_11_23;
        let mut p = Panel::default();
        p.mixer_one = 0.8;
        p.low_pass.cutoff = 0.30;
        p.low_pass.eg_depth = 0.85;
        p.eg2.sustain = 1.0;

        let mut v_lo = Voice::new(&p, &cal, 48_000.0).unwrap();
        let mut v_hi = v_lo.clone();
        v_lo.note_on(60);
        v_hi.note_on(60);

        let mask = 1u32 << (InJack::LpCv as u8);
        let mut volts_lo = [0.0; InJack::COUNT];
        let mut volts_hi = [0.0; InJack::COUNT];
        volts_lo[InJack::LpCv as usize] = -4.5;
        volts_hi[InJack::LpCv as usize] = 4.5;
        v_lo.set_external_inputs(mask, volts_lo);
        v_hi.set_external_inputs(mask, volts_hi);

        let mut rms_lo = 0.0;
        let mut rms_hi = 0.0;
        for _ in 0..2400 {
            let a = v_lo.step().unwrap();
            let b = v_hi.step().unwrap();
            assert!(a.is_finite() && b.is_finite());
            rms_lo += a * a;
            rms_hi += b * b;
        }
        assert!(
            rms_hi > rms_lo * 2.0,
            "external LP CV +4.5V should open LPF much brighter than -4.5V: hi={rms_hi}, lo={rms_lo}"
        );
        // Unplug restores normalled state cleanly
        v_hi.set_external_inputs(0, [0.0; InJack::COUNT]);
        for _ in 0..256 {
            assert!(v_hi.step().unwrap().is_finite());
        }
    }
}
