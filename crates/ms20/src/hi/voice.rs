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

/// Complete real-time mono MS-20 voice (`SIGNAL OUT` in volts).
#[derive(Debug)]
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
        };
        v.sync_mixer_and_ring(panel);
        Ok(v)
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
        let _ = p2.set_panel_realtime(&self.panel);
        let _ = p2.set_controls(self.last_controls);
        self.filters_rev2.replace(p2)
    }

    pub fn enable_rev2(&mut self) -> Result<(), String> {
        if self.filters_rev2.is_some() {
            return Ok(());
        }
        let p2 = Self::build_rev2(
            &self.panel,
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
        self.pitch.set_pitch_bend(pitch_bend_semitones);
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
        if !patch.is_plugged(InJack::HzvIn) && !patch.is_plugged(InJack::VOctIn) {
            self.pitch.set_cv_override(None);
        }
        if !patch.is_plugged(InJack::PwmIn) && self.last_pw_patched {
            let _ = self.pitch.set_pw_effective(self.panel.pulse_width);
            self.last_pw_patched = false;
        }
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
        self.key_held = true;
    }

    /// Releases the key (C6 holds pitch; S-trigger returns high).
    pub fn key_off(&mut self) {
        self.pitch.release();
        self.key_held = false;
    }

    /// Presses a MIDI note (exact on C2..C5 = 36..=72, extrapolated in Hz/V outside) and gates
    /// both envelopes.
    pub fn note_on(&mut self, note: u8) {
        self.pitch.midi_note(note);
        self.key_held = true;
    }

    /// Releases the current MIDI note.
    pub fn note_off(&mut self) {
        self.pitch.release();
        self.key_held = false;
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
            self.filters.set_panel(panel)?;
            if let Some(f2) = self.filters_rev2.as_mut() {
                f2.set_panel(panel)?;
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
            self.filters.set_panel_realtime(panel)?;
            if let Some(f2) = self.filters_rev2.as_mut() {
                f2.set_panel_realtime(panel)?;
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
        // Fast unpatched path: identical execution and CPU budget to REV 1/2 voice when no patch
        // cables, external audio, or ESP signal level are active.
        let esp_active = ext_audio_v.abs() > 1e-9
            || self.panel.esp_gain > 1e-6
            || self.patch.is_plugged(InJack::EspIn);
        if self.patch.is_empty() && !esp_active && self.mod_wheel == 0.0 {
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
        let vtrig_high = self
            .patch
            .read(InJack::VTrig, &self.jacks)
            .is_some_and(|v| v > 1.5);
        let strig_low = self
            .patch
            .read(InJack::STrig, &self.jacks)
            .is_some_and(|v| v < 1.0);
        let main_gate = self.key_held || vtrig_high || strig_low;
        let trig = self.trigger.tick(main_gate);
        let prev_trig = self.last_trigger;
        self.last_trigger = trig;

        // EG1 trigger: normalled to main S-trigger, or overridden by `eg1_trig` jack.
        let eg1_trig = match self.patch.read(InJack::Eg1Trig, &self.jacks) {
            Some(v) => {
                // Accepts both V-trig (> +1.5 V) and S-trig (< 1.0 V from ESP/TRIG OUT).
                let fired = if matches!(
                    self.patch.source(InJack::Eg1Trig),
                    Some(OutJack::EspTrig | OutJack::TrigOut)
                ) {
                    v < 1.0
                } else {
                    v > 1.5
                };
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
        let esp_in = self.patch.read_or(InJack::EspIn, &self.jacks, ext_audio_v);
        let esp_out = self.esp.step(esp_in);
        self.last_esp = esp_out;
        self.jacks.set(OutJack::EspAmp, esp_out.amp_out);
        self.jacks.set(OutJack::EspBpf, esp_out.bpf_out);
        self.jacks.set(OutJack::EspCvOut, esp_out.cv_out);
        self.jacks.set(OutJack::EspEnv, esp_out.env_out);
        self.jacks.set(OutJack::EspTrig, esp_out.trig_out);

        // 4. Step Sample & Hold and optical Modulation VCA.
        let sh_in = self.patch.read_or(InJack::ShIn, &self.jacks, noise_out[1]);
        let sh_clk = self.patch.read_or(InJack::ShClock, &self.jacks, mg_out.pulse);
        let sh_v = self.sh.step(sh_in, sh_clk);
        self.jacks.set(OutJack::ShOut, sh_v);

        let vca_in = self.patch.read_or(InJack::VcaIn, &self.jacks, 0.0);
        let vca_cv = self.patch.read_or(InJack::VcaCv, &self.jacks, eg1_out.mvca);
        let mvca_v = self.mvca.step(vca_in, vca_cv);
        self.jacks.set(OutJack::VcaOut, mvca_v);

        // 5. Pitch CV overrides (`hzv_in` or K-2 MK II `voct_in`) and `PWM IN`.
        if let Some(hzv) = self.patch.read(InJack::HzvIn, &self.jacks) {
            self.pitch.set_cv_override(Some(hzv));
        } else if let Some(voct) = self.patch.read(InJack::VOctIn, &self.jacks) {
            // 1 V/Oct -> Hz/V (0 V = C2 ~ 1.0 V Hz/V, +1 V = +1 octave).
            let hzv = libm::exp2(voct.clamp(-3.0, 4.0));
            self.pitch.set_cv_override(Some(hzv));
        } else {
            self.pitch.set_cv_override(None);
        }
        if let Some(pwm_v) = self.patch.read(InJack::PwmIn, &self.jacks) {
            let eff_pw = (self.panel.pulse_width + pwm_v / 10.0).clamp(0.0, 1.0);
            let _ = self.pitch.set_pw_effective(eff_pw);
            self.last_pw_patched = true;
        } else if self.last_pw_patched {
            let _ = self.pitch.set_pw_effective(self.panel.pulse_width);
            self.last_pw_patched = false;
        }

        // 6. Break-normal `TOTAL` (T.EXT) and `FREQ` (EG1/EXT) into PitchPath + VCOs.
        let total_in = if self.patch.is_plugged(InJack::Total) {
            self.patch.read_or(InJack::Total, &self.jacks, mg_out.triangle)
        } else {
            // MIDI Mod Wheel gently offsets T.EXT when Total is unplugged & mod wheel > 0.
            mg_out.triangle + self.mod_wheel * 4.0
        };
        let freq_in = self.patch.read_or(InJack::Freq, &self.jacks, eg1_out.vco);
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
        if let Some(ext_v) = self.patch.read(InJack::ExtIn, &self.jacks) {
            // Soft-clamped external injection scaled to mixer bus impedance (~0.35x).
            mixed += (ext_v * 0.35).clamp(-5.0, 5.0);
        }

        // 8. Independent HPF / LPF EG CV break jacks (`hp_cv`, `lp_cv`) and `INITIAL GAIN` OR-diode.
        let default_eg2_vcf = -eg2_out.reverse;
        let hp_eg = self.patch.read_or(InJack::HpCv, &self.jacks, default_eg2_vcf);
        let lp_eg = self.patch.read_or(InJack::LpCv, &self.jacks, default_eg2_vcf);
        let init_gain_v = self.patch.read_or(InJack::InitGain, &self.jacks, 0.0);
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
}
