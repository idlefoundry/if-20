//! Regression tests for LO VCA closed-gate silence, voice deactivation, clean preset-switch
//! voice/envelope/filter reset (with zero RT heap allocations), and active-note timbral integrity.

#![allow(unsafe_code, clippy::unwrap_used)]

use if20_plugin::presets::{apply_preset_direct, FACTORY_PRESETS};
use if20_plugin::If20;
use nih_plug::context::process::TestProcessContext;
use nih_plug::prelude::*;
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;

struct Counting;
static ARMED: AtomicBool = AtomicBool::new(false);
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static ALLOC_BYTES: AtomicUsize = AtomicUsize::new(0);
static FREES: AtomicUsize = AtomicUsize::new(0);
thread_local! {
    static HERE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn record(counter: &AtomicUsize, bytes: usize) {
    if HERE.with(std::cell::Cell::get) && ARMED.swap(false, Ordering::SeqCst) {
        counter.fetch_add(1, Ordering::SeqCst);
        ALLOC_BYTES.fetch_add(bytes, Ordering::SeqCst);
        ARMED.store(true, Ordering::SeqCst);
    }
}

// SAFETY: delegates to System allocator; only counts on the armed test thread.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        record(&ALLOCS, layout.size());
        unsafe { System.alloc(layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        record(&ALLOCS, layout.size());
        unsafe { System.alloc_zeroed(layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        record(&ALLOCS, new_size);
        unsafe { System.realloc(ptr, layout, new_size) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        record(&FREES, 0);
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

struct Init;
impl InitContext<If20> for Init {
    fn plugin_api(&self) -> PluginApi {
        PluginApi::Clap
    }
    fn execute(&self, _: ()) {}
    fn set_latency_samples(&self, _: u32) {}
    fn set_current_voice_capacity(&self, _: u32) {}
}

const RATE: f32 = 48_000.0;
const BLOCK: usize = 512;

fn make_plugin() -> (If20, TestProcessContext<If20>) {
    let mut p = If20::default();
    let params = p.params();
    let config = BufferConfig {
        sample_rate: RATE,
        min_buffer_size: None,
        max_buffer_size: BLOCK as u32,
        process_mode: ProcessMode::Realtime,
    };
    assert!(p.initialize(&If20::AUDIO_IO_LAYOUTS[0], &config, &mut Init));
    p.reset();
    let mut c: TestProcessContext<If20> =
        TestProcessContext::new(params.clone(), RATE, ProcessMode::Realtime);
    c.reported.reserve(1 << 14);
    for (_, ptr, _) in params.param_map() {
        // SAFETY: `ptr` belongs to `params` which stays alive for this test.
        let v = unsafe { ptr.unmodulated_normalized_value() };
        assert!(c.automate(ptr, v));
    }
    (p, c)
}

fn param_ptr(params: &Arc<dyn Params>, id: &str) -> ParamPtr {
    params
        .param_map()
        .into_iter()
        .find(|(i, _, _)| i == id)
        .map(|(_, p, _)| p)
        .unwrap_or_else(|| panic!("missing parameter {id}"))
}

fn apply_factory_preset_to_plugin(
    p: &If20,
    c: &mut TestProcessContext<If20>,
    name: &str,
    quality_hi: bool,
    trigger_reset: bool,
) {
    let preset = FACTORY_PRESETS
        .iter()
        .find(|pr| pr.name == name)
        .unwrap_or_else(|| panic!("missing factory preset {name}"));
    let rec = apply_preset_direct(p.ms20_params(), preset);
    let params = p.params();
    for (id, norm) in rec.normalized {
        assert!(c.automate(param_ptr(&params, &id), norm), "{id}");
    }
    assert!(c.automate(
        param_ptr(&params, "quality_hi"),
        if quality_hi { 1.0 } else { 0.0 }
    ));
    if trigger_reset {
        p.shared_ui().request_preset_reset();
    }
}

fn note_ev(note: u8, on: bool) -> NoteEvent<()> {
    if on {
        NoteEvent::NoteOn {
            timing: 0,
            voice_id: None,
            channel: 0,
            note,
            velocity: 0.85,
        }
    } else {
        NoteEvent::NoteOff {
            timing: 0,
            voice_id: None,
            channel: 0,
            note,
            velocity: 0.0,
        }
    }
}

fn run_blocks(
    p: &mut If20,
    c: &mut TestProcessContext<If20>,
    blocks: usize,
    audit_allocs: bool,
) -> (f64, f64, Vec<f32>) {
    let mut l = vec![0.0f32; BLOCK];
    let mut r = vec![0.0f32; BLOCK];
    let mut mono = Vec::with_capacity(blocks * BLOCK);
    let mut sq_sum = 0.0f64;
    let mut peak = 0.0f64;
    let mut count = 0usize;

    for _ in 0..blocks {
        let mut buffer = Buffer::default();
        // SAFETY: slices are BLOCK long and outlive `process`.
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
        if audit_allocs {
            HERE.with(|h| h.set(true));
            ARMED.store(true, Ordering::SeqCst);
        }
        p.process(&mut buffer, &mut aux, c);
        if audit_allocs {
            ARMED.store(false, Ordering::SeqCst);
            HERE.with(|h| h.set(false));
        }
        drop(buffer);
        for (&sl, &sr) in l.iter().zip(&r) {
            assert!(sl.is_finite() && sr.is_finite());
            let fl = f64::from(sl);
            let fr = f64::from(sr);
            sq_sum += 0.5 * (fl * fl + fr * fr);
            peak = peak.max(fl.abs()).max(fr.abs());
            mono.push(0.5 * (sl + sr));
            count += 1;
        }
    }
    let rms = (sq_sum / count.max(1) as f64).sqrt();
    (rms, peak, mono)
}

fn dbfs(v: f64) -> f64 {
    if v <= 1e-15 {
        -300.0
    } else {
        20.0 * v.log10()
    }
}

#[test]
fn lo_chord_release_deactivates_all_voices_and_no_note_preset_sweep_stays_silent() {
    let (mut p, mut c) = make_plugin();
    apply_factory_preset_to_plugin(&p, &mut c, "Init Poly REV1", false, true);
    run_blocks(&mut p, &mut c, 8, false);

    let (idle_rms, idle_pk, _) = run_blocks(&mut p, &mut c, 16, false);
    eprintln!(
        "AFTER | LO | idle (no notes) | RMS={:.2} dBFS | peak={:.2} dBFS | active={}",
        dbfs(idle_rms),
        dbfs(idle_pk),
        p.active_voices()
    );
    assert!(
        idle_rms < 1e-5 && idle_pk < 1e-5,
        "LO idle not silent: rms={idle_rms}, peak={idle_pk}"
    );
    assert_eq!(p.active_voices(), 0);

    // Play a 4-note chord, hold ~213 ms, release, and advance silence (~2.13 s).
    for note in [60u8, 64, 67, 72] {
        c.push_event(note_ev(note, true));
    }
    let (chord_rms, _, _) = run_blocks(&mut p, &mut c, 20, false);
    assert!(
        chord_rms > 0.05 && p.active_voices() >= 4,
        "LO chord did not play: rms={chord_rms}, active={}",
        p.active_voices()
    );

    for note in [60u8, 64, 67, 72] {
        c.push_event(note_ev(note, false));
    }
    // Init Poly REV1 has eg2_release = 2.5 (~0.72 s RC tau); 5 V * exp(-t/0.72) < 1e-4 V at ~7.8 s.
    run_blocks(&mut p, &mut c, 850, false);
    let (rel_rms, rel_pk, _) = run_blocks(&mut p, &mut c, 16, false);
    eprintln!(
        "AFTER | LO | 4-note chord released (+9.1s) | RMS={:.2} dBFS | peak={:.2} dBFS | active={}",
        dbfs(rel_rms),
        dbfs(rel_pk),
        p.active_voices()
    );
    assert_eq!(
        p.active_voices(),
        0,
        "LO polyphonic voices stayed active after release: {}",
        p.active_voices()
    );
    assert!(
        rel_rms < 1e-5,
        "LO idle RMS after chord release was {rel_rms} ({:.2} dBFS)",
        dbfs(rel_rms)
    );

    // Switch live across presets with NO held notes (without even bumping preset_reset_gen,
    // proving LO closed-gate silence holds on its own, plus with preset_reset_gen).
    for trigger_reset in [false, true] {
        for name in [
            "Init Poly REV1",
            "Korg35 Acid",
            "Self-Osc Siren",
            "HPF Shimmer Wash",
            "Ring Mod Sci-Fi",
        ] {
            apply_factory_preset_to_plugin(&p, &mut c, name, false, trigger_reset);
            run_blocks(&mut p, &mut c, 20, false);
            let (sw_rms, sw_pk, _) = run_blocks(&mut p, &mut c, 16, false);
            if trigger_reset {
                eprintln!(
                    "AFTER | LO | no-note switch -> {name} | RMS={:.2} dBFS | peak={:.2} dBFS",
                    dbfs(sw_rms),
                    dbfs(sw_pk)
                );
            }
            assert!(
                sw_rms < 1e-5 && sw_pk < 1e-5,
                "LO no-note switch to {name} (reset={trigger_reset}) leaked: rms={sw_rms}, peak={sw_pk}"
            );
        }
    }
}

#[test]
fn preset_reset_silences_hanging_tails_in_lo_and_hi_with_zero_rt_allocs() {
    ALLOCS.store(0, Ordering::SeqCst);
    ALLOC_BYTES.store(0, Ordering::SeqCst);
    FREES.store(0, Ordering::SeqCst);

    for (mode_name, hi) in [("LO", false), ("HI", true)] {
        if hi {
            // Also verify HI idle + no-note preset sweep for before/after parity.
            let (mut p_hi, mut c_hi) = make_plugin();
            apply_factory_preset_to_plugin(&p_hi, &mut c_hi, "Init Poly REV1", true, true);
            run_blocks(&mut p_hi, &mut c_hi, 8, false);
            let (idle_rms, idle_pk, _) = run_blocks(&mut p_hi, &mut c_hi, 16, false);
            eprintln!(
                "AFTER | HI | idle (no notes) | RMS={:.2} dBFS | peak={:.2} dBFS",
                dbfs(idle_rms),
                dbfs(idle_pk)
            );
            assert!(idle_rms < 1e-5);
            for name in [
                "Init Poly REV1",
                "Korg35 Acid",
                "Self-Osc Siren",
                "HPF Shimmer Wash",
                "Ring Mod Sci-Fi",
            ] {
                apply_factory_preset_to_plugin(&p_hi, &mut c_hi, name, true, true);
                run_blocks(&mut p_hi, &mut c_hi, 20, false);
                let (sw_rms, sw_pk, _) = run_blocks(&mut p_hi, &mut c_hi, 16, false);
                eprintln!(
                    "AFTER | HI | no-note switch -> {name} | RMS={:.2} dBFS | peak={:.2} dBFS",
                    dbfs(sw_rms),
                    dbfs(sw_pk)
                );
                assert!(
                    sw_rms < 1e-5,
                    "HI no-note switch -> {name} leaked: rms={sw_rms}"
                );
            }
        }

        for src in [
            "HPF Shimmer Wash",
            "Lush REV2 Strings",
            "Ring Mod Sci-Fi",
            "Self-Osc Siren",
        ] {
            let (mut p, mut c) = make_plugin();
            apply_factory_preset_to_plugin(&p, &mut c, src, hi, true);
            c.push_event(note_ev(60, true));
            // Allow slow-attack pads (e.g. HPF Shimmer Wash, eg2_attack = 5.0) to bloom.
            run_blocks(&mut p, &mut c, 60, false);
            let (play_rms, _, _) = run_blocks(&mut p, &mut c, 20, false);
            assert!(
                play_rms > 0.005,
                "{mode_name} {src} note did not sound before switch: rms={play_rms}"
            );
            c.push_event(note_ev(60, false));
            run_blocks(&mut p, &mut c, 4, false);

            // Switch away to Init Poly REV1 and bump preset_reset_gen, auditing RT allocs.
            apply_factory_preset_to_plugin(&p, &mut c, "Init Poly REV1", hi, true);
            // Allow the 1.5 ms de-click fade (~72 samples) to finish within the first block.
            run_blocks(&mut p, &mut c, 2, true);
            let (tail_rms, tail_pk, _) = run_blocks(&mut p, &mut c, 16, true);
            eprintln!(
                "AFTER | {mode_name} | tail switch {src} -> Init Poly REV1 | RMS={:.2} dBFS | peak={:.2} dBFS | active={}",
                dbfs(tail_rms),
                dbfs(tail_pk),
                p.active_voices()
            );
            assert_eq!(p.active_voices(), 0);
            assert!(
                tail_rms < 1e-5 && tail_pk < 1e-5,
                "{mode_name} tail switch from {src} still rang: rms={tail_rms}, peak={tail_pk}"
            );

            // Also verify host reset() (as invoked by CLAP state.load) silences immediately.
            apply_factory_preset_to_plugin(&p, &mut c, src, hi, true);
            c.push_event(note_ev(60, true));
            run_blocks(&mut p, &mut c, 20, false);
            p.reset();
            let (rst_rms, rst_pk, _) = run_blocks(&mut p, &mut c, 8, true);
            assert!(
                rst_rms < 1e-5 && rst_pk < 1e-5,
                "{mode_name} host reset() left {src} ringing: rms={rst_rms}, peak={rst_pk}"
            );
        }
    }

    let allocs = ALLOCS.load(Ordering::SeqCst);
    let bytes = ALLOC_BYTES.load(Ordering::SeqCst);
    let frees = FREES.load(Ordering::SeqCst);
    eprintln!("AFTER | preset-reset RT alloc audit: {allocs}/{bytes}/{frees} (allocs/bytes/frees)");
    assert_eq!(
        (allocs, bytes, frees),
        (0, 0, 0),
        "RT heap allocations during preset reset: {allocs} allocs, {bytes} B, {frees} frees"
    );
}

#[test]
fn active_notes_across_presets_produce_full_rms_and_distinct_timbres() {
    let presets = [
        "Init Poly REV1",
        "Korg35 Acid",
        "HPF Shimmer Wash",
        "Lush REV2 Strings",
        "Ring Mod Sci-Fi",
        "Self-Osc Siren",
    ];
    let mut signatures: Vec<(&str, f64, f64)> = Vec::new();

    for name in presets {
        let (mut p, mut c) = make_plugin();
        apply_factory_preset_to_plugin(&p, &mut c, name, false, true);
        run_blocks(&mut p, &mut c, 4, false);
        c.push_event(note_ev(60, true));
        // Settle slow-attack pads, then measure steady C4 audio.
        run_blocks(&mut p, &mut c, 70, false);
        let (rms, peak, mono) = run_blocks(&mut p, &mut c, 25, false);
        // Zero-crossing rate (Hz) as a simple spectral brightness / timbral signature.
        let zc = mono
            .windows(2)
            .filter(|w| (w[0] < 0.0 && w[1] >= 0.0) || (w[0] >= 0.0 && w[1] < 0.0))
            .count();
        let zc_hz = (zc as f64 * f64::from(RATE)) / (2.0 * mono.len() as f64);
        eprintln!(
            "AFTER | LO active C4 | {name:20} | RMS={:.2} dBFS | peak={:.2} dBFS | ZCR={:.1} Hz",
            dbfs(rms),
            dbfs(peak),
            zc_hz
        );
        assert!(
            rms > 0.01,
            "preset {name} C4 RMS too quiet (muted?): {rms} ({:.2} dBFS)",
            dbfs(rms)
        );
        signatures.push((name, rms, zc_hz));
    }

    // Verify presets produce genuinely distinct spectral/timbral signatures (not identical).
    let mut distinct_pairs = 0usize;
    for i in 0..signatures.len() {
        for j in (i + 1)..signatures.len() {
            let rms_ratio =
                (signatures[i].1 / signatures[j].1).max(signatures[j].1 / signatures[i].1);
            let zc_diff = (signatures[i].2 - signatures[j].2).abs();
            if rms_ratio > 1.15 || zc_diff > 40.0 {
                distinct_pairs += 1;
            }
        }
    }
    assert!(
        distinct_pairs >= 10,
        "presets lack distinct timbral differences: {signatures:?}"
    );
}
