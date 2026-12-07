//! MIDI expression through `Plugin::process` (Wave 3, CA-72 parity): MIDI BEND RANGE, an MPE
//! member channel's own pitch bend, the velocity's level route, and the output no longer clamped
//! at ±1.0 (only non-finite samples and runaways held).

#![allow(clippy::unwrap_used)]

use if20_plugin::{safe_sample, If20Test, RUNAWAY_CEILING};
use nih_plug::context::process::TestProcessContext;
use nih_plug::prelude::*;
use std::sync::Arc;

struct Init;
impl InitContext<If20Test> for Init {
    fn plugin_api(&self) -> PluginApi {
        PluginApi::Clap
    }
    fn execute(&self, _: ()) {}
    fn set_latency_samples(&self, _: u32) {}
    fn set_current_voice_capacity(&self, _: u32) {}
}

const RATE: f32 = 48_000.0;
const BLOCK: usize = 256;

fn ptr(params: &Arc<dyn Params>, id: &str) -> ParamPtr {
    params
        .param_map()
        .into_iter()
        .find(|(i, _, _)| i == id)
        .map(|(_, p, _)| p)
        .unwrap_or_else(|| panic!("no parameter {id}"))
}

/// Every parameter's smoother to its value, as a host's wrapper does when it activates the
/// plug-in (`TestProcessContext` does it only for the parameters it automates).
fn sync_smoothers(c: &TestProcessContext<If20Test>, params: &Arc<dyn Params>) {
    for (id, p, _) in params.param_map() {
        // SAFETY: `p` is one of `params`', alive here.
        let v = unsafe { p.unmodulated_normalized_value() };
        assert!(c.automate(p, v), "{id}");
    }
}

struct Rig {
    p: If20Test,
    c: TestProcessContext<If20Test>,
}

impl Rig {
    /// A plug-in playing one voice (MONO), its filter open, `set` applied before it starts.
    fn new(set: &[(&str, f32)]) -> Self {
        let mut p = If20Test::default();
        let params = p.params();
        let c = TestProcessContext::new(params.clone(), RATE, ProcessMode::Realtime);
        for &(id, norm) in [("poly", 0.0), ("lp_cut", 1.0), ("lp_peak", 0.0)]
            .iter()
            .chain(set)
        {
            assert!(c.automate(ptr(&params, id), norm), "{id}");
        }
        sync_smoothers(&c, &params);
        let config = BufferConfig {
            sample_rate: RATE,
            min_buffer_size: None,
            max_buffer_size: BLOCK as u32,
            process_mode: ProcessMode::Realtime,
        };
        assert!(p.initialize(&If20Test::AUDIO_IO_LAYOUTS[0], &config, &mut Init));
        p.reset();
        Self { p, c }
    }

    fn render(&mut self, blocks: usize) -> Vec<f32> {
        let mut out = Vec::with_capacity(blocks * BLOCK);
        for _ in 0..blocks {
            let (mut l, mut r) = (vec![0.0f32; BLOCK], vec![0.0f32; BLOCK]);
            let mut buffer = Buffer::default();
            // SAFETY: both slices are BLOCK long and outlive `process`.
            unsafe {
                buffer.set_slices(BLOCK, |s| {
                    s.clear();
                    s.push(&mut l);
                    s.push(&mut r);
                });
            }
            let mut aux = AuxiliaryBuffers {
                inputs: &mut [],
                outputs: &mut [],
            };
            self.p.process(&mut buffer, &mut aux, &mut self.c);
            drop(buffer);
            assert!(l.iter().chain(&r).all(|x| x.is_finite()));
            out.extend(l.iter().zip(&r).map(|(a, b)| 0.5 * (a + b)));
        }
        out
    }

    fn event(&mut self, e: NoteEvent<()>) {
        self.c.push_event(e);
    }
}

fn on(channel: u8, note: u8, velocity: f32) -> NoteEvent<()> {
    NoteEvent::NoteOn {
        timing: 0,
        voice_id: None,
        channel,
        note,
        velocity,
    }
}

fn bend(channel: u8, value: f32) -> NoteEvent<()> {
    NoteEvent::MidiPitchBend {
        timing: 0,
        channel,
        value,
    }
}

fn cc(channel: u8, cc: u8, value: u8) -> NoteEvent<()> {
    NoteEvent::MidiCC {
        timing: 0,
        channel,
        cc,
        value: f32::from(value) / 127.0,
    }
}

/// The frequency (Hz) of `x`, from its autocorrelation's first peak between 30 Hz and 2 kHz.
fn pitch(x: &[f32]) -> f64 {
    let x: Vec<f64> = {
        let mean = x.iter().map(|&s| f64::from(s)).sum::<f64>() / x.len() as f64;
        x.iter().map(|&s| f64::from(s) - mean).collect()
    };
    let r = |lag: usize| -> f64 { x.iter().zip(&x[lag..]).map(|(a, b)| a * b).sum() };
    let (lo, hi) = (
        (f64::from(RATE) / 2000.0) as usize,
        (f64::from(RATE) / 30.0) as usize,
    );
    let r0 = r(0);
    let mut best = (lo, f64::MIN);
    for lag in lo..hi {
        let v = r(lag);
        if v > best.1 {
            best = (lag, v);
        }
        // The first peak above most of r(0): the period, not a multiple.
        if best.1 > 0.8 * r0 && v < best.1 {
            break;
        }
    }
    // Parabolic interpolation around the peak.
    let (l, c, rr) = (r(best.0 - 1), r(best.0), r(best.0 + 1));
    let d = 0.5 * (l - rr) / (l - 2.0 * c + rr);
    f64::from(RATE) / (best.0 as f64 + d)
}

