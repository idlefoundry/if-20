//! Circuit and real-time regressions using the public pitch and voice paths.

use ms20::calibration::Calibration;
use ms20::hi::{
    pitch::{PitchPath, portamento_tau},
    precomputed,
};
use ms20_circuit::{Panel, panel::WaveformTwo};
use std::sync::Once;

const OLD: Calibration = Calibration::REFERENCE_2026_11_06;
const NEW: Calibration = Calibration::REFERENCE_2026_11_23;

fn install_tables() {
    // Use the tables shipped with the plug-in to avoid solving the VCO maps in each test process.
    static TABLES: Once = Once::new();
    TABLES.call_once(|| {
        let tables = include_bytes!("../../if20-plugin/assets/ref_2026_11_23.bin");
        assert_eq!(
            precomputed::install(tables).expect("production VCO tables"),
            NEW
        );
    });
}

fn pitch_path(panel: &Panel, rate: f64) -> PitchPath {
    install_tables();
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
        static FREES: Cell<usize> = const { Cell::new(0) };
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
            let _ = FREES.try_with(|calls| calls.set(calls.get() + 1));
            // SAFETY: The original pointer and layout are passed back to System.
            unsafe { System.dealloc(ptr, layout) }
        }

        unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
            let _ = CALLS.try_with(|calls| calls.set(calls.get() + 1));
            // SAFETY: The caller supplies a System allocation and a valid new size.
            unsafe { System.realloc(ptr, layout, size) }
        }
    }

    pub fn counts() -> (usize, usize) {
        (count(), FREES.with(Cell::get))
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

/// With both LEVELs at zero, R90 and feedback R73 invert J13 at unity.
/// Replay the same envelope and filter CVs with that independent low-frequency limit.
#[test]
fn external_signal_reaches_the_filters_with_the_drawn_polarity() {
    use ms20::hi::{mixer::Mixer, patchbay::InJack, rev1};
    let mut p = Panel {
        mixer_one: 0.0,
        mixer_two: 0.0,
        volume: 0.8,
        ..Panel::default()
    };
    p.high_pass.cutoff = 0.0;
    p.low_pass.cutoff = 1.0;
    p.eg2.sustain = 1.0;
    let rate = 48000.0;
    install_tables();
    let mut v = ms20::Voice::new(&p, &NEW, rate).expect("voice");
    let mut reference = rev1::Path::on(
        NEW,
        rev1::Read::SignalOut,
        rate,
        rev1::Rate::Hi,
        &p,
        v.controls_now(),
        rev1::Options::DEFAULT,
    )
    .expect("filter reference");
    let bias = Mixer::new(&NEW, &p, rate).expect("mixer").dc(0.0, 0.0);
    v.note_on(60);
    let mut volts = [0.0; InJack::COUNT];
    let (mut err, mut energy) = (0.0, 0.0);
    for i in 0..8192 {
        let x = 0.25 * (std::f64::consts::TAU * 233.0 * f64::from(i) / rate).sin();
        volts[InJack::ExtIn as usize] = x;
        v.set_external_inputs(1 << InJack::ExtIn as u8, volts);
        let y = v.step().expect("voice step");
        reference.set_controls(v.controls_now()).expect("filter CV");
        let expected = reference.process(bias - x);
        energy += expected * expected;
        err += (y - expected).powi(2);
    }
    assert!(energy > 0.01 && energy.is_finite());
    let db = 10.0 * (err / energy).log10();
    eprintln!("J13 to SIGNAL OUT vs low-frequency limit {db:.5} dB");
    assert!(db < -50.0, "{db} dB");
}

#[test]
fn live_external_signal_is_bounded_and_heap_free() {
    use ms20::hi::patchbay::{InJack, OutJack, PatchMatrix};
    use std::hint::black_box;
    install_tables();
    let before = allocation::counts();
    let probe = black_box(Box::new(black_box(42_u64)));
    drop(black_box(probe));
    assert_eq!(allocation::counts(), (before.0 + 1, before.1 + 1));
    // Keep the default test short. The extended run adds 67,125,248 samples.
    let extra = if std::env::var_os("MS20_J13_ALL_BLOCKS").is_some() {
        4096
    } else {
        0
    };
    let mut out = [0.0; 4096];
    let mut feedback = PatchMatrix::new();
    feedback.connect(OutJack::SigOut, InJack::ExtIn);
    for rate in [44100., 48000., 96000., 192000.] {
        let mut p = Panel {
            volume: 0.5,
            ..Panel::default()
        };
        p.eg2.sustain = 1.0;
        let mut v = ms20::Voice::new_poly(&p, &NEW, rate).expect("voice");
        let mut volts = [0.0; InJack::COUNT];
        let before = allocation::counts();
        v.note_on(55);
        for quality in [ms20::VoiceQuality::Lo, ms20::VoiceQuality::Hi] {
            v.set_quality(quality);
            for (i, frames) in [1, 7, 16, 31, 64, 127, 128, 256, 512, 1024, 2048, 4096]
                .into_iter()
                .chain(1..=extra)
                .enumerate()
            {
                let k = i % 12;
                let input = [
                    f64::NAN,
                    f64::INFINITY,
                    f64::NEG_INFINITY,
                    f64::from_bits(1),
                    -f64::from_bits(1),
                    f64::MAX,
                    f64::MIN,
                    -15.,
                    15.,
                    -0.1,
                    0.33,
                    0.0,
                ][k];
                volts[InJack::ExtIn as usize] = input;
                v.set_external_inputs(1 << InJack::ExtIn as u8, volts);
                v.set_patch(if k % 2 == 0 {
                    feedback
                } else {
                    PatchMatrix::new()
                });
                if frames % 31 == 0 && i >= 12 {
                    v.set_external_inputs(0, [0.0; InJack::COUNT]);
                    v.set_patch(PatchMatrix::new());
                }
                v.set_drive_db(input);
                p.mixer_one = k as f64 / 11.0;
                p.mixer_two = 1.0 - p.mixer_one;
                v.set_panel_realtime(&p).expect("LEVEL sweep");
                v.process_block(&mut out[..frames]).expect("render");
                assert!(
                    out[..frames]
                        .iter()
                        .all(|y| y.is_finite() && !y.is_subnormal() && y.abs() < 30.0)
                );
            }
        }
        assert_eq!(allocation::counts(), before);
        assert_eq!(v.counters().total_caps(), 0, "{rate}");
        eprintln!(
            "{rate} Hz, {} blocks, zero allocations, frees and caps",
            2 * (12 + extra)
        );
    }
}

#[test]
fn external_signal_only_tracks_the_full_patchbay() {
    use ms20::hi::patchbay::{InJack, OutJack, PatchMatrix};
    use ms20_circuit::panel::WaveformOne;
    install_tables();
    let p = Panel {
        waveform_one: WaveformOne::Noise,
        mixer_one: 0.2,
        volume: 0.6,
        ..Panel::default()
    };
    let mut cable = PatchMatrix::new();
    cable.connect(OutJack::VcaOut, InJack::HpCv);
    cable.connect(OutJack::SigOut, InJack::ExtIn);
    cable.connect(OutJack::White, InJack::VcaIn);
    let mut volts = [0.0; InJack::COUNT];
    let bit = |jack: InJack| 1u32 << jack as u8;
    let overrides = bit(InJack::Eg1Trig) | bit(InJack::PwmIn) | bit(InJack::HzvIn);
    volts[InJack::PwmIn as usize] = 1.5;
    volts[InJack::HzvIn as usize] = 2.0;
    for rate in [44100., 48000., 96000., 192000.] {
        let mut direct = ms20::Voice::new_poly(&p, &NEW, rate).expect("voice");
        direct.note_on(55);
        direct.set_midi_controllers(0.25, 0.7);
        let mut routed = direct.clone();
        for i in 0..2048 {
            if i == 800 || i == 1400 {
                let q = if i == 800 {
                    ms20::VoiceQuality::Lo
                } else {
                    ms20::VoiceQuality::Hi
                };
                direct.set_quality(q);
                routed.set_quality(q);
            }
            if i == 1800 {
                direct.set_patch(cable);
                routed.set_patch(cable);
            }
            let mask = bit(InJack::ExtIn) | if i < 256 { overrides } else { 0 };
            volts[InJack::ExtIn as usize] = 0.15 * (0.07 * f64::from(i)).sin();
            direct.set_external_inputs(mask, volts);
            // A voltage on the unused S&H input forces normal patch routing.
            routed.set_external_inputs(mask | bit(InJack::ShIn), volts);
            let a = direct.step().expect("direct");
            let b = routed.step().expect("routed");
            assert_eq!(a.to_bits(), b.to_bits(), "{rate} sample {i}");
            for jack in [
                OutJack::SigOut,
                OutJack::Phones,
                OutJack::MgTri,
                OutJack::MgSq,
                OutJack::Eg1Out,
                OutJack::Eg1Rev,
                OutJack::Eg2Out,
                OutJack::Eg2Rev,
                OutJack::TrigOut,
                OutJack::White,
                OutJack::Pink,
                OutJack::KbdCv,
                OutJack::TrigSwOut,
                OutJack::Wheel,
                OutJack::VcaOut,
            ] {
                assert_eq!(
                    direct.jacks().get(jack).to_bits(),
                    routed.jacks().get(jack).to_bits(),
                    "{rate} sample {i} {jack:?}"
                );
            }
        }
    }
}
