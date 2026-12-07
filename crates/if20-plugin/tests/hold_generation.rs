//! A HOLD prepared for an engine `initialize` has since replaced never reaches the new one
//! (Gate B P1-4): the stale set is handed back to the worker unswapped, the new engine's HOLD
//! stays, and the audio thread neither allocates nor frees through it all.
//!
//! The sequence: EG2 HOLD to 80 % (its tables asked for and prepared, not yet swapped in), then
//! `initialize` at 10 % and `reset` as a host reactivating, then `process`.

#![allow(unsafe_code, clippy::unwrap_used)]

use if20_plugin::If20Test;
use nih_plug::context::process::TestProcessContext;
use nih_plug::prelude::*;
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

struct Counting;
static COUNTED: AtomicUsize = AtomicUsize::new(0);
thread_local! {
    static HERE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn count() {
    // (`try_with`: the thread's own locals may be gone while it exits.)
    if HERE.try_with(std::cell::Cell::get).unwrap_or(false) {
        COUNTED.fetch_add(1, Ordering::SeqCst);
    }
}

// SAFETY: forwards to the system allocator; only counts, on a thread that set `HERE`.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count();
        // SAFETY: the caller's contract is passed through.
        unsafe { System.alloc(layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        count();
        // SAFETY: as above.
        unsafe { System.alloc_zeroed(layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        count();
        // SAFETY: as above.
        unsafe { System.realloc(ptr, layout, new_size) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        count();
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

fn config() -> BufferConfig {
    BufferConfig {
        sample_rate: RATE,
        min_buffer_size: None,
        max_buffer_size: BLOCK as u32,
        process_mode: ProcessMode::Realtime,
    }
}

/// One block through `process`, its allocations and frees counted.
fn block(p: &mut If20Test, c: &mut TestProcessContext<If20Test>) {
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
    HERE.with(|h| h.set(true));
    p.process(&mut buffer, &mut aux, c);
    HERE.with(|h| h.set(false));
    drop(buffer);
    assert!(l.iter().chain(&r).all(|x| x.is_finite()));
}

/// EG2 HOLD's knob straight to `norm`, its smoother settled (as a host's activation does).
fn set_hold(p: &If20Test, c: &TestProcessContext<If20Test>, params: &Arc<dyn Params>, norm: f32) {
    assert!(c.automate(ptr(params, "eg2_hold"), norm));
    p.ms20_params().eg2_hold.smoothed.next_step(RATE as u32);
}

fn wait_ready(p: &If20Test) {
    let since = Instant::now();
    while !p.hold_ready() {
        assert!(
            since.elapsed() < Duration::from_secs(30),
            "the worker never prepared a hold"
        );
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn a_hold_prepared_before_initialize_never_reaches_the_new_engine() {
    let mut p = If20Test::default();
    let params = p.params();
    let mut c: TestProcessContext<If20Test> =
        TestProcessContext::new(params.clone(), RATE, ProcessMode::Realtime);
    c.reported.reserve(1 << 12);
    for (id, ptr, _) in params.param_map() {
        // SAFETY: `ptr` is one of `params`', alive here.
        let v = unsafe { ptr.unmodulated_normalized_value() };
        assert!(c.automate(ptr, v), "{id}");
    }
    assert!(p.initialize(&If20Test::AUDIO_IO_LAYOUTS[0], &config(), &mut Init));
    // (No `reset` yet: the first block asks for nothing but the 80 % below.)
    block(&mut p, &mut c);

    // HOLD to 80 %: asked for at the next block, prepared by the worker, left unswapped.
    set_hold(&p, &c, &params, 0.8);
    block(&mut p, &mut c);
    wait_ready(&p);
    let swaps = p.hold_swaps();

    // The host reactivates the plug-in at 10 %.
    set_hold(&p, &c, &params, 0.1);
    assert!(p.initialize(&If20Test::AUDIO_IO_LAYOUTS[0], &config(), &mut Init));
    p.reset();
    let fresh = p.table_holds().unwrap();
    assert!(fresh.windows(2).all(|w| w[0] == w[1]), "{fresh:?}");
    let at_ten = fresh[0];

    // The stale 80 % set is taken and handed back; the 10 % asked again by `reset` swaps in.
    COUNTED.store(0, Ordering::SeqCst);
    let since = Instant::now();
    while p.hold_swaps() == swaps {
        assert!(
            since.elapsed() < Duration::from_secs(30),
            "no swap after reset"
        );
        block(&mut p, &mut c);
        std::thread::sleep(Duration::from_millis(2));
    }
    for _ in 0..8 {
        block(&mut p, &mut c);
    }
    assert!(p.hold_stale() >= 1, "the 80 % set was never taken as stale");
    assert!(
        p.hold_swaps() > swaps,
        "the 10 % asked again after reset was never swapped in"
    );
    let holds = p.table_holds().unwrap();
    assert!(
        holds.iter().all(|&h| h == at_ten),
        "every voice must keep the new engine's 10 % HOLD ({at_ten}), not the stale 80 %: \
         {holds:?}"
    );
    let counted = COUNTED.load(Ordering::SeqCst);
    assert_eq!(
        counted, 0,
        "the audio thread allocated or freed {counted} times"
    );
}
