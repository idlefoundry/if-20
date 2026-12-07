//! Wave 5 through `Plugin::process` (the CA-72's P2 parity): ULTRA and the offline render's
//! automatic ULTRA, the host's BYPASS fading out and back in without a step, the MACROs moving
//! their knobs, and the zero latency reported at `initialize`.

#![allow(clippy::unwrap_used)]

use if20_plugin::lfo::LfoModTarget;
use if20_plugin::{render_quality, If20, BYPASS_FADE};
use nih_plug::context::process::TestProcessContext;
use nih_plug::prelude::*;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;

/// The latency the plug-in last reported (-1: none).
static LATENCY: AtomicI64 = AtomicI64::new(-1);

struct Init;
impl InitContext<If20> for Init {
    fn plugin_api(&self) -> PluginApi {
        PluginApi::Clap
    }
    fn execute(&self, _: ()) {}
    fn set_latency_samples(&self, samples: u32) {
        LATENCY.store(i64::from(samples), Ordering::SeqCst);
    }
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

struct Rig {
    p: If20,
    c: TestProcessContext<If20>,
    params: Arc<dyn Params>,
}

impl Rig {
    /// One voice (MONO), a sawtooth through an open low-pass, `set` applied, in `mode`.
    fn new(mode: ProcessMode, set: &[(&str, f32)]) -> Self {
        let mut p = If20::default();
        let params = p.params();
        let c = TestProcessContext::new(params.clone(), RATE, mode);
        for (id, ptr, _) in params.param_map() {
            // SAFETY: `ptr` is one of `params`', alive here.
            let v = unsafe { ptr.unmodulated_normalized_value() };
            assert!(c.automate(ptr, v), "{id}");
        }
        for &(id, norm) in [("poly", 0.0), ("lp_cut", 1.0), ("lp_peak", 0.0)]
            .iter()
            .chain(set)
        {
            assert!(c.automate(ptr(&params, id), norm), "{id}");
        }
        let config = BufferConfig {
            sample_rate: RATE,
            min_buffer_size: None,
            max_buffer_size: BLOCK as u32,
            process_mode: mode,
        };
        LATENCY.store(-1, Ordering::SeqCst);
        assert!(p.initialize(&If20::AUDIO_IO_LAYOUTS[0], &config, &mut Init));
        p.reset();
        Self { p, c, params }
    }

