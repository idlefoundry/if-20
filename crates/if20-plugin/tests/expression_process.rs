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

/// The frequency (Hz) of `x`, from its autocorrelation (normalized by each lag's overlap)
/// between 30 Hz and 2 kHz: the first peak within 10 % of the highest, the period rather than a
/// multiple of it.
fn pitch(x: &[f32]) -> f64 {
    let x: Vec<f64> = {
        let mean = x.iter().map(|&s| f64::from(s)).sum::<f64>() / x.len() as f64;
        x.iter().map(|&s| f64::from(s) - mean).collect()
    };
    let r = |lag: usize| -> f64 {
        x.iter().zip(&x[lag..]).map(|(a, b)| a * b).sum::<f64>() / (x.len() - lag) as f64
    };
    let (lo, hi) = (
        (f64::from(RATE) / 2000.0) as usize,
        (f64::from(RATE) / 30.0) as usize,
    );
    let rs: Vec<f64> = (lo..=hi).map(r).collect();
    let most = rs.iter().copied().fold(f64::MIN, f64::max);
    let mut at = rs.iter().position(|&v| v >= 0.9 * most).unwrap();
    while at + 1 < rs.len() && rs[at + 1] > rs[at] {
        at += 1;
    }
    let lag = lo + at;
    // Parabolic interpolation around the peak.
    let (l, c, rr) = (r(lag - 1), r(lag), r(lag + 1));
    let d = 0.5 * (l - rr) / (l - 2.0 * c + rr);
    f64::from(RATE) / (lag as f64 + d)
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

/// A member channel's full bend reaches its whole 48 semitones (Gate B P0-3: it was clipped
/// at 24). The MS-20's Hz/V keyboard CV spans 0.25 to 10.5 V (about 31 Hz to 1.3 kHz at this
/// patch's scale), so four octaves fit only from a note low enough, going up, or high enough,
/// going down: from note 24 up it lands on note 72's pitch (4800 cents above note 24), and from
/// note 84 down it falls 4800 cents. (From note 36 up the CV reaches 10.5 V about 40 semitones
/// in, as the hardware's would.)
#[test]
fn a_full_member_bend_reaches_48_semitones() {
    let mcm = || vec![cc(0, 101, 0), cc(0, 100, 6), cc(0, 6, 15)];
    let bent = |note: u8, value: f32| {
        let mut events = mcm();
        events.extend([bend(2, value), on(2, note, 1.0)]);
        pitch_after(&[], events)
    };
    let up = cents(bent(24, 1.0), pitch_after(&[], vec![on(0, 72, 1.0)]));
    assert!(
        up.abs() < 15.0,
        "note 24 bent a full 48 semitones up is {up:.1} cents from note 72"
    );
    let down = cents(bent(84, 0.0), pitch_after(&[], vec![on(0, 84, 1.0)]));
    assert!(
        (down + 4800.0).abs() < 15.0,
        "note 84 bent a full 48 semitones down moved {down:.1} cents, not -4800"
    );
}

/// With both zones, each master channel's bend moves its own zone's notes and leaves the
/// other zone's where they are (Gate B P0-3).
#[test]
fn each_zones_master_bend_stays_in_its_zone() {
    // A lower zone of 7 members (channels 2 to 8) and an upper zone of 7 (9 to 15).
    let zones = || {
        vec![
            cc(0, 101, 0),
            cc(0, 100, 6),
            cc(0, 6, 7),
            cc(15, 101, 0),
            cc(15, 100, 6),
            cc(15, 6, 7),
        ]
    };
    let rest = pitch_after(&[], vec![on(0, 48, 1.0)]);
    // (lower member channel 2, upper member channel 10; masters 0 and 15.)
    for (note_ch, master, owner) in [
        (1u8, 15u8, false),
        (9, 0, false),
        (1, 0, true),
        (9, 15, true),
    ] {
        let mut events = zones();
        events.extend([on(note_ch, 48, 1.0), bend(master, 1.0)]);
        let moved = cents(pitch_after(&[], events), rest);
        let want = if owner { 200.0 } else { 0.0 };
        assert!(
            (moved - want).abs() < if owner { 15.0 } else { 5.0 },
            "master channel {master}'s bend moved a note on channel {note_ch} by {moved:.1} \
             cents, not {want}"
        );
    }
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

/// An MPE member channel's CC 74 is its note's timbre, never a learned control (Gate B P1-6):
/// with MIDI Learn armed it is not caught while the zone stands, and the same message is caught
/// once the zone is gone.
#[test]
fn a_member_channels_timbre_never_reaches_midi_learn() {
    let mut rig = Rig::new(&[]);
    let params = rig.p.ms20_params().clone();
    let pw = if20_plugin::midi_learn::learnable_index("pw").unwrap();
    // A lower zone of 15 member channels (channels 2 to 16).
    for e in [cc(0, 101, 0), cc(0, 100, 6), cc(0, 6, 15)] {
        rig.event(e);
    }
    rig.render(1);
    params.midi_map.arm(pw);
    rig.event(cc(1, 74, 90));
    rig.render(1);
    assert!(
        params.midi_map.poll().is_none(),
        "a member channel's CC 74 was learned"
    );
    assert_eq!(params.midi_map.armed(), Some(pw));

    // The zone given up: channel 2's CC 74 is an ordinary controller again.
    for e in [cc(0, 101, 0), cc(0, 100, 6), cc(0, 6, 0)] {
        rig.event(e);
    }
    rig.render(1);
    rig.event(cc(1, 74, 90));
    rig.render(1);
    let caught = params
        .midi_map
        .poll()
        .expect("CC 74 outside MPE was not learned");
    assert_eq!(caught.param, pw);
    assert_eq!((caught.cc.channel, caught.cc.cc), (1, 74));
}
