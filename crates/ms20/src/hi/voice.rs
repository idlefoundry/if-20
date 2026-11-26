//! The complete real-time MS-20 REV 1 voice at HI: keyboard pitch path (with portamento,
//! total modulation bus, both exponential converters, cores and waveshapers), S-trigger, MG, EG1,
//! EG2, noise, ring modulator, mixer, and the REV 1 Korg35 filters + VCA (`hi::rev1::Path`).
//!
//! Construction (`Voice::new`, `Voice::with_options`) prepares or fetches cached tables off the
//! audio thread. Audio stepping (`Voice::step`, `Voice::process_block`) allocates nothing.

use super::{
    eg1::{self, Eg1},
    eg2,
    eg2_events::{self, Envelope as Eg2},
    mg::{self, Mg},
    mixer::Mixer,
    noise::{self, Noise},
    pitch::PitchPath,
    rev1,
    ring::Ring,
    trigger::Trigger,
    vco_core::CoreMap,
    vco_expo::Table,
    vco_prep::Boundary,
};
use crate::calibration::Calibration;
use ms20_circuit::{
    Panel,
    panel::{WaveformOne, WaveformTwo},
    part::Section,
};

/// Aggregated solver and event counters across every real-time block in [`Voice`].
#[derive(Debug, Clone, Copy, Default)]
pub struct Counters {
    pub rev1: rev1::Counters,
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
            + self.eg1.capped
            + self.eg2_events.capped
            + self.eg2_timing.capped
            + self.shapers_newton_caps[0]
            + self.shapers_newton_caps[1]
    }
}

/// Pre-warms every process-wide cached table needed by [`Voice`] for `cal` (MG grid, VCO core
/// maps, and all 4 range exponential-converter tables for VCO 1 and VCO 2). Safe to run on a
/// background helper thread at plug-in load so the audio thread never blocks.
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
    Ok(())
}

/// Complete real-time mono MS-20 REV 1 voice (`SIGNAL OUT` in volts).
#[derive(Debug)]
pub struct Voice {
    cal: Calibration,
    rate: f64,
    dt: f64,
    panel: Panel,
    key_held: bool,
    last_trigger: f64,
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
    last_controls: rev1::Controls,
    last_mg: mg::Output,
    last_out: f64,
    xfade_from: f64,
    xfade_rem: usize,
}

impl Voice {
    /// Builds a REV 1 voice on `cal` at `rate` Hz with the live white noise source and HI
    /// switching filter path (`rev1::Rate::Hi`). Call off the audio thread.
    pub fn new(panel: &Panel, cal: &Calibration, rate: f64) -> Result<Self, String> {
        Self::with_options(panel, cal, rate, noise::Source::White, rev1::Rate::Hi)
    }

    /// Builds a REV 1 voice with explicit noise source (`Source::White` for live play,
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

        let mut v = Self {
            cal: *cal,
            rate,
            dt: 1.0 / rate,
            panel: *panel,
            key_held: false,
            last_trigger,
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
            last_controls: controls,
            last_mg,
            last_out: 0.0,
            xfade_from: 0.0,
            xfade_rem: 0,
        };
        v.sync_mixer_and_ring(panel);
        Ok(v)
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

    /// Applies an electrical `Panel`. Pitch, MG, EG1, EG2 ADSR, mixer and waveshapers update
    /// without allocation; filter/VCA and EG2 HOLD rebuild only when those fields change.
    pub fn set_panel(&mut self, panel: &Panel) -> Result<(), String> {
        self.pitch.set_panel(panel)?;
        self.mg.set_panel(panel)?;
        self.eg1.set_panel(panel)?;
        self.eg2.set_panel(panel)?;
        self.mixer.set_panel(panel)?;
        self.sync_mixer_and_ring(panel);
        let filter_changed = panel.high_pass != self.panel.high_pass
            || panel.low_pass != self.panel.low_pass
            || (panel.volume - self.panel.volume).abs() > 1e-12;
        if filter_changed {
            self.filters.set_panel(panel)?;
        }
        self.panel = *panel;
        Ok(())
    }

    /// Applies all real-time-safe controls (pitch, scale, waveforms, PW, FM depths, portamento,
    /// MG, EG1, EG2 ADSR, mixer, ring mod, HPF/LPF Cutoff/Peak/Mod/EG, and Volume) with zero
    /// allocations. Leaves only `eg2.hold` untouched so HOLD tables can be prepared on a
    /// background thread and swapped in via [`Voice::swap_eg2_hold`].
    pub fn set_panel_realtime(&mut self, panel: &Panel) -> Result<(), String> {
        self.pitch.set_panel(panel)?;
        self.mg.set_panel(panel)?;
        self.eg1.set_panel(panel)?;
        self.eg2.set_adsr_panel(panel)?;
        self.mixer.set_panel(panel)?;
        self.sync_mixer_and_ring(panel);
        let filter_changed = panel.high_pass != self.panel.high_pass
            || panel.low_pass != self.panel.low_pass
            || (panel.volume - self.panel.volume).abs() > 1e-12;
        if filter_changed {
            self.filters.set_panel_realtime(panel)?;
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
        let trig = self.trigger.tick(self.key_held);
        let prev_trig = self.last_trigger;
        self.last_trigger = trig;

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
        self.filters.set_controls(controls)?;
        let mut y = self.filters.process(mixed);
        if self.xfade_rem > 0 {
            let alpha = (64 - self.xfade_rem) as f64 / 64.0;
            y = self.xfade_from * (1.0 - alpha) + y * alpha;
            self.xfade_rem -= 1;
        }
        self.last_out = y;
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
        // Sweep LP cutoff down and peak+volume via zero-alloc set_panel_realtime and time it.
        let t_sweep = std::time::Instant::now();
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
        // Measure pure filter+VCA set_panel_realtime update cost (1000 peak+cutoff+vol updates).
        let t_rt = std::time::Instant::now();
        for k in 0..1000 {
            let f = (k % 100) as f64 / 99.0;
            panel.high_pass.cutoff = 0.1 + 0.4 * f;
            panel.high_pass.peak = 0.1 + 0.6 * f;
            panel.low_pass.cutoff = 0.1;
            panel.low_pass.peak = 0.2 + 0.6 * f;
            panel.volume = 0.3 + 0.5 * f;
            v.set_panel_realtime(&panel).unwrap();
        }
        let us_per_full_update = t_rt.elapsed().as_secs_f64() * 1e6 / 1000.0;
        let t_fc = std::time::Instant::now();
        for k in 0..1000 {
            let f = (k % 100) as f64 / 99.0;
            panel.low_pass.cutoff = 0.1 + 0.8 * f;
            v.set_panel_realtime(&panel).unwrap();
        }
        let us_per_cutoff_update = t_fc.elapsed().as_secs_f64() * 1e6 / 1000.0;
        panel.low_pass.cutoff = 0.1;
        panel.low_pass.peak = 0.8;
        panel.volume = 0.7;
        v.set_panel_realtime(&panel).unwrap();
        eprintln!(
            "set_panel_realtime latency: cutoff-only={us_per_cutoff_update:.2} us, full(HP+LP peak+vol+cutoff)={us_per_full_update:.2} us (sweep wall={:.2} ms)",
            t_sweep.elapsed().as_secs_f64() * 1e3
        );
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
}
