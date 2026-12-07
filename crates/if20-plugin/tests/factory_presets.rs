//! The factory presets (`sounds/presets.toml`) as the plug-in plays them: every one parses, names
//! only real parameters and patchbay jacks, keeps 0.1.0's indices, and, chosen one after another
//! through the editor's own path (`presets::apply_preset` on a `ParamSetter`, the values reaching
//! the audio thread as a host's automation), plays finite audio while `process` allocates and
//! frees nothing. Counted by a global allocator on the calling (audio) thread only.

#![allow(unsafe_code, clippy::unwrap_used)]

use if20_plugin::presets::{
    apply_preset, filter_factory, init_preset, Preset, CATEGORIES, DETENT_IDS, DIAL_IDS,
    FACTORY_PRESETS, FACTORY_TOML, SWITCH_IDS,
};
use if20_plugin::user_presets::parse_factory;
use if20_plugin::If20Test;
use ms20::hi::patchbay::{InJack, OutJack};
use nih_plug::context::process::TestProcessContext;
use nih_plug::prelude::*;
use nih_plug::wrapper::state::PluginState;
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::{Arc, Mutex};

thread_local! {
    /// Bytes allocated or freed on this thread while `Some` (the audio thread's count).
    static BYTES: Cell<Option<usize>> = const { Cell::new(None) };
}

fn count_bytes(size: usize) {
    let _ = BYTES.try_with(|b| {
        if let Some(n) = b.get() {
            b.set(Some(n + size.max(1)));
        }
    });
}

