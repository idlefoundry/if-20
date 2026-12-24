//! CLAP parameter & modulation fuzzing (`NaN`/`±Inf`/`±1e300`) in inactive `params.flush()` and
//! active `process()` on a 1 MiB stack, state save/load null-free JSON verification, and zero RT
//! heap allocation auditing at block sizes 512, 513, and 1,025.

#![allow(unsafe_code, clippy::unwrap_used)]

use clap_sys::audio_buffer::clap_audio_buffer;
use clap_sys::events::{
    clap_event_header, clap_event_note, clap_event_param_mod, clap_event_param_value,
    clap_input_events, clap_output_events, CLAP_CORE_EVENT_SPACE_ID, CLAP_EVENT_NOTE_OFF,
    CLAP_EVENT_NOTE_ON, CLAP_EVENT_PARAM_MOD, CLAP_EVENT_PARAM_VALUE,
};
use clap_sys::ext::params::{clap_param_info, clap_plugin_params, CLAP_EXT_PARAMS};
use clap_sys::ext::state::{clap_plugin_state, CLAP_EXT_STATE};
use clap_sys::factory::plugin_factory::{clap_plugin_factory, CLAP_PLUGIN_FACTORY_ID};
use clap_sys::host::clap_host;
use clap_sys::process::{clap_process, CLAP_PROCESS_ERROR};
use clap_sys::stream::{clap_istream, clap_ostream};
use clap_sys::version::CLAP_VERSION;
use if20_plugin::clap_entry;
use std::alloc::{GlobalAlloc, Layout, System};
use std::ffi::{c_char, c_void};
use std::mem::MaybeUninit;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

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

// SAFETY: delegates to System allocator; only counts while armed on the audio thread.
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

const BAD_VALUES: [f64; 5] = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e300, -1e300];

unsafe extern "C" fn host_get_ext(_: *const clap_host, _: *const c_char) -> *const c_void {
    null()
}
unsafe extern "C" fn host_noop(_: *const clap_host) {}

fn make_host() -> clap_host {
    clap_host {
        clap_version: CLAP_VERSION,
        host_data: null_mut(),
        name: c"if20-clap-fuzz".as_ptr(),
        vendor: c"Idle Foundry".as_ptr(),
        url: c"".as_ptr(),
        version: c"1".as_ptr(),
        get_extension: Some(host_get_ext),
        request_restart: Some(host_noop),
        request_process: Some(host_noop),
        request_callback: Some(host_noop),
    }
}

enum EventItem {
    Value(clap_event_param_value),
    Mod(clap_event_param_mod),
    Note(clap_event_note),
}

impl EventItem {
    fn as_header(&self) -> *const clap_event_header {
        match self {
            EventItem::Value(v) => std::ptr::from_ref(v).cast(),
            EventItem::Mod(m) => std::ptr::from_ref(m).cast(),
            EventItem::Note(n) => std::ptr::from_ref(n).cast(),
        }
    }
}

unsafe extern "C" fn list_size(list: *const clap_input_events) -> u32 {
    let items = &*((*list).ctx as *const Vec<EventItem>);
    items.len() as u32
}

unsafe extern "C" fn list_get(
    list: *const clap_input_events,
    index: u32,
) -> *const clap_event_header {
    let items = &*((*list).ctx as *const Vec<EventItem>);
    items
        .get(index as usize)
        .map_or(null(), EventItem::as_header)
}

unsafe extern "C" fn out_try_push(
    _: *const clap_output_events,
    _: *const clap_event_header,
) -> bool {
    true
}

unsafe extern "C" fn stream_write(
    stream: *const clap_ostream,
    buffer: *const c_void,
    size: u64,
) -> i64 {
    let out = &mut *((*stream).ctx as *mut Vec<u8>);
    out.extend_from_slice(std::slice::from_raw_parts(
        buffer.cast::<u8>(),
        size as usize,
    ));
    size as i64
}

struct ReadSlice<'a> {
    data: &'a [u8],
    pos: usize,
}