    fn set(&mut self, id: &str, norm: f32) {
        assert!(self.c.automate(ptr(&self.params, id), norm), "{id}");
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

    fn note_on(&mut self, note: u8) {
        self.c.push_event(NoteEvent::NoteOn {
            timing: 0,
            voice_id: None,
            channel: 0,
            note,
            velocity: 0.8,
        });
    }
}

fn rms(x: &[f32]) -> f64 {
    (x.iter().map(|&v| f64::from(v) * f64::from(v)).sum::<f64>() / x.len().max(1) as f64).sqrt()
}

fn max_jump(x: &[f32]) -> f32 {
    x.windows(2).fold(0.0, |m, w| m.max((w[1] - w[0]).abs()))
}

#[test]
fn the_quality_a_block_renders_at() {
    assert_eq!(render_quality(false, false, false), (false, false));
    assert_eq!(render_quality(true, false, false), (true, false));
    // ULTRA implies HI.
    assert_eq!(render_quality(false, true, false), (true, true));
    // Offline always renders ULTRA.
    assert_eq!(render_quality(false, false, true), (true, true));
    assert_eq!(render_quality(true, false, true), (true, true));
}

#[test]
fn initialize_reports_no_latency_in_either_mode() {
    for mode in [ProcessMode::Realtime, ProcessMode::Offline] {
        let _rig = Rig::new(mode, &[]);
        assert_eq!(LATENCY.load(Ordering::SeqCst), 0, "{mode:?}");
    }
}

#[test]
fn an_offline_render_plays_ultra_and_a_live_one_what_quality_asks() {
    // Live, QUALITY LO (the default) and ULTRA off: LO.
    let mut live = Rig::new(ProcessMode::Realtime, &[]);
    live.note_on(57);
    let y = live.render(8);
    assert!(rms(&y) > 1e-4, "silent");
    assert!(!live.p.rendered_offline());
    assert_eq!(live.p.engine_ultra(), Some(false));
    assert_eq!(live.p.engine_quality_hi(), Some(false));

    // Live with ULTRA on: HI and ULTRA, whatever QUALITY says; off again: back to LO.
    live.set("quality_ultra", 1.0);
    let y = live.render(8);
    assert!(rms(&y) > 1e-4);
    assert_eq!(live.p.engine_ultra(), Some(true));
    assert_eq!(live.p.engine_quality_hi(), Some(true));
    live.set("quality_ultra", 0.0);
    live.render(8);
    assert_eq!(live.p.engine_ultra(), Some(false));
    assert_eq!(live.p.engine_quality_hi(), Some(false));

    // Offline (a bounce), QUALITY LO and ULTRA off: ULTRA all the same.
    let mut bounce = Rig::new(ProcessMode::Offline, &[]);
    bounce.note_on(57);
    let y = bounce.render(16);
    assert!(rms(&y) > 1e-4, "silent");
    assert!(bounce.p.rendered_offline());
    assert_eq!(bounce.p.engine_ultra(), Some(true));
    assert_eq!(bounce.p.engine_quality_hi(), Some(true));
    // The QUALITY switch into ULTRA was the voices' own crossfade: the bounce's output never
    // steps further than its steady sawtooth's own edges.
    let steady = max_jump(&y[y.len() / 2..]);
    assert!(
        max_jump(&y) <= 1.5 * steady + 1e-3,
        "the offline switch stepped: {} vs {steady}",
        max_jump(&y)
    );
}

#[test]
fn bypass_fades_the_output_out_and_back_in_without_a_step() {
    let mut rig = Rig::new(ProcessMode::Offline, &[]);
    rig.note_on(45);
    let before = rig.render(24);
    let steady = max_jump(&before[before.len() / 2..]);
    let peak = before[before.len() / 2..]
        .iter()
        .fold(0.0f32, |m, &x| m.max(x.abs()));
    assert!(peak > 1e-3, "silent");
    assert_eq!(rig.p.bypass_gain(), 1.0);

    let fade = (BYPASS_FADE * f64::from(RATE)).ceil() as usize;
    rig.set("bypass", 1.0);
    let out = rig.render(8);
    // Within the fade: never louder than the line allows, never a step.
    for (k, &x) in out.iter().enumerate().take(fade) {
        let gain = 1.0 - (k + 1) as f32 / fade as f32;
        assert!(x.abs() <= gain * peak * 1.05 + 1e-4, "sample {k}: {x}");
    }
    assert!(max_jump(&out) <= 1.5 * steady + 1e-3, "the bypass stepped");
    // After it: silence, exactly.
    assert!(out[fade + 1..].iter().all(|&x| x == 0.0), "not silent");
    assert_eq!(rig.p.bypass_gain(), 0.0);

    rig.set("bypass", 0.0);
    let back = rig.render(8);
    for (k, &x) in back.iter().enumerate().take(fade) {
        let gain = (k + 1) as f32 / fade as f32;
        assert!(x.abs() <= gain * peak * 1.05 + 1e-4, "sample {k}: {x}");
    }
    assert!(max_jump(&back) <= 1.5 * steady + 1e-3, "the return stepped");
    assert!(rms(&back[fade..]) > 1e-4, "it did not come back");
    assert_eq!(rig.p.bypass_gain(), 1.0);
}

#[test]
fn a_macro_moves_the_knobs_assigned_to_it_and_nothing_else() {
    let render = |assign: bool, value: f32| {
        let mut rig = Rig::new(ProcessMode::Offline, &[("macro1", value)]);
        if assign {
            rig.p
                .ms20_params()
                .macro_patch
                .patch
                .assign(0, LfoModTarget::LpCut, -1.0)
                .unwrap();
        }
        rig.note_on(57);
        let y = rig.render(24);
        rms(&y[y.len() / 2..])
    };
    let open = render(false, 0.0);
    assert!(open > 1e-3, "silent");
    // Unassigned, the macro at 100 % changes nothing.
    let unassigned = render(false, 1.0);
    assert!(
        (unassigned - open).abs() <= 0.01 * open,
        "{unassigned} vs {open}"
    );
    // Assigned at 0 %, nothing either.
    let resting = render(true, 0.0);
    assert!((resting - open).abs() <= 0.01 * open, "{resting} vs {open}");
    // At 100 %, the low-pass closes all the way down.
    let closed = render(true, 1.0);
    assert!(
        closed < 0.5 * open,
        "the macro did not close the filter: {closed} vs {open}"
    );
}

#[test]
fn the_editor_s_wheels_reach_the_voices_and_a_midi_bend_after_them_wins() {
    let mut rig = Rig::new(ProcessMode::Realtime, &[]);
    rig.note_on(57);
    rig.render(2);
    assert_eq!(rig.p.shared_bend(), 0.0);
    let ui = rig.p.shared_ui().clone();
    ui.ui_bend.store(0.5f32.to_bits(), Ordering::Relaxed);
    rig.render(1);
    assert_eq!(rig.p.shared_bend(), 0.5);
    // A MIDI bend after the wheel moved is the bend until the wheel moves again.
    rig.c.push_event(NoteEvent::MidiPitchBend {
        timing: 0,
        channel: 0,
        value: 0.25,
    });
    rig.render(1);
    assert!(
        (rig.p.shared_bend() + 0.5).abs() < 1e-6,
        "{}",
        rig.p.shared_bend()
    );
    rig.render(1);
    assert!((rig.p.shared_bend() + 0.5).abs() < 1e-6);
    ui.ui_bend.store(0.0f32.to_bits(), Ordering::Relaxed);
    rig.render(1);
    assert_eq!(rig.p.shared_bend(), 0.0);
    // Garbage in the slot is ignored.
    ui.ui_bend.store(f32::NAN.to_bits(), Ordering::Relaxed);
    rig.render(1);
    assert_eq!(rig.p.shared_bend(), 0.0);
}
