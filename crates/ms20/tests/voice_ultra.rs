//! ULTRA ([`Voice::set_ultra`]): HI's REV 1 filter + VCA path held at four times the host's
//! rate. The rate is held while ULTRA is on and given back to HI's own choice when it is off,
//! the change never steps the output, the output stays finite, REV 2 and LO are untouched, and
//! the calls allocate nothing.
#![allow(clippy::field_reassign_with_default)]

use ms20::calibration::Calibration;
use ms20::hi::voice::{Voice, VoiceQuality};
use ms20_circuit::{Panel, panel::WaveformOne};

/// Allocations counted per thread (the tests run on several).
#[allow(unsafe_code)]
mod audit {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::cell::Cell;
    thread_local! {
        static COUNT: Cell<u64> = const { Cell::new(0) };
    }
    #[derive(Debug)]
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
    /// This thread's allocations so far.
    pub fn count() -> u64 {
        COUNT.with(|c| c.get())
    }
}
#[global_allocator]
static ALLOCATOR: audit::Allocator = audit::Allocator;

const RATE: f64 = 48_000.0;
const CAL: Calibration = Calibration::REFERENCE_2026_11_23;

/// A triangle through a dark low-pass (any step would stand out), the high-pass open.
fn smooth_panel() -> Panel {
    let mut p = Panel::default();
    p.high_pass.cutoff = 0.0;
    p.low_pass.cutoff = 0.55;
    p.low_pass.peak = 0.3;
    p.eg2.sustain = 1.0;
    p.eg2.release = 0.02;
    p.volume = 0.7;
    p.esp_gain = 0.0;
    p.waveform_one = WaveformOne::Triangle;
    p.mixer_one = 1.0;
    p.mixer_two = 0.0;
    p
}

fn voice(rev2: bool) -> Voice {
    let mut v = Voice::new(&smooth_panel(), &CAL, RATE).expect("voice");
    v.enable_rev2().expect("rev 2");
    v.set_switches(false, false, rev2);
    v.set_quality(VoiceQuality::Hi);
    v
}

fn max_jump(x: &[f64]) -> f64 {
    x.windows(2).fold(0.0, |m, w| m.max((w[1] - w[0]).abs()))
}

#[test]
fn ultra_holds_rev1_at_four_times_and_gives_the_choice_back() {
    let mut v = voice(false);
    assert!(!v.ultra());
    let mut buf = vec![0.0; 4_800];
    v.note_on(60);
    v.process_block(&mut buf).expect("settle");
    // This patch's high-pass is open: HI chooses twice the host's rate.
    assert!(
        !v.filters_at_four(),
        "HI chose four times for an open high-pass"
    );

    v.set_ultra(true);
    assert!(v.ultra());
    v.process_block(&mut buf).expect("ultra");
    assert!(v.filters_at_four(), "ULTRA did not reach four times");
    assert!(buf.iter().all(|x| x.is_finite()));
    // Asking again changes nothing.
    v.set_ultra(true);
    v.process_block(&mut buf).expect("ultra again");
    assert!(v.filters_at_four());

    v.set_ultra(false);
    v.process_block(&mut buf).expect("back to HI");
    assert!(!v.filters_at_four(), "HI did not take its own choice back");
    assert!(buf.iter().all(|x| x.is_finite()));
}

#[test]
fn ultra_switching_never_steps_the_output() {
    let mut steady = voice(false);
    let mut buf = vec![0.0; 12_000];
    steady.note_on(60);
    steady.process_block(&mut buf).expect("settle");
    steady.process_block(&mut buf).expect("steady");
    let steady_jump = max_jump(&buf);
    assert!(steady_jump > 0.0, "silent");

    let mut v = voice(false);
    v.note_on(60);
    v.process_block(&mut buf).expect("settle");
    let mut last = *buf.last().expect("buf");
    let mut worst = 0.0f64;
    let mut block = vec![0.0; 1_200];
    for on in [true, false, true, true, false] {
        v.set_ultra(on);
        v.process_block(&mut block).expect("switch");
        worst = worst.max((block[0] - last).abs()).max(max_jump(&block));
        last = *block.last().expect("block");
        assert!(block.iter().all(|x| x.is_finite()));
    }
    println!("steady largest step {steady_jump:.5} V, while switching {worst:.5} V");
    assert!(
        worst <= 1.5 * steady_jump + 1e-4,
        "click: {worst} V vs steady {steady_jump}"
    );
}

#[test]
fn ultra_leaves_rev2_and_lo_sounding_and_allocates_nothing() {
    for (rev2, quality) in [
        (true, VoiceQuality::Hi),
        (false, VoiceQuality::Lo),
        (false, VoiceQuality::Hi),
    ] {
        let mut v = voice(rev2);
        v.set_quality(quality);
        let mut buf = vec![0.0; 512];
        v.note_on(57);
        for _ in 0..8 {
            v.process_block(&mut buf).expect("warm");
        }
        let before = audit::count();
        for i in 0..40 {
            v.set_ultra(i % 3 != 0);
            let mut p = smooth_panel();
            p.low_pass.cutoff = 0.4 + 0.01 * f64::from(i);
            v.set_panel_realtime(&p).expect("panel");
            v.process_block(&mut buf).expect("block");
        }
        let allocs = audit::count() - before;
        assert_eq!(allocs, 0, "{allocs} allocations with ULTRA switching");
        assert!(buf.iter().all(|x| x.is_finite()));
        assert!(buf.iter().any(|x| x.abs() > 1e-4), "silent");
    }
}

#[test]
fn a_swapped_filter_path_keeps_ultra() {
    let p = smooth_panel();
    let mut v = voice(false);
    v.set_ultra(true);
    let next = Voice::build_filters(&CAL, RATE, &p, Default::default()).expect("path");
    let _old = v.swap_filters(next, &p).expect("swap");
    let mut buf = vec![0.0; 4_800];
    v.note_on(60);
    v.process_block(&mut buf).expect("after swap");
    assert!(v.filters_at_four(), "the swapped path lost ULTRA");
    assert!(buf.iter().all(|x| x.is_finite()));
}
