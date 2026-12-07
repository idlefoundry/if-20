//! The whole plug-in neither allocates nor frees on the audio thread: `Plugin::process` driven as
//! a host drives it, block after block, with polyphonic notes, EG2 HOLD automated (its prepared
//! hold rebuilt off the audio thread and swapped in), the modulation wheel, sustain, pitch bend,
//! channel and polyphonic aftertouch, MPE (per-note pitch bend, CC 74 timbre and pressure on
//! member channels after the MPE Configuration Message), the velocity curve, the patch cables
//! changed from the editor's side, and QUALITY switched between LO and HI. Counted by a global
//! allocator on the calling (audio) thread only; a failure names the first allocation's
//! backtrace.
//!
//! Wave 1's audit found `process()` boxing a `Panel` and sending it down an `mpsc` channel
//! whenever EG2 HOLD moved; this test fails on that and anything like it.

#![allow(unsafe_code, clippy::unwrap_used)]

use if20_plugin::params::SavedCable;
use if20_plugin::If20Test;
use nih_plug::context::process::TestProcessContext;
use nih_plug::prelude::*;
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;

struct Counting;
static ARMED: AtomicBool = AtomicBool::new(false);
static ALLOC_BYTES: AtomicUsize = AtomicUsize::new(0);
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static FREES: AtomicUsize = AtomicUsize::new(0);
static FIRST: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
thread_local! {
    static HERE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn count(counter: &AtomicUsize, bytes: usize) {
    if HERE.with(std::cell::Cell::get) && ARMED.swap(false, Ordering::SeqCst) {
        counter.fetch_add(1, Ordering::SeqCst);
        ALLOC_BYTES.fetch_add(bytes, Ordering::SeqCst);
        if let Ok(mut f) = FIRST.lock() {
            if f.is_none() {
                *f = Some(std::backtrace::Backtrace::force_capture().to_string());
            }
        }
        ARMED.store(true, Ordering::SeqCst);
    }
}

// SAFETY: forwards to the system allocator; only counts (and records a backtrace) while armed.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count(&ALLOCS, layout.size());
        // SAFETY: the caller's contract is passed through.
        unsafe { System.alloc(layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        count(&ALLOCS, layout.size());
        // SAFETY: as above.
        unsafe { System.alloc_zeroed(layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        count(&ALLOCS, new_size);
        // SAFETY: as above.
        unsafe { System.realloc(ptr, layout, new_size) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        count(&FREES, 0);
        // SAFETY: as above.
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static A: Counting = Counting;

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

fn cc(timing: u32, channel: u8, cc: u8, value: u8) -> NoteEvent<()> {
    NoteEvent::MidiCC {
        timing,
        channel,
        cc,
        value: f32::from(value) / 127.0,
    }
}

fn note(timing: u32, channel: u8, key: u8, on: bool, velocity: f32) -> NoteEvent<()> {
    if on {
        NoteEvent::NoteOn {
            timing,
            voice_id: None,
            channel,
            note: key,
            velocity,
        }
    } else {
        NoteEvent::NoteOff {
            timing,
            voice_id: None,
            channel,
            note: key,
            velocity: 0.0,
        }
    }
}

/// The MPE Configuration Message for a lower zone of `members` member channels (RPN 6 on
/// channel 1, data entry MSB), as a controller sends it.
fn mcm(c: &mut TestProcessContext<If20Test>, members: u8) {
    c.push_event(cc(0, 0, 101, 0));
    c.push_event(cc(0, 0, 100, 6));
    c.push_event(cc(0, 0, 6, members));
}

#[test]
fn process_neither_allocates_nor_frees_on_the_audio_thread() {
    let mut p = If20Test::default();
    let params = p.params();
    let config = BufferConfig {
        sample_rate: RATE,
        min_buffer_size: None,
        max_buffer_size: BLOCK as u32,
        process_mode: ProcessMode::Realtime,
    };
    assert!(p.initialize(&If20Test::AUDIO_IO_LAYOUTS[0], &config, &mut Init));
    p.reset();
    let mut c: TestProcessContext<If20Test> =
        TestProcessContext::new(params.clone(), RATE, ProcessMode::Realtime);
    c.reported.reserve(1 << 16);
    // Every smoother at its parameter's value, as a host's wrapper sets them on activation.
    for (id, ptr, _) in params.param_map() {
        // SAFETY: `ptr` is one of `params`', alive here.
        let v = unsafe { ptr.unmodulated_normalized_value() };
        assert!(c.automate(ptr, v), "{id}");
    }

    let eg2_hold = ptr(&params, "eg2_hold");
    let quality = ptr(&params, "quality_hi");
    let lp_cut = ptr(&params, "lp_cut");
    let velocity_curve = ptr(&params, "velocity_curve");
    let velocity_floor = ptr(&params, "velocity_floor");
    let bend_range = ptr(&params, "midi_bend_range");
    let pressure_mod = ptr(&params, "pressure_mod");
    let pressure_filter = ptr(&params, "pressure_filter");
    let timbre_filter = ptr(&params, "timbre_filter");
    let wheel_filter = ptr(&params, "wheel_filter");
    assert!(c.automate(velocity_curve, 0.8));
    assert!(c.automate(velocity_floor, 0.2));
    assert!(c.automate(bend_range, 0.5));
    assert!(c.automate(pressure_mod, 0.75));
    assert!(c.automate(pressure_filter, 0.75));
    assert!(c.automate(timbre_filter, 0.8));
    assert!(c.automate(wheel_filter, 0.7));

    let (mut l, mut r) = (vec![0.0f32; BLOCK], vec![0.0f32; BLOCK]);
    let mut side_l = vec![0.0f32; BLOCK];
    let mut side_r = vec![0.0f32; BLOCK];
    let mut sink = 0.0f32;
    let blocks = (2.0 * RATE) as usize / BLOCK;
    let mut first_counted = None;
    for b in 0..blocks {
        // Events and host automation are set up off the count, as a host's own thread
        // prepares them; only `process` is counted.
        let t = (b * 37 % BLOCK) as u32;
        match b % 16 {
            0 => {
                for (k, key) in [48u8, 52, 55, 59, 62].into_iter().enumerate() {
                    c.push_event(note(t, 0, key, true, 0.2 + 0.15 * k as f32));
                }
            }
            3 => c.push_event(cc(t, 0, 1, (b % 128) as u8)),
            4 => c.push_event(NoteEvent::MidiPitchBend {
                timing: t,
                channel: 0,
                value: (b % 100) as f32 / 100.0,
            }),
            5 => c.push_event(NoteEvent::MidiChannelPressure {
                timing: t,
                channel: 0,
                pressure: (b % 50) as f32 / 50.0,
            }),
            6 => c.push_event(NoteEvent::PolyPressure {
                timing: t,
                voice_id: None,
                channel: 0,
                note: 52,
                pressure: 0.6,
            }),
            7 => c.push_event(cc(t, 0, 64, if b % 32 == 7 { 127 } else { 0 })),
            8 => {
                for key in [48u8, 52, 55, 59, 62] {
                    c.push_event(note(t, 0, key, false, 0.0));
                }
            }
            9 => {
                // MPE: a lower zone, then notes on member channels with their own expression.
                mcm(&mut c, 15);
                for (ch, key) in [(1u8, 60u8), (2, 64), (3, 67)] {
                    c.push_event(NoteEvent::MidiPitchBend {
                        timing: t,
                        channel: ch,
                        value: 0.5,
                    });
                    c.push_event(note(t, ch, key, true, 0.7));
                }
            }
            10 => {
                for (ch, v) in [(1u8, 0.75f32), (2, 0.25), (3, 0.6)] {
                    c.push_event(NoteEvent::MidiPitchBend {
                        timing: t,
                        channel: ch,
                        value: v,
                    });
                    c.push_event(cc(t, ch, 74, (v * 127.0) as u8));
                    c.push_event(NoteEvent::MidiChannelPressure {
                        timing: t,
                        channel: ch,
                        pressure: v,
                    });
                }
            }
            12 => {
                for (ch, key) in [(1u8, 60u8), (2, 64), (3, 67)] {
                    c.push_event(note(t, ch, key, false, 0.0));
                }
                mcm(&mut c, 0);
            }
            13 => c.push_event(cc(t, 0, 123, 0)),
            _ => {}
        }
        // EG2 HOLD automated: every rebuild goes to the worker and comes back as a swap.
        if b % 6 == 1 && b < 12 * 6 {
            assert!(c.automate(eg2_hold, ((b / 6) % 11) as f32 / 10.0));
        }
        if b % 5 == 2 {
            assert!(c.automate(lp_cut, ((b * 7) % 100) as f32 / 100.0));
        }
        // QUALITY switched now and then (HI's exact solver every so often).
        if b % 40 == 20 {
            assert!(c.automate(quality, 1.0));
        }
        if b % 40 == 28 {
            assert!(c.automate(quality, 0.0));
        }
        // The editor patches a cable and takes it out again (its own thread, off the count).
        if b % 50 == 25 {
            p.ms20_params().cables.set_cables(vec![SavedCable {
                from: "mg_tri".into(),
                to: "lp_cv".into(),
                color_idx: 0,
            }]);
        }
        if b % 50 == 45 {
            p.ms20_params().cables.set_cables(Vec::new());
        }
        for (i, (sl, sr)) in side_l.iter_mut().zip(side_r.iter_mut()).enumerate() {
            let s = ((b * BLOCK + i) as f32 * 0.01).sin() * 0.3;
            *sl = s;
            *sr = -s;
        }

        let mut buffer = Buffer::default();
        let mut side = Buffer::default();
        // SAFETY: every slice is BLOCK long and outlives `process`.
        unsafe {
            buffer.set_slices(BLOCK, |s| {
                s.clear();
                s.push(&mut l);
                s.push(&mut r);
            });
            side.set_slices(BLOCK, |s| {
                s.clear();
                s.push(&mut side_l);
                s.push(&mut side_r);
            });
        }
        let mut inputs = [side];
        let mut aux = AuxiliaryBuffers {
            inputs: &mut inputs,
            outputs: &mut [],
        };

        HERE.with(|h| h.set(true));
        ARMED.store(true, Ordering::SeqCst);
        p.process(&mut buffer, &mut aux, &mut c);
        ARMED.store(false, Ordering::SeqCst);
        HERE.with(|h| h.set(false));
        if first_counted.is_none()
            && ALLOCS.load(Ordering::SeqCst) + FREES.load(Ordering::SeqCst) > 0
        {
            first_counted = Some(b);
        }
        drop(buffer);
        sink += l.iter().chain(&r).map(|x| x.abs()).sum::<f32>();
        assert!(l.iter().chain(&r).all(|x| x.is_finite()), "block {b}");
        // After each HOLD change, wait (off the count, as a host's audio thread would simply
        // carry on) until the worker has its tables ready, so that every change is swapped in
        // under the count at the next block.
        if b % 6 == 1 && b < 12 * 6 {
            let since = std::time::Instant::now();
            while !p.hold_ready() && since.elapsed() < std::time::Duration::from_secs(10) {
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
        }
    }
    assert!(sink > 0.0, "the plug-in made no sound");
    // The worker's round trips really happened under the count (each swap moved prepared
    // tables in and old ones back out).
    let swaps = p.hold_swaps();
    eprintln!("EG2 HOLD swaps under the count: {swaps}");
    assert!(swaps >= 10, "EG2 HOLD was swapped only {swaps} times");
    let allocs = ALLOCS.load(Ordering::SeqCst);
    let frees = FREES.load(Ordering::SeqCst);
    let bytes = ALLOC_BYTES.load(Ordering::SeqCst);
    let first = FIRST.lock().unwrap().clone().unwrap_or_default();
    assert!(
        allocs == 0 && frees == 0 && bytes == 0,
        "the audio thread allocated {bytes} B in {allocs} allocations and freed {frees} times \
         (first at block {first_counted:?}):\n{first}"
    );
}