fn cents(a: f64, b: f64) -> f64 {
    1200.0 * (a / b).log2()
}

/// A note's pitch after `events`, measured over the last quarter second of a second.
fn pitch_after(set: &[(&str, f32)], events: Vec<NoteEvent<()>>) -> f64 {
    let mut rig = Rig::new(set);
    for e in events {
        rig.event(e);
    }
    let out = rig.render((RATE as usize) / BLOCK);
    pitch(&out[out.len() - (RATE as usize) / 4..])
}

#[test]
fn a_full_pitch_bend_moves_the_pitch_by_midi_bend_range() {
    let rest = pitch_after(&[], vec![on(0, 48, 1.0)]);
    for (range_norm, semitones) in [(2.0 / 24.0, 2.0), (12.0 / 24.0, 12.0)] {
        let up = pitch_after(
            &[("midi_bend_range", range_norm)],
            vec![on(0, 48, 1.0), bend(0, 1.0)],
        );
        let moved = cents(up, rest);
        assert!(
            (moved - semitones * 100.0).abs() < 15.0,
            "bend range {semitones}: moved {moved:.1} cents"
        );
    }
}

#[test]
fn an_mpe_member_channel_bends_its_own_note_only() {
    // The MPE Configuration Message: a lower zone of 15 member channels (RPN 6 on channel 1).
    let mcm = || vec![cc(0, 101, 0), cc(0, 100, 6), cc(0, 6, 15)];
    let rest = pitch_after(&[], vec![on(0, 48, 1.0)]);
    // A member channel's own bend, +12 semitones of its 48.
    let mut own = mcm();
    own.extend([bend(2, 0.5 + 12.0 / 96.0), on(2, 48, 1.0)]);
    let moved = cents(pitch_after(&[], own), rest);
    assert!(
        (moved - 1200.0).abs() < 15.0,
        "a member's own bend moved {moved:.1} cents"
    );
    // The same bend on another member channel leaves this note where it is.
    let mut other = mcm();
    other.extend([on(2, 48, 1.0), bend(3, 0.5 + 12.0 / 96.0)]);
    let moved = cents(pitch_after(&[], other), rest);
    assert!(
        moved.abs() < 5.0,
        "another member's bend moved {moved:.1} cents"
    );
}

fn rms(x: &[f32]) -> f64 {
    (x.iter().map(|&s| f64::from(s).powi(2)).sum::<f64>() / x.len() as f64).sqrt()
}

#[test]
fn velocity_reaches_the_level_only_when_routed() {
    let level_of = |set: &[(&str, f32)], velocity: f32| {
        let mut rig = Rig::new(set);
        // (The parameters' smoothers settled first: the level is taken at the note's start.)
        rig.render(8);
        rig.event(on(0, 48, velocity));
        let out = rig.render(40);
        rms(&out[out.len() / 2..])
    };
    let (soft, hard) = (level_of(&[], 0.25), level_of(&[], 1.0));
    assert!(
        (soft / hard - 1.0).abs() < 1e-3,
        "by default velocity is ignored, as in 0.1.0: {soft} vs {hard}"
    );
    let routed = level_of(&[("velocity_level", 1.0)], 0.25);
    assert!(
        routed < 0.4 * hard,
        "VELOCITY TO LEVEL makes a soft note quieter: {routed} vs {hard}"
    );
}

#[test]
fn the_output_is_no_longer_clamped_at_unity() {
    assert_eq!(safe_sample(1.7), 1.7);
    assert_eq!(safe_sample(-3.25), -3.25);
    assert_eq!(safe_sample(f32::NAN), 0.0);
    assert_eq!(safe_sample(f32::INFINITY), 0.0);
    assert_eq!(safe_sample(1.0e9), RUNAWAY_CEILING);
    assert_eq!(safe_sample(-1.0e9), -RUNAWAY_CEILING);
    // A loud patch: POLY, a chord, VOLUME and LEVEL up, DRIVE on.
    let mut rig = Rig::new(&[
        ("poly", 1.0),
        ("volume", 1.0),
        ("level", 1.0),
        ("drive", 1.0),
        ("auto_gain", 0.0),
    ]);
    for n in [36, 43, 48, 55, 60, 64] {
        rig.event(on(0, n, 1.0));
    }
    let out = rig.render(40);
    let peak = out.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    assert!(
        peak > 1.0 && peak < RUNAWAY_CEILING,
        "a loud patch must pass above 1.0 unclamped (peak {peak})"
    );
}