struct Counting;
// SAFETY: The caller's allocator contract is forwarded unchanged to System.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count_bytes(layout.size());
        // SAFETY: forwarded.
        unsafe { System.alloc(layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        count_bytes(layout.size());
        // SAFETY: forwarded.
        unsafe { System.alloc_zeroed(layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        count_bytes(new_size);
        // SAFETY: forwarded.
        unsafe { System.realloc(ptr, layout, new_size) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        count_bytes(layout.size());
        // SAFETY: forwarded.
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

/// The editor's side: what a `ParamSetter` sets is kept, to reach the audio thread as the
/// host's automation does.
#[derive(Default)]
struct Gui {
    set: Mutex<Vec<(usize, f32)>>,
}

impl GuiContext for Gui {
    fn plugin_api(&self) -> PluginApi {
        PluginApi::Clap
    }
    fn request_resize(&self) -> bool {
        false
    }
    unsafe fn raw_begin_set_parameter(&self, _: ParamPtr) {}
    unsafe fn raw_set_parameter_normalized(&self, param: ParamPtr, normalized: f32) {
        let key = param_key(param);
        self.set.lock().unwrap().push((key, normalized));
    }
    unsafe fn raw_end_set_parameter(&self, _: ParamPtr) {}
    fn get_state(&self) -> PluginState {
        unimplemented!("the presets never read the state")
    }
    fn set_state(&self, _: PluginState) {
        unimplemented!("the presets never set the state")
    }
}

/// A parameter's identity across threads (its address).
fn param_key(p: ParamPtr) -> usize {
    match p {
        ParamPtr::FloatParam(x) => x as usize,
        ParamPtr::IntParam(x) => x as usize,
        ParamPtr::BoolParam(x) => x as usize,
        ParamPtr::EnumParam(x) => x as usize,
    }
}

const RATE: f32 = 48_000.0;
const BLOCK: usize = 256;
/// How long each preset plays: long enough for the slowest pad's attack to speak.
const SECONDS: f32 = 1.5;

#[test]
fn the_factory_file_parses_whole_with_42_or_more_presets() {
    let parsed = parse_factory(FACTORY_TOML).unwrap();
    assert!(parsed.len() >= 42, "{} presets", parsed.len());
    assert_eq!(parsed.len(), FACTORY_PRESETS.len());
    for (a, b) in parsed.iter().zip(FACTORY_PRESETS.iter()) {
        assert_eq!(a, b);
    }
    // Every category has presets; every preset names real parameters and jacks.
    for c in CATEGORIES {
        assert!(!filter_factory(Some(c), "").is_empty(), "{c}");
    }
    for p in FACTORY_PRESETS.iter() {
        for id in p.knobs.keys() {
            assert!(DIAL_IDS.contains(&id.as_str()), "{}: {id}", p.name);
        }
        for id in p.detents.keys() {
            assert!(DETENT_IDS.contains(&id.as_str()), "{}: {id}", p.name);
        }
        for id in p.switches.keys() {
            assert!(SWITCH_IDS.contains(&id.as_str()), "{}: {id}", p.name);
        }
        for c in &p.cables {
            assert!(
                OutJack::from_id(&c.from).is_some(),
                "{}: {}",
                p.name,
                c.from
            );
            assert!(InJack::from_id(&c.to).is_some(), "{}: {}", p.name, c.to);
        }
    }
    // 0.1.0 saved its preset as an index: its 24 keep their places.
    assert_eq!(FACTORY_PRESETS[0].name, "Init Poly REV1");
    assert_eq!(FACTORY_PRESETS[2].name, "Korg35 Acid");
    assert_eq!(FACTORY_PRESETS[23].name, "Self-Osc Siren");
}

#[test]
fn every_factory_preset_switches_with_nothing_allocated_and_plays_finite_audio() {
    let mut p = If20Test::default();
    let params = p.params();
    let ms20 = p.ms20_params().clone();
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
    let by_key: Vec<(usize, ParamPtr)> = params
        .param_map()
        .into_iter()
        .map(|(_, ptr, _)| (param_key(ptr), ptr))
        .collect();
    let gui = Arc::new(Gui::default());
    let gui_dyn: Arc<dyn GuiContext> = gui.clone();
    let setter = ParamSetter::new(gui_dyn.as_ref());

    let (mut l, mut r) = (vec![0.0f32; BLOCK], vec![0.0f32; BLOCK]);
    let blocks = (SECONDS * RATE) as usize / BLOCK;
    let mut list: Vec<Preset> = FACTORY_PRESETS.to_vec();
    // And back to the start: the last preset's cables, LFOs and arpeggio give way to Init's.
    list.push(init_preset());
    let mut quiet = Vec::new();
    for preset in &list {
        // The editor's thread: the preset applied, its values handed to the host.
        apply_preset(&ms20, &setter, preset);
        let set: Vec<(usize, f32)> = std::mem::take(&mut *gui.set.lock().unwrap());
        assert!(set.len() > 60, "{}: {} values set", preset.name, set.len());
        for (key, v) in set {
            let ptr = by_key.iter().find(|(k, _)| *k == key).unwrap().1;
            assert!(c.automate(ptr, v), "{}", preset.name);
        }
        assert_eq!(ms20.cables.snapshot(), preset.cables, "{}", preset.name);

        let mut peak = 0.0f32;
        for b in 0..blocks {
            match b {
                0 => {
                    for key in [48u8, 55, 60, 64] {
                        c.push_event(NoteEvent::NoteOn {
                            timing: 0,
                            voice_id: None,
                            channel: 0,
                            note: key,
                            velocity: 0.8,
                        });
                    }
                }
                _ if b + 1 == blocks => {
                    for key in [48u8, 55, 60, 64] {
                        c.push_event(NoteEvent::NoteOff {
                            timing: 0,
                            voice_id: None,
                            channel: 0,
                            note: key,
                            velocity: 0.0,
                        });
                    }
                }
                _ => {}
            }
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
            BYTES.set(Some(0));
            p.process(&mut buffer, &mut aux, &mut c);
            let bytes = BYTES.replace(None).unwrap();
            drop(buffer);
            assert_eq!(
                bytes, 0,
                "{}: block {b} allocated or freed on the audio thread",
                preset.name
            );
            for x in l.iter().chain(&r) {
                assert!(x.is_finite(), "{}: block {b} not finite", preset.name);
                peak = peak.max(x.abs());
            }
        }
        if peak < 0.02 {
            quiet.push(format!("{} ({peak:.2e})", preset.name));
        }
        eprintln!("{:<24} peak {peak:.3}", preset.name);
    }
    assert!(quiet.is_empty(), "silent presets: {quiet:?}");
}
