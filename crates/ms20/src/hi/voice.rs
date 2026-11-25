//! The complete real-time MS-20 REV 1 voice at HI: keyboard pitch path (with portamento,
//! total modulation bus, both exponential converters, cores and waveshapers), S-trigger, MG, EG1,
//! EG2, noise, ring modulator, mixer, and the REV 1 Korg35 filters + VCA (`hi::rev1::Path`).
//!
//! Construction (`Voice::new`, `Voice::with_options`) prepares or fetches cached tables off the
//! audio thread. Audio stepping (`Voice::step`, `Voice::process_block`) allocates nothing.

use super::{
    eg1::{self, Eg1},
    eg2,
    eg2_hybrid::{self, Envelope as Eg2},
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
    pub eg2_memory: eg2_hybrid::EventCounters,
    pub eg2_comp: eg2_hybrid::EventCounters,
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
            + self.eg2_memory.capped
            + self.eg2_comp.capped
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

        let (_, to_vcf) = pitch.bus().eval(mg.output().triangle, eg1.output().vco);
        let eg2_out = eg2.present();
        let controls = rev1::Controls {
            eg2_vcf: -eg2_out.reverse,
            to_vcf,
            eg2_vca: eg2_out.vca,
        };
        let filters = rev1::Path::on(
            *cal,
            rev1::Read::SignalOut,
            rate,
            filter_rate,
            panel,
            controls,
            rev1::Options::DEFAULT,
        )?;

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
        self.filters.set_controls(rev1::Controls {
            eg2_vcf: -eg2_out.reverse,
            to_vcf,
            eg2_vca: eg2_out.vca,
        })?;
        Ok(self.filters.process(mixed))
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
        let (eg2_memory, eg2_comp, eg2_timing) = self.eg2.counters();
        let shapers_newton_caps = self
            .pitch
            .shapers()
            .map_or([0, 0], |sh| [sh[0].newton_caps, sh[1].newton_caps]);
        Counters {
            rev1: self.filters.total(),
            eg1: self.eg1.counters,
            eg2_memory,
            eg2_comp,
            eg2_timing,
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
}
