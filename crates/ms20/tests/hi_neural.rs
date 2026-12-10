//! The SPICE-to-neural correctors (`hi::neural`, `docs/spice-neural.md`): no allocation in
//! `process`, `set_knobs` or a corrected HI path's `process` (counted, allocations and bytes);
//! no correction at rest (silence in, silence out); finite output within the bound `B` of the
//! model's own output for abusive inputs (NaN, infinities, huge values, knobs out of range); and
//! the corrected path only at the 48 kHz host it was trained for.

use ms20::calibration::Calibration;
use ms20::hi::neural::{Block, Corrector, NeuralPath};
use ms20::hi::rev1::Controls;
use ms20_circuit::Panel;
use ms20_circuit::circuit::Filters;

/// Allocations and bytes counted per thread (the tests run on several).
#[allow(unsafe_code)]
mod audit {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::cell::Cell;
    thread_local! {
        static COUNT: Cell<u64> = const { Cell::new(0) };
        static BYTES: Cell<u64> = const { Cell::new(0) };
    }
    #[derive(Debug)]
    pub struct Allocator;
    unsafe impl GlobalAlloc for Allocator {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            let _ = COUNT.try_with(|c| c.set(c.get() + 1));
            let _ = BYTES.try_with(|c| c.set(c.get() + layout.size() as u64));
            unsafe { System.alloc(layout) }
        }
        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            unsafe { System.dealloc(ptr, layout) }
        }
        unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
            let _ = COUNT.try_with(|c| c.set(c.get() + 1));
            let _ = BYTES.try_with(|c| c.set(c.get() + size as u64));
            unsafe { System.realloc(ptr, layout, size) }
        }
    }
    /// This thread's allocations and bytes so far.
    pub fn count() -> (u64, u64) {
        (COUNT.with(|c| c.get()), BYTES.with(|c| c.get()))
    }
}
#[global_allocator]
static ALLOCATOR: audit::Allocator = audit::Allocator;

const BLOCKS: [Block; 4] = [Block::Rev1, Block::Rev2, Block::EspAmp, Block::EspBpf];

#[test]
fn correctors_allocate_nothing_and_are_silent_at_rest() {
    for b in BLOCKS {
        let mut c = Corrector::new(b, [0.4, 0.7, 0.6, 0.9]);
        let before = audit::count();
        let mut peak: f64 = 0.0;
        for i in 0..48_000 {
            if i % 4800 == 0 {
                let f = i as f64 / 48_000.0;
                c.set_knobs([f, 1.0 - f, 0.5 * f, 0.9]);
            }
            let x = 0.7 * (i as f64 * 0.013).sin();
            peak = peak.max(c.process(x, 0.8 * x).abs());
        }
        c.reset();
        let mut rest: f64 = 0.0;
        for _ in 0..4800 {
            rest = rest.max(c.process(0.0, 0.0).abs());
        }
        let after = audit::count();
        assert_eq!(after, before, "{b:?}: allocations (count, bytes)");
        assert!(peak.is_finite() && peak > 0.0);
        assert!(rest < 1e-12, "{b:?}: {rest} V at rest");
    }
}

#[test]
fn correctors_are_bounded_under_abuse() {
    let bad = [
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        1e12,
        -1e12,
        30.0,
        -30.0,
        0.0,
    ];
    for b in BLOCKS {
        let bound = b.weights().bound;
        let mut c = Corrector::new(b, [f64::NAN, -5.0, 5.0, f64::INFINITY]);
        for &x in &bad {
            for &rt in &bad {
                for _ in 0..100 {
                    let y = c.process(x, rt);
                    let lim = if rt.is_nan() {
                        0.0
                    } else {
                        rt.clamp(-1e3, 1e3)
                    };
                    assert!(y.is_finite(), "{b:?}: {x} {rt} -> {y}");
                    assert!(
                        (y - lim).abs() <= bound * (1.0 + 1e-12),
                        "{b:?}: {x} {rt} -> {y}"
                    );
                }
            }
        }
    }
}

#[test]
fn corrected_paths_allocate_nothing_and_only_at_48_khz() {
    let mut p = Panel::default();
    (p.low_pass.cutoff, p.low_pass.peak) = (0.7, 0.9);
    p.volume = 1.0;
    for cal in [
        Calibration::REFERENCE_2026_11_23,
        Calibration::REFERENCE_2026_11_23.with_filters(Filters::Klm307),
    ] {
        let mut np = NeuralPath::on(cal, 48_000.0, &p, Controls::default()).expect("path");
        assert!(np.corrected());
        let before = audit::count();
        let mut peak: f64 = 0.0;
        for i in 0..24_000 {
            let y = np.process(0.5 * (2.0 * (i as f64 * 110.0 / 48_000.0).fract() - 1.0));
            assert!(y.is_finite());
            peak = peak.max(y.abs());
        }
        assert_eq!(audit::count(), before, "the corrected path allocated");
        assert!(peak > 0.01 && peak < 20.0, "{peak}");
        let other = NeuralPath::on(cal, 44_100.0, &p, Controls::default()).expect("path");
        assert!(
            !other.corrected(),
            "a corrector trained at 48 kHz ran at 44.1 kHz"
        );
    }
}
