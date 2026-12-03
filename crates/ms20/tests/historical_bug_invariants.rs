//! Circuit and real-time regressions using the public HI pitch path.

use ms20::calibration::Calibration;
use ms20::hi::{
    pitch::{PitchPath, portamento_tau},
    precomputed,
};
use ms20_circuit::{Panel, panel::WaveformTwo};
use std::sync::Once;

const OLD: Calibration = Calibration::REFERENCE_2026_11_06;
const NEW: Calibration = Calibration::REFERENCE_2026_11_23;

fn pitch_path(panel: &Panel, rate: f64) -> PitchPath {
    // Use the tables shipped with the plug-in to avoid solving the VCO maps in each test process.
    static TABLES: Once = Once::new();
    TABLES.call_once(|| {
        let tables = include_bytes!("../../if20-plugin/assets/ref_2026_11_23.bin");
        assert_eq!(
            precomputed::install(tables).expect("production VCO tables"),
            NEW
        );
    });
    PitchPath::new(panel, &NEW, rate)
        .expect("pitch path")
        .with_shapers(panel, &NEW, rate)
        .expect("prepared shapers")
}

// Count only on the rendering thread. Other tests and off-thread preparation may allocate.
#[allow(unsafe_code)]
mod allocation {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::cell::Cell;

    thread_local! {
        static CALLS: Cell<usize> = const { Cell::new(0) };
    }

    pub struct Allocator;

    // SAFETY: Every request is forwarded unchanged to System. The counter only updates a Cell.
    unsafe impl GlobalAlloc for Allocator {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            let _ = CALLS.try_with(|calls| calls.set(calls.get() + 1));
            // SAFETY: The caller supplies the layout required by GlobalAlloc.
            unsafe { System.alloc(layout) }
        }

        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            // SAFETY: The original pointer and layout are passed back to System.
            unsafe { System.dealloc(ptr, layout) }
        }

        unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
            let _ = CALLS.try_with(|calls| calls.set(calls.get() + 1));
            // SAFETY: The caller supplies a System allocation and a valid new size.
            unsafe { System.realloc(ptr, layout, size) }
        }
    }

    pub fn count() -> usize {
        CALLS.with(Cell::get)
    }
}

#[global_allocator]
static ALLOCATOR: allocation::Allocator = allocation::Allocator;

#[test]
fn vco1_triangle_resets_render_without_heap_allocation() {
    // 47192a4. Compare allocator counts only after the reset map and shapers are prepared.
    for rate in [44_100.0, 96_000.0] {
        let panel = Panel::default();
        let mut pitch = pitch_path(&panel, rate);
        for note in [57, 76, 88] {
            pitch.midi_note(note);
            for _ in 0..512 {
                pitch.tick_outputs();
            }

            let before = allocation::count();
            let mut resets = 0;
            let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
            for _ in 0..4096 {
                let triangle = pitch.tick_outputs()[0].triangle;
                assert!(triangle.is_finite(), "{rate} Hz, key {note}");
                low = low.min(triangle);
                high = high.max(triangle);
                resets += pitch.core(0).segment().count;
            }
            let allocations = allocation::count() - before;
            assert!(resets > 2 && high - low > 0.1, "{rate} Hz, key {note}");
            assert_eq!(allocations, 0, "{rate} Hz, key {note}, {resets} resets");
        }
    }
}

#[test]
fn portamento_retains_the_keyboard_capacitance_of_each_circuit_build() {
    // 03aecfd. The builds use 220 nF and 270 nF for C6 on the same charge path.
    // The ratio of RC time constants therefore stays fixed as the knob varies R.
    let mut previous = 0.0;
    for step in 0..=32 {
        let portamento = f64::from(step) / 32.0;
        let panel = Panel {
            portamento,
            ..Panel::default()
        };
        let older = portamento_tau(&panel, &OLD).expect("220 nF time constant");
        let newer = portamento_tau(&panel, &NEW).expect("270 nF time constant");
        let ratio = newer / older;
        assert!(
            older.is_finite() && older > previous,
            "portamento {portamento}: {older} s"
        );
        assert!(
            (ratio - 270.0 / 220.0).abs() < 1e-12,
            "portamento {portamento}: time constant ratio {ratio:.8}, expected 270/220"
        );
        previous = older;
    }
}

#[test]
fn switching_vco2_waveforms_opens_and_grounds_the_comparator_reference() {
    // 5fc0f4c. SW-4 closes a 0.1-ohm contact for Square and Ring, and opens it for Saw
    // and Pulse. Change the selector on a running oscillator and compare to its open state.
    for rate in [44_100.0, 96_000.0] {
        let mut panel = Panel {
            waveform_two: WaveformTwo::Pulse,
            ..Panel::default()
        };
        let mut pitch = pitch_path(&panel, rate);
        let reference = |pitch: &PitchPath| {
            pitch.shapers().expect("prepared shapers")[1]
                .comparator_levels()
                .0
        };
        let open = reference(&pitch);
        assert!(
            open.is_finite() && open.abs() > 0.01,
            "open reference {open}"
        );
        pitch.midi_note(72);
        for (wave, grounded) in [
            (WaveformTwo::Square, true),
            (WaveformTwo::Saw, false),
            (WaveformTwo::Ring, true),
            (WaveformTwo::Pulse, false),
        ] {
            panel.waveform_two = wave;
            pitch.set_panel(&panel).expect("live waveform switch");
            for _ in 0..127 {
                assert!(pitch.tick_outputs()[1].pulse.is_finite());
            }
            let volts = reference(&pitch);
            let expected = if grounded { 0.0 } else { open };
            assert!(
                (volts - expected).abs() < 0.0001,
                "{wave:?}: comparator reference {volts:.6} V, expected {expected:.6} V"
            );
        }
    }
}