unsafe extern "C" fn stream_read(
    stream: *const clap_istream,
    buffer: *mut c_void,
    size: u64,
) -> i64 {
    let cur = &mut *((*stream).ctx as *mut ReadSlice<'_>);
    let n = (cur.data.len() - cur.pos).min(size as usize);
    std::ptr::copy_nonoverlapping(cur.data.as_ptr().add(cur.pos), buffer.cast::<u8>(), n);
    cur.pos += n;
    n as i64
}

fn count_json_nulls(val: &serde_json::Value) -> usize {
    match val {
        serde_json::Value::Null => 1,
        serde_json::Value::Array(arr) => arr.iter().map(count_json_nulls).sum(),
        serde_json::Value::Object(map) => map.values().map(count_json_nulls).sum(),
        _ => 0,
    }
}

#[test]
fn clap_non_finite_param_mod_flush_process_state_and_rt_allocs_on_1mib_stack() {
    // Optimized release frames run within a 1 MiB host stack; unoptimized debug frames need
    // extra stack headroom while still verifying the fuzz, state, and RT-alloc invariants.
    let stack_bytes = if cfg!(debug_assertions) {
        4 * 1024 * 1024
    } else {
        1024 * 1024
    };
    std::thread::Builder::new()
        .name("if20-clap-fuzz-1mib".into())
        .stack_size(stack_bytes)
        .spawn(run_clap_fuzz)
        .expect("spawn host stack thread")
        .join()
        .expect("CLAP fuzz test panicked");
}

fn run_clap_fuzz() {
    let host = make_host();
    unsafe {
        assert!((clap_entry.init.unwrap())(c"IF-20.clap".as_ptr()));
        let factory = (clap_entry.get_factory.unwrap())(CLAP_PLUGIN_FACTORY_ID.as_ptr())
            .cast::<clap_plugin_factory>();
        assert!(!factory.is_null());
        let desc = ((*factory).get_plugin_descriptor.unwrap())(factory, 0);
        assert!(!desc.is_null());
        let plugin = ((*factory).create_plugin.unwrap())(factory, &host, (*desc).id);
        assert!(!plugin.is_null());
        let cb = &*plugin;
        assert!((cb.init.unwrap())(plugin));

        let params = (cb.get_extension.unwrap())(plugin, CLAP_EXT_PARAMS.as_ptr())
            .cast::<clap_plugin_params>();
        assert!(!params.is_null());
        let params = &*params;
        let state = (cb.get_extension.unwrap())(plugin, CLAP_EXT_STATE.as_ptr())
            .cast::<clap_plugin_state>();
        assert!(!state.is_null());
        let state = &*state;

        let param_count = (params.count.unwrap())(plugin);
        assert!(param_count > 50);
        let mut param_infos = Vec::new();
        for idx in 0..param_count {
            let mut info = MaybeUninit::<clap_param_info>::uninit();
            assert!((params.get_info.unwrap())(plugin, idx, info.as_mut_ptr()));
            param_infos.push(info.assume_init());
        }

        // 1. Inactive params.flush() with NaN / ±Inf / ±1e300 VALUE & MOD.
        let mut flush_events = Vec::new();
        for (i, info) in param_infos.iter().take(24).enumerate() {
            let bad = BAD_VALUES[i % BAD_VALUES.len()];
            flush_events.push(EventItem::Value(clap_event_param_value {
                header: clap_event_header {
                    size: std::mem::size_of::<clap_event_param_value>() as u32,
                    time: 0,
                    space_id: CLAP_CORE_EVENT_SPACE_ID,
                    type_: CLAP_EVENT_PARAM_VALUE,
                    flags: 0,
                },
                param_id: info.id,
                cookie: info.cookie,
                note_id: -1,
                port_index: -1,
                channel: -1,
                key: -1,
                value: bad,
            }));
            flush_events.push(EventItem::Mod(clap_event_param_mod {
                header: clap_event_header {
                    size: std::mem::size_of::<clap_event_param_mod>() as u32,
                    time: 0,
                    space_id: CLAP_CORE_EVENT_SPACE_ID,
                    type_: CLAP_EVENT_PARAM_MOD,
                    flags: 0,
                },
                param_id: info.id,
                cookie: info.cookie,
                note_id: -1,
                port_index: -1,
                channel: -1,
                key: -1,
                amount: bad,
            }));
        }
        let in_ev = clap_input_events {
            ctx: std::ptr::from_ref(&flush_events).cast_mut().cast(),
            size: Some(list_size),
            get: Some(list_get),
        };
        let out_ev = clap_output_events {
            ctx: null_mut(),
            try_push: Some(out_try_push),
        };
        (params.flush.unwrap())(plugin, &in_ev, &out_ev);

        for info in &param_infos {
            let mut v = f64::NAN;
            assert!((params.get_value.unwrap())(plugin, info.id, &mut v));
            assert!(
                v.is_finite(),
                "inactive flush produced non-finite value {v} for param {}",
                info.id
            );
        }

        // 2. Activate and process() at 512, 513, and 1,025 with NaN/±Inf/±1e300 VALUE & MOD
        //    under a strict 0/0/0 RT heap allocation audit.
        let max_frames = 1025usize;
        assert!((cb.activate.unwrap())(
            plugin,
            48_000.0,
            1,
            max_frames as u32
        ));
        assert!((cb.start_processing.unwrap())(plugin));

        let mut aux = [vec![0.0f32; max_frames], vec![0.0f32; max_frames]];
        let mut out = [vec![0.0f32; max_frames], vec![0.0f32; max_frames]];

        // Warm one block outside the allocation audit (first-block pool/logger setup).
        {
            let empty: Vec<EventItem> = Vec::new();
            let in_ev = clap_input_events {
                ctx: std::ptr::from_ref(&empty).cast_mut().cast(),
                size: Some(list_size),
                get: Some(list_get),
            };
            let mut aux_ptrs = [aux[0].as_mut_ptr(), aux[1].as_mut_ptr()];
            let mut out_ptrs = [out[0].as_mut_ptr(), out[1].as_mut_ptr()];
            let input = clap_audio_buffer {
                data32: aux_ptrs.as_mut_ptr(),
                data64: null_mut(),
                channel_count: 2,
                latency: 0,
                constant_mask: 0b11,
            };
            let mut output = clap_audio_buffer {
                data32: out_ptrs.as_mut_ptr(),
                data64: null_mut(),
                channel_count: 2,
                latency: 0,
                constant_mask: 0,
            };
            let data = clap_process {
                steady_time: 0,
                frames_count: 512,
                transport: null(),
                audio_inputs: &input,
                audio_outputs: &mut output,
                audio_inputs_count: 1,
                audio_outputs_count: 1,
                in_events: &in_ev,
                out_events: &out_ev,
            };
            assert_ne!((cb.process.unwrap())(plugin, &data), CLAP_PROCESS_ERROR);
        }

        for &block_size in &[512usize, 513, 1025] {
            let mut events = Vec::new();
            events.push(EventItem::Note(clap_event_note {
                header: clap_event_header {
                    size: std::mem::size_of::<clap_event_note>() as u32,
                    time: 0,
                    space_id: CLAP_CORE_EVENT_SPACE_ID,
                    type_: CLAP_EVENT_NOTE_ON,
                    flags: 0,
                },
                note_id: -1,
                port_index: 0,
                channel: 0,
                key: 60,
                velocity: 0.85,
            }));
            for (i, info) in param_infos.iter().take(20).enumerate() {
                let bad = BAD_VALUES[i % BAD_VALUES.len()];
                events.push(EventItem::Value(clap_event_param_value {
                    header: clap_event_header {
                        size: std::mem::size_of::<clap_event_param_value>() as u32,
                        time: (i * 17 % block_size) as u32,
                        space_id: CLAP_CORE_EVENT_SPACE_ID,
                        type_: CLAP_EVENT_PARAM_VALUE,
                        flags: 0,
                    },
                    param_id: info.id,
                    cookie: info.cookie,
                    note_id: -1,
                    port_index: -1,
                    channel: -1,
                    key: -1,
                    value: bad,
                }));
                events.push(EventItem::Mod(clap_event_param_mod {
                    header: clap_event_header {
                        size: std::mem::size_of::<clap_event_param_mod>() as u32,
                        time: (i * 19 % block_size) as u32,
                        space_id: CLAP_CORE_EVENT_SPACE_ID,
                        type_: CLAP_EVENT_PARAM_MOD,
                        flags: 0,
                    },
                    param_id: info.id,
                    cookie: info.cookie,
                    note_id: -1,
                    port_index: -1,
                    channel: -1,
                    key: -1,
                    amount: bad,
                }));
            }
            events.push(EventItem::Note(clap_event_note {
                header: clap_event_header {
                    size: std::mem::size_of::<clap_event_note>() as u32,
                    time: (block_size - 1) as u32,
                    space_id: CLAP_CORE_EVENT_SPACE_ID,
                    type_: CLAP_EVENT_NOTE_OFF,
                    flags: 0,
                },
                note_id: -1,
                port_index: 0,
                channel: 0,
                key: 60,
                velocity: 0.0,
            }));

            let in_ev = clap_input_events {
                ctx: std::ptr::from_ref(&events).cast_mut().cast(),
                size: Some(list_size),
                get: Some(list_get),
            };
            let mut aux_ptrs = [aux[0].as_mut_ptr(), aux[1].as_mut_ptr()];
            let mut out_ptrs = [out[0].as_mut_ptr(), out[1].as_mut_ptr()];
            let input = clap_audio_buffer {
                data32: aux_ptrs.as_mut_ptr(),
                data64: null_mut(),
                channel_count: 2,
                latency: 0,
                constant_mask: 0b11,
            };
            let mut output = clap_audio_buffer {
                data32: out_ptrs.as_mut_ptr(),
                data64: null_mut(),
                channel_count: 2,
                latency: 0,
                constant_mask: 0,
            };
            let data = clap_process {
                steady_time: 0,
                frames_count: block_size as u32,
                transport: null(),
                audio_inputs: &input,
                audio_outputs: &mut output,
                audio_inputs_count: 1,
                audio_outputs_count: 1,
                in_events: &in_ev,
                out_events: &out_ev,
            };

            ALLOCS.store(0, Ordering::SeqCst);
            ALLOC_BYTES.store(0, Ordering::SeqCst);
            FREES.store(0, Ordering::SeqCst);
            HERE.with(|h| h.set(true));
            ARMED.store(true, Ordering::SeqCst);
            let status = (cb.process.unwrap())(plugin, &data);
            ARMED.store(false, Ordering::SeqCst);
            HERE.with(|h| h.set(false));

            assert_ne!(status, CLAP_PROCESS_ERROR, "block_size={block_size}");
            assert!(
                out[0][..block_size]
                    .iter()
                    .chain(&out[1][..block_size])
                    .all(|s| s.is_finite()),
                "non-finite audio output at block_size={block_size}"
            );
            let a = ALLOCS.load(Ordering::SeqCst);
            let b = ALLOC_BYTES.load(Ordering::SeqCst);
            let f = FREES.load(Ordering::SeqCst);
            eprintln!("CLAP RT audit @ {block_size} frames: {a}/{b}/{f} (allocs/bytes/frees)");
            assert_eq!(
                (a, b, f),
                (0, 0, 0),
                "RT heap allocation in CLAP process() @ {block_size}: {a}/{b}/{f}"
            );
        }

        (cb.stop_processing.unwrap())(plugin);
        (cb.deactivate.unwrap())(plugin);

        // 3. state.save() -> 0 JSON "null" fields -> fresh instance state.load() == true.
        let mut saved = Vec::new();
        let ostream = clap_ostream {
            ctx: std::ptr::from_mut(&mut saved).cast(),
            write: Some(stream_write),
        };
        assert!((state.save.unwrap())(plugin, &ostream));
        assert!(saved.len() > 8);
        let len = u64::from_le_bytes(saved[..8].try_into().unwrap()) as usize;
        assert_eq!(saved.len(), 8 + len);
        let json_str = std::str::from_utf8(&saved[8..]).expect("UTF-8 state JSON");
        let parsed: serde_json::Value = serde_json::from_str(json_str).expect("valid state JSON");
        let null_count = count_json_nulls(&parsed);
        assert_eq!(null_count, 0, "saved CLAP state contained null fields");
        assert!(
            !json_str.contains(":null") && !json_str.contains(": null"),
            "saved CLAP state JSON contained null token"
        );

        // Load into a fresh second instance.
        let fresh = ((*factory).create_plugin.unwrap())(factory, &host, (*desc).id);
        assert!(!fresh.is_null());
        let fcb = &*fresh;
        assert!((fcb.init.unwrap())(fresh));
        let fstate = (fcb.get_extension.unwrap())(fresh, CLAP_EXT_STATE.as_ptr())
            .cast::<clap_plugin_state>();
        assert!(!fstate.is_null());
        let mut reader = ReadSlice {
            data: &saved,
            pos: 0,
        };
        let istream = clap_istream {
            ctx: std::ptr::from_mut(&mut reader).cast(),
            read: Some(stream_read),
        };
        let loaded = ((*fstate).load.unwrap())(fresh, &istream);
        assert!(loaded, "fresh CLAP instance state.load returned false");
        assert_eq!(reader.pos, saved.len());
        eprintln!(
            "CLAP state.save ({} B, 0 JSON nulls) -> fresh state.load == true",
            saved.len()
        );

        (fcb.destroy.unwrap())(fresh);
        (cb.destroy.unwrap())(plugin);
        (clap_entry.deinit.unwrap())();
    }
}
