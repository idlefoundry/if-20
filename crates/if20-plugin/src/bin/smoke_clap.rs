//! Offline CLAP loader smoke test (no audio device opened):
//! Loads the supplied CLAP binary, checks parameters, MIDI rendering, live filter changes,
//! state recall, and clean shutdown, and benchmarks activation and steady rendering.

use clap_sys::audio_buffer::clap_audio_buffer;
use clap_sys::entry::clap_plugin_entry;
use clap_sys::events::{
    clap_event_header, clap_event_note, clap_event_param_value, clap_input_events,
    clap_output_events, CLAP_CORE_EVENT_SPACE_ID, CLAP_EVENT_NOTE_OFF, CLAP_EVENT_NOTE_ON,
    CLAP_EVENT_PARAM_VALUE,
};
#[cfg(target_os = "macos")]
use clap_sys::ext::gui::{
    clap_plugin_gui, CLAP_EXT_GUI, CLAP_WINDOW_API_COCOA as CLAP_WINDOW_API_HOST,
};
#[cfg(target_os = "windows")]
use clap_sys::ext::gui::{
    clap_plugin_gui, CLAP_EXT_GUI, CLAP_WINDOW_API_WIN32 as CLAP_WINDOW_API_HOST,
};
#[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
use clap_sys::ext::gui::{
    clap_plugin_gui, CLAP_EXT_GUI, CLAP_WINDOW_API_X11 as CLAP_WINDOW_API_HOST,
};
use clap_sys::ext::params::{
    clap_host_params, clap_param_clear_flags, clap_param_info, clap_param_rescan_flags,
    clap_plugin_params, CLAP_EXT_PARAMS,
};
use clap_sys::ext::render::{
    clap_plugin_render, CLAP_EXT_RENDER, CLAP_RENDER_OFFLINE, CLAP_RENDER_REALTIME,
};
use clap_sys::ext::state::{clap_plugin_state, CLAP_EXT_STATE};
use clap_sys::factory::plugin_factory::{clap_plugin_factory, CLAP_PLUGIN_FACTORY_ID};
use clap_sys::host::clap_host;
use clap_sys::id::clap_id;
use clap_sys::plugin::clap_plugin;
use clap_sys::process::{clap_process, CLAP_PROCESS_ERROR};
use clap_sys::stream::{clap_istream, clap_ostream};
use clap_sys::version::CLAP_VERSION;
use std::ffi::{c_void, CStr, CString};
use std::ptr;
use std::time::{Duration, Instant};

static HOST_PARAMS: clap_host_params = clap_host_params {
    rescan: Some(host_rescan),
    clear: Some(host_clear),
    request_flush: Some(host_noop),
};

unsafe extern "C" fn host_get_ext(_host: *const clap_host, id: *const i8) -> *const c_void {
    if !id.is_null() && CStr::from_ptr(id) == CLAP_EXT_PARAMS {
        ptr::from_ref(&HOST_PARAMS).cast()
    } else {
        ptr::null()
    }
}
unsafe extern "C" fn host_noop(_host: *const clap_host) {}
unsafe extern "C" fn host_rescan(_host: *const clap_host, _flags: clap_param_rescan_flags) {}
unsafe extern "C" fn host_clear(
    _host: *const clap_host,
    _param_id: clap_id,
    _flags: clap_param_clear_flags,
) {
}

struct VecOutStream {
    buf: Vec<u8>,
}
unsafe extern "C" fn vec_write(
    stream: *const clap_ostream,
    buffer: *const c_void,
    size: u64,
) -> i64 {
    let ctx = &mut *((*stream).ctx as *mut VecOutStream);
    let slice = std::slice::from_raw_parts(buffer as *const u8, size as usize);
    ctx.buf.extend_from_slice(slice);
    size as i64
}

struct SliceInStream<'a> {
    data: &'a [u8],
    pos: usize,
}
unsafe extern "C" fn slice_read(
    stream: *const clap_istream,
    buffer: *mut c_void,
    size: u64,
) -> i64 {
    let ctx = &mut *((*stream).ctx as *mut SliceInStream<'_>);
    let rem = ctx.data.len().saturating_sub(ctx.pos);
    let n = rem.min(size as usize);
    if n > 0 {
        ptr::copy_nonoverlapping(ctx.data.as_ptr().add(ctx.pos), buffer as *mut u8, n);
        ctx.pos += n;
    }
    n as i64
}

// The caller keeps the initialized plugin alive throughout each state call.
unsafe fn state_extension(plugin: *const clap_plugin) -> *const clap_plugin_state {
    let extension = ((*plugin).get_extension.unwrap())(plugin, CLAP_EXT_STATE.as_ptr())
        .cast::<clap_plugin_state>();
    assert!(!extension.is_null(), "missing CLAP_EXT_STATE");
    extension
}

unsafe fn save_state(plugin: *const clap_plugin) -> Vec<u8> {
    let extension = &*state_extension(plugin);
    let mut output = VecOutStream { buf: Vec::new() };
    let stream = clap_ostream {
        ctx: ptr::from_mut(&mut output).cast(),
        write: Some(vec_write),
    };
    assert!(
        (extension.save.unwrap())(plugin, &stream),
        "state.save failed"
    );
    output.buf
}

unsafe fn load_state(plugin: *const clap_plugin, bytes: &[u8]) {
    let extension = &*state_extension(plugin);
    let mut input = SliceInStream {
        data: bytes,
        pos: 0,
    };
    let stream = clap_istream {
        ctx: ptr::from_mut(&mut input).cast(),
        read: Some(slice_read),
    };
    assert!(
        (extension.load.unwrap())(plugin, &stream),
        "state.load failed"
    );
    assert_eq!(input.pos, bytes.len(), "state.load left unread bytes");
}

fn host() -> clap_host {
    clap_host {
        clap_version: CLAP_VERSION,
        host_data: ptr::null_mut(),
        name: c"smoke-host".as_ptr(),
        vendor: c"smoke-host".as_ptr(),
        url: c"smoke-host".as_ptr(),
        version: c"smoke-host".as_ptr(),
        get_extension: Some(host_get_ext),
        request_restart: Some(host_noop),
        request_process: Some(host_noop),
        request_callback: Some(host_noop),
    }
}

#[repr(C)]
struct EventList<'a> {
    events: &'a [RawEvent],
}

enum RawEvent {
    Note(clap_event_note),
    Param(clap_event_param_value),
}

unsafe extern "C" fn in_size(list: *const clap_input_events) -> u32 {
    let ctx = &*((*list).ctx as *const EventList<'_>);
    ctx.events.len() as u32
}

unsafe extern "C" fn in_get(list: *const clap_input_events, idx: u32) -> *const clap_event_header {
    let ctx = &*((*list).ctx as *const EventList<'_>);
    match &ctx.events[idx as usize] {
        RawEvent::Note(e) => &e.header,
        RawEvent::Param(e) => &e.header,
    }
}

unsafe extern "C" fn out_try_push(
    _list: *const clap_output_events,
    _event: *const clap_event_header,
) -> bool {
    true
}

fn note_ev(kind: u16, key: i16, vel: f64) -> RawEvent {
    RawEvent::Note(clap_event_note {
        header: clap_event_header {
            size: std::mem::size_of::<clap_event_note>() as u32,
            time: 0,
            space_id: CLAP_CORE_EVENT_SPACE_ID,
            type_: kind,
            flags: 0,
        },
        note_id: -1,
        port_index: 0,
        channel: 0,
        key,
        velocity: vel,
    })
}

fn param_ev(param_id: u32, value: f64) -> RawEvent {
    RawEvent::Param(clap_event_param_value {
        header: clap_event_header {
            size: std::mem::size_of::<clap_event_param_value>() as u32,
            time: 0,
            space_id: CLAP_CORE_EVENT_SPACE_ID,
            type_: CLAP_EVENT_PARAM_VALUE,
            flags: 0,
        },
        param_id,
        cookie: ptr::null_mut(),
        note_id: -1,
        port_index: -1,
        channel: -1,
        key: -1,
        value,
    })
}

const SAMPLE_RATE: f64 = 48_000.0;
const FRAMES: usize = 256;
const BENCH_BLOCKS: usize = 188; // 48,128 samples
const MAX_POLY_BUDGET_PCT: f64 = 75.0;
/// Set (to anything) on shared, virtualised machines (GitHub's hosted runners) whose CPU time
/// says nothing about the plug-in's real-time cost: the poly cases' budget is then measured and
/// printed but not enforced. Every other check still is. Owner and lab machines leave it unset.
/// The workspace's tests read the same variable for their wall-clock limits.
const NO_BUDGET_ENV: &str = "IF20_NO_TIMING_LIMITS";

struct RenderedBlock {
    elapsed: Duration,
    peak: f32,
    stereo_diff: f32,
    power: [f64; 2],
}

// The plug-in must be started and called from the host's audio thread.
unsafe fn render_block(
    plugin: &clap_plugin,
    events: &[RawEvent],
    steady_time: i64,
) -> RenderedBlock {
    let mut out_l = [f32::NAN; FRAMES];
    let mut out_r = [f32::NAN; FRAMES];
    let mut out_ptrs = [out_l.as_mut_ptr(), out_r.as_mut_ptr()];
    let mut out_buf = clap_audio_buffer {
        data32: out_ptrs.as_mut_ptr(),
        data64: ptr::null_mut(),
        channel_count: 2,
        latency: 0,
        constant_mask: 0,
    };
    // The instrument has no main input and advertises a stereo ESP sidechain.
    let [mut esp_l, mut esp_r] = [[0.0_f32; FRAMES]; 2];
    let mut esp_ptrs = [esp_l.as_mut_ptr(), esp_r.as_mut_ptr()];
    let esp_in = clap_audio_buffer {
        data32: esp_ptrs.as_mut_ptr(),
        data64: ptr::null_mut(),
        channel_count: 2,
        latency: 0,
        constant_mask: 0,
    };
    let out_events = clap_output_events {
        ctx: ptr::null_mut(),
        try_push: Some(out_try_push),
    };
    let mut list = EventList { events };
    let in_events = clap_input_events {
        ctx: (&mut list as *mut EventList<'_>).cast(),
        size: Some(in_size),
        get: Some(in_get),
    };
    let proc = clap_process {
        steady_time,
        frames_count: FRAMES as u32,
        transport: ptr::null(),
        audio_inputs: &esp_in,
        audio_outputs: &mut out_buf,
        audio_inputs_count: 1,
        audio_outputs_count: 1,
        in_events: &in_events,
        out_events: &out_events,
    };
    let start = Instant::now();
    let status = (plugin.process.unwrap())(plugin, &proc);
    let elapsed = start.elapsed();
    assert_ne!(
        status, CLAP_PROCESS_ERROR,
        "process failed at sample {steady_time}"
    );
    let mut power = [0.0; 2];
    let mut peak = 0.0f32;
    let mut stereo_diff = 0.0f32;
    for (i, (&l, &r)) in out_l.iter().zip(&out_r).enumerate() {
        assert!(
            l.is_finite() && r.is_finite(),
            "non-finite audio at sample {}",
            steady_time + i as i64
        );
        peak = peak.max(l.abs()).max(r.abs());
        stereo_diff = stereo_diff.max((l - r).abs());
        power[0] += f64::from(l).powi(2);
        power[1] += f64::from(r).powi(2);
    }
    RenderedBlock {
        elapsed,
        peak,
        stereo_diff,
        power,
    }
}

#[cfg(unix)]
unsafe fn open_lib(cpath: &CStr) -> *mut c_void {
    libc::dlopen(cpath.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL)
}

#[cfg(unix)]
unsafe fn get_sym(lib: *mut c_void, name: &CStr) -> *const c_void {
    libc::dlsym(lib, name.as_ptr()) as *const c_void
}

#[cfg(unix)]
unsafe fn close_lib(lib: *mut c_void) {
    libc::dlclose(lib);
}

#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryA(lp_lib_file_name: *const i8) -> *mut c_void;
    fn GetProcAddress(h_module: *mut c_void, lp_proc_name: *const i8) -> *const c_void;
    fn FreeLibrary(h_lib_module: *mut c_void) -> i32;
}

#[cfg(windows)]
unsafe fn open_lib(cpath: &CStr) -> *mut c_void {
    LoadLibraryA(cpath.as_ptr())
}

#[cfg(windows)]
unsafe fn get_sym(lib: *mut c_void, name: &CStr) -> *const c_void {
    GetProcAddress(lib, name.as_ptr())
}

#[cfg(windows)]
unsafe fn close_lib(lib: *mut c_void) {
    let _ = FreeLibrary(lib);
}

fn main() {
    let path = std::env::args()
        .nth(1)
        .expect("usage: smoke_clap <path-to-clap>");
    let cpath = CString::new(path.as_str()).unwrap();
    unsafe {
        let lib = open_lib(&cpath);
        assert!(!lib.is_null(), "failed to load CLAP library: {path}");

        let sym_name = CString::new("clap_entry").unwrap();
        let entry_ptr = get_sym(lib, &sym_name) as *const clap_plugin_entry;
        assert!(!entry_ptr.is_null(), "missing clap_entry symbol");
        let entry = &*entry_ptr;
        assert!(
            (entry.init.unwrap())(cpath.as_ptr()),
            "clap_entry.init failed"
        );

        let factory_ptr = (entry.get_factory.unwrap())(CLAP_PLUGIN_FACTORY_ID.as_ptr())
            as *const clap_plugin_factory;
        assert!(!factory_ptr.is_null(), "missing clap_plugin_factory");
        let factory = &*factory_ptr;
        let count = (factory.get_plugin_count.unwrap())(factory_ptr);
        assert_eq!(count, 1, "expected 1 plugin, got {count}");
        let desc = &*(factory.get_plugin_descriptor.unwrap())(factory_ptr, 0);
        let id = CStr::from_ptr(desc.id).to_str().unwrap();
        let name = CStr::from_ptr(desc.name).to_str().unwrap();
        println!("CLAP descriptor: id={id:?}, name={name:?}");
        assert_eq!(id, "com.idlefoundry.if-20");
        assert_eq!(name, "IF-20");

        let host = host();

        let t0 = Instant::now();
        let plugin_ptr: *const clap_plugin =
            (factory.create_plugin.unwrap())(factory_ptr, &host, desc.id);
        assert!(!plugin_ptr.is_null(), "create_plugin returned null");
        let plugin = &*plugin_ptr;
        assert!((plugin.init.unwrap())(plugin_ptr), "plugin.init failed");
        println!(
            "plugin created & initialized in {:.2} ms (non-blocking!)",
            t0.elapsed().as_secs_f64() * 1e3
        );

        // The first activation starts as soon as possible after init, with a fresh dylib cache.
        // The background warmer races the cold call just as it can in a real host.
        let activate = || {
            let start = Instant::now();
            assert!(
                (plugin.activate.unwrap())(plugin_ptr, SAMPLE_RATE, 64, FRAMES as u32),
                "activate failed"
            );
            start.elapsed().as_secs_f64() * 1e3
        };
        let cold_ms = activate();
        (plugin.deactivate.unwrap())(plugin_ptr);
        let warm_ms = activate();

        let params_ext = (plugin.get_extension.unwrap())(plugin_ptr, CLAP_EXT_PARAMS.as_ptr())
            as *const clap_plugin_params;
        assert!(!params_ext.is_null(), "missing CLAP_EXT_PARAMS");
        let pext = &*params_ext;
        let pcount = (pext.count.unwrap())(plugin_ptr);
        println!("parameter count: {pcount}");
        // 0.1.0's 120 (with Quality), Wave 3's 11 MIDI expression parameters and Wave 5's 8
        // (Ultra, six macros and the host's bypass).
        let expected =
            120 + if20_plugin::params::WAVE3_IDS.len() + if20_plugin::params::WAVE5_DEFAULTS.len();
        assert_eq!(expected, 139);
        assert_eq!(
            pcount as usize, expected,
            "expected {expected} IF-20 parameters"
        );
        let mut lp_cutoff_id = None;
        let mut ftype_id = None;
        let mut sync_id = None;
        let mut fm_id = None;
        let mut quality_id = None;
        let mut poly_id = None;
        let mut voices_id = None;
        for i in 0..pcount {
            let mut info: clap_param_info = std::mem::zeroed();
            assert!((pext.get_info.unwrap())(plugin_ptr, i, &mut info));
            let pname = CStr::from_ptr(info.name.as_ptr()).to_str().unwrap();
            let mut val = 0.0;
            assert!((pext.get_value.unwrap())(plugin_ptr, info.id, &mut val));
            if pname == "LPF Cutoff" {
                lp_cutoff_id = Some(info.id);
            } else if pname == "Filter Type" {
                ftype_id = Some(info.id);
            } else if pname == "VCO Sync" {
                sync_id = Some(info.id);
            } else if pname == "VCO FM" {
                fm_id = Some(info.id);
            } else if pname == "Quality" {
                assert_eq!((info.min_value, info.max_value, val), (0.0, 1.0, 0.0));
                let value_to_text = pext.value_to_text.unwrap();
                let mut label = [0; 16];
                for (value, expected) in [(0.0, "LO"), (1.0, "HI")] {
                    assert!(value_to_text(
                        plugin_ptr,
                        info.id,
                        value,
                        label.as_mut_ptr(),
                        label.len() as u32,
                    ));
                    assert_eq!(CStr::from_ptr(label.as_ptr()).to_str().unwrap(), expected);
                }
                quality_id = Some(info.id);
            } else if pname == "Poly" {
                poly_id = Some(info.id);
            } else if pname == "Voices" {
                voices_id = Some(info.id);
            }
            if i < 6 || pname.contains("Cutoff") || pname == "Volume" {
                println!(
                    "  param[{i:02}] id={:#x} name={pname:?} default={val:.2}",
                    info.id
                );
            }
        }
        let lp_cutoff_id = lp_cutoff_id.expect("LPF Cutoff param");
        let ftype_id = ftype_id.expect("Filter Type REV 2 param");
        let sync_id = sync_id.expect("Sync param");
        let fm_id = fm_id.expect("FM param");
        let quality_id = quality_id.expect("quality_hi CLAP param");
        let poly_id = poly_id.expect("Poly param");
        let voices_id = voices_id.expect("Voices param");

        // Verify CLAP_EXT_GUI is advertised (without creating/showing a window on screen).
        let gui_ext = (plugin.get_extension.unwrap())(plugin_ptr, CLAP_EXT_GUI.as_ptr())
            as *const clap_plugin_gui;
        assert!(!gui_ext.is_null(), "missing CLAP_EXT_GUI extension");
        let gext = &*gui_ext;
        assert!(
            (gext.is_api_supported.unwrap())(plugin_ptr, CLAP_WINDOW_API_HOST.as_ptr(), false),
            "Host embedded GUI API not supported"
        );
        let mut gw = 0u32;
        let mut gh = 0u32;
        assert!(
            (gext.get_size.unwrap())(plugin_ptr, &mut gw, &mut gh),
            "gui.get_size failed"
        );
        println!("CLAP_EXT_GUI: embedded GUI supported, size={gw}x{gh}");
        assert_eq!((gw, gh), (1480, 871));

        // The render extension: what the AUv2 wrapper's kAudioUnitProperty_OfflineRender and
        // the VST3 wrapper's offline process mode call, so a bounce switches to ULTRA.
        let render_ext = (plugin.get_extension.unwrap())(plugin_ptr, CLAP_EXT_RENDER.as_ptr())
            as *const clap_plugin_render;
        assert!(!render_ext.is_null(), "missing CLAP_EXT_RENDER extension");
        let rext = &*render_ext;
        assert!(
            !(rext.has_hard_realtime_requirement.unwrap())(plugin_ptr),
            "IF-20 must be able to render offline"
        );
        assert!(
            (rext.set.unwrap())(plugin_ptr, CLAP_RENDER_OFFLINE),
            "render.set(offline)"
        );
        assert!(
            (rext.set.unwrap())(plugin_ptr, CLAP_RENDER_REALTIME),
            "render.set(realtime)"
        );
        println!("CLAP_EXT_RENDER: offline and realtime both accepted");

        assert!(
            (plugin.start_processing.unwrap())(plugin_ptr),
            "start_processing failed"
        );

        let render_block =
            |events: Vec<RawEvent>, steady_time: i64| render_block(plugin, &events, steady_time);

        // Press C4 (MIDI 60) and pump blocks until the note has reached audible level.
        let mut sample_pos = 0i64;
        let mut first_sound_ms = None;
        let mut active_peak = 0.0f32;
        let warm_start = Instant::now();
        let first = render_block(vec![note_ev(CLAP_EVENT_NOTE_ON, 60, 0.8)], sample_pos);
        sample_pos += FRAMES as i64;
        active_peak = active_peak.max(first.peak);

        while warm_start.elapsed() < Duration::from_secs(30) {
            let block = render_block(vec![], sample_pos);
            sample_pos += FRAMES as i64;
            if block.peak > 0.02 {
                first_sound_ms = Some(warm_start.elapsed().as_secs_f64() * 1e3);
                active_peak = active_peak.max(block.peak);
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let sound_ms = first_sound_ms.expect("voice never produced audio within 30s");
        println!("first audio produced after {sound_ms:.1} ms of rendering");

        // Render 20 blocks (106 ms) of steady note, then sweep LP Cutoff down to 1.0 (zero wait!).
        for _ in 0..20 {
            let block = render_block(vec![], sample_pos);
            sample_pos += FRAMES as i64;
            active_peak = active_peak.max(block.peak);
        }
        // Instant real-time LP Cutoff sweep (no worker thread sleep!) over 10 blocks (~53 ms).
        let mut filtered_peak = 0.0f32;
        for blk in 0..10 {
            let evs = if blk == 0 {
                vec![param_ev(lp_cutoff_id, 0.1)]
            } else {
                vec![]
            };
            let block = render_block(evs, sample_pos);
            sample_pos += FRAMES as i64;
            if blk >= 5 {
                filtered_peak = filtered_peak.max(block.peak);
            }
        }
        assert!(
            filtered_peak < active_peak * 0.65,
            "instant LP cutoff sweep did not attenuate immediately: open={active_peak:.4} lp1={filtered_peak:.4}"
        );

        // Switch live to REV 2 (LM13600 OTA) + SYNC + FM and open LPF -> verify immediate audio!
        let mut rev2_peak = 0.0f32;
        for blk in 0..188 {
            let evs = if blk == 0 {
                vec![
                    param_ev(ftype_id, 1.0),
                    param_ev(sync_id, 1.0),
                    param_ev(fm_id, 1.0),
                    param_ev(lp_cutoff_id, 0.8),
                ]
            } else {
                vec![]
            };
            let block = render_block(evs, sample_pos);
            sample_pos += FRAMES as i64;
            rev2_peak = rev2_peak.max(block.peak);
        }
        assert!(
            rev2_peak > 0.05,
            "REV 2 + SYNC + FM hot-swap peak too low: {rev2_peak:.4}"
        );
        println!("REV 2 + SYNC + FM live hot-swap peak: {rev2_peak:.4}");

        // Release note and verify exponential EG2 decay (~1.17 s -> < 25% of peak, ~3.2 s -> silent).
        let _ = render_block(vec![note_ev(CLAP_EVENT_NOTE_OFF, 60, 0.0)], sample_pos);
        sample_pos += FRAMES as i64;
        let mut mid_tail_peak = 0.0f32;
        let mut end_tail_peak = 0.0f32;
        for blk in 0..600 {
            let block = render_block(vec![], sample_pos);
            sample_pos += FRAMES as i64;
            if (210..220).contains(&blk) {
                mid_tail_peak = mid_tail_peak.max(block.peak);
            }
            if blk >= 580 {
                end_tail_peak = end_tail_peak.max(block.peak);
            }
        }
        println!(
            "audio peaks: rev1_open={active_peak:.4}, rev1_lp1={filtered_peak:.4}, rev2_open={rev2_peak:.4}, tail_1.2s={mid_tail_peak:.4}, tail_3.2s={end_tail_peak:.5}"
        );
        assert!(active_peak > 0.05, "active peak too low: {active_peak}");
        assert!(
            mid_tail_peak < rev2_peak * 0.25,
            "release tail did not decay by 1.2s: tail={mid_tail_peak} vs rev2={rev2_peak}"
        );
        assert!(
            end_tail_peak < 0.005,
            "release tail did not reach silence by 3.2s: tail={end_tail_peak}"
        );

        // Play a 3-note POLY chord (C4-E4-G4) and verify TRUE STEREO spread (L != R)!
        let mut stereo_diff = 0.0f32;
        let mut chord_peak = 0.0f32;
        for blk in 0..30 {
            let evs = if blk == 0 {
                vec![
                    param_ev(ftype_id, 0.0),
                    param_ev(sync_id, 0.0),
                    param_ev(fm_id, 0.0),
                    param_ev(lp_cutoff_id, 0.72),
                    note_ev(CLAP_EVENT_NOTE_ON, 60, 0.9),
                    note_ev(CLAP_EVENT_NOTE_ON, 64, 0.9),
                    note_ev(CLAP_EVENT_NOTE_ON, 67, 0.9),
                ]
            } else {
                vec![]
            };
            let block = render_block(evs, sample_pos);
            sample_pos += FRAMES as i64;
            chord_peak = chord_peak.max(block.peak);
            stereo_diff = stereo_diff.max(block.stereo_diff);
        }
        println!("3-note POLY stereo chord: peak={chord_peak:.4}, max |L-R|={stereo_diff:.4}");
        assert!(
            chord_peak > 0.05,
            "POLY chord peak too low: {chord_peak:.4}"
        );
        assert!(
            stereo_diff > 0.01,
            "expected true stereo separation in POLY mode, got |L-R|={stereo_diff:.5}"
        );

        // The revision trim is calibrated against steady RMS. Keep the original peak guard
        // on the default quality and check steady RMS for both qualities on the same chord.
        for (quality, hi) in [("LO", 0.0), ("HI", 1.0)] {
            let mut peaks = [0.0_f32; 2];
            let mut power = [0.0; 2];
            for (rev, (peak, power)) in peaks.iter_mut().zip(&mut power).enumerate() {
                for blk in 0..30 {
                    let events = if blk == 0 {
                        vec![param_ev(quality_id, hi), param_ev(ftype_id, rev as f64)]
                    } else {
                        vec![]
                    };
                    let block = render_block(events, sample_pos);
                    sample_pos += FRAMES as i64;
                    if blk >= 10 {
                        *peak = peak.max(block.peak);
                        *power += block.power.iter().sum::<f64>();
                    }
                }
            }
            let [peak_r1, peak_r2] = peaks;
            assert!(
                peak_r1 > 0.05 && peak_r2 > 0.05,
                "{quality} level match is silent"
            );
            let peak_delta_db = 20.0 * (peak_r2 / peak_r1).log10();
            let [rms_r1, rms_r2] = power.map(|p| (p / (20 * FRAMES * 2) as f64).sqrt());
            let rms_delta_db = 20.0 * (rms_r2 / rms_r1).log10();
            println!("{quality} REV 1 vs REV 2 chord level match: RMS {rms_r1:.4} / {rms_r2:.4} ({rms_delta_db:+.2} dB), peaks {peak_r1:.4} / {peak_r2:.4} ({peak_delta_db:+.2} dB)");
            assert!(
                rms_delta_db.abs() < 3.0,
                "{quality} REV 1/2 RMS level mismatch: {rms_delta_db:+.2} dB"
            );
            if hi == 0.0 {
                assert!(
                    peak_delta_db.abs() < 3.0,
                    "{quality} REV 1/2 peak level mismatch: {peak_delta_db:+.2} dB"
                );
            }
        }

        // Release chord
        let _ = render_block(
            vec![
                note_ev(CLAP_EVENT_NOTE_OFF, 60, 0.0),
                note_ev(CLAP_EVENT_NOTE_OFF, 64, 0.0),
                note_ev(CLAP_EVENT_NOTE_OFF, 67, 0.0),
            ],
            sample_pos,
        );
        sample_pos += FRAMES as i64;
        // Let the previous chord release before timing the single-voice cases.
        for _ in 0..600 {
            render_block(vec![], sample_pos);
            sample_pos += FRAMES as i64;
        }

        println!("48 kHz activation       ms");
        println!("Cold                {cold_ms:7.3}");
        println!("Warm                {warm_ms:7.3}");
        let enforce_budget = std::env::var_os(NO_BUDGET_ENV).is_none();
        if enforce_budget {
            println!("CLAP process wall time against the 48 kHz real-time budget");
        } else {
            println!(
                "CLAP process wall time, NOT enforced ({NO_BUDGET_ENV} set: a shared machine)"
            );
        }
        println!("48 kHz rendering    µs/sample  % of 1 core");
        let cases = [
            ("LO REV 1", false, false, false),
            ("LO REV 2", false, true, false),
            ("HI REV 1", true, false, false),
            ("HI REV 2", true, true, false),
            ("LO POLY x10", false, false, true),
            ("HI POLY x10", true, false, true),
        ];
        let mut poly_audio = Vec::new();
        for (label, hi, rev2, poly) in cases {
            let mut events = vec![
                param_ev(quality_id, f64::from(u8::from(hi))),
                param_ev(ftype_id, f64::from(u8::from(rev2))),
                param_ev(poly_id, f64::from(u8::from(poly))),
                // NIH-plug CLAP represents the 2–10 detents as the stepped range 0–8.
                param_ev(voices_id, 8.0),
            ];
            if label == "LO REV 1" {
                events.push(note_ev(CLAP_EVENT_NOTE_ON, 60, 0.9));
            } else if label == "LO POLY x10" {
                events.push(note_ev(CLAP_EVENT_NOTE_OFF, 60, 0.0));
                for note in [41, 48, 52, 55, 57, 60, 64, 67, 71, 74] {
                    events.push(note_ev(CLAP_EVENT_NOTE_ON, note, 0.9));
                }
            }
            render_block(events, sample_pos);
            sample_pos += FRAMES as i64;
            for _ in 0..29 {
                render_block(vec![], sample_pos);
                sample_pos += FRAMES as i64;
            }

            let mut elapsed = Duration::ZERO;
            let mut stereo_diff = 0.0_f32;
            let mut power = [0.0; 2];
            for _ in 0..BENCH_BLOCKS {
                let block = render_block(vec![], sample_pos);
                sample_pos += FRAMES as i64;
                elapsed += block.elapsed;
                stereo_diff = stereo_diff.max(block.stereo_diff);
                power[0] += block.power[0];
                power[1] += block.power[1];
            }
            let samples = (BENCH_BLOCKS * FRAMES) as f64;
            let seconds_per_sample = elapsed.as_secs_f64() / samples;
            let budget_pct = seconds_per_sample * SAMPLE_RATE * 100.0;
            println!(
                "{label:<19} {:9.3}  {budget_pct:11.1}",
                seconds_per_sample * 1e6
            );
            let [rms_l, rms_r] = power.map(|p| (p / samples).sqrt());
            assert!(rms_l.min(rms_r) > 0.01, "{label} audio too quiet");
            if poly {
                assert!(!enforce_budget || budget_pct < MAX_POLY_BUDGET_PCT, "{label} exceeded {MAX_POLY_BUDGET_PCT}% of the real-time block budget ({budget_pct:.1}%)");
                assert!(stereo_diff > 0.01, "{label} stereo separation too low");
                poly_audio.push((label, rms_l, rms_r, stereo_diff));
            }
        }
        for (label, rms_l, rms_r, stereo_diff) in poly_audio {
            println!("{label}: RMS L={rms_l:.4}, R={rms_r:.4}, max |L-R|={stereo_diff:.4}");
        }

        // Verify CLAP_EXT_STATE save & load round-trip (params + cables + editor_width + active_drawer + lfo_patch + arp_records).
        let snapshot = save_state(plugin_ptr);
        assert!(
            snapshot.len() > 64,
            "saved state unexpectedly tiny: {}",
            snapshot.len()
        );
        let state_str = String::from_utf8_lossy(&snapshot);
        assert!(
            state_str.contains("cables"),
            "saved state missing persisted cables field"
        );
        assert!(
            state_str.contains("editor_width"),
            "saved state missing persisted editor_width"
        );
        assert!(
            state_str.contains("active_drawer"),
            "saved state missing persisted active_drawer"
        );
        assert!(
            state_str.contains("lfo_patch"),
            "saved state missing persisted lfo_patch"
        );
        assert!(
            state_str.contains("arp_records"),
            "saved state missing persisted arp_records"
        );
        assert!(
            state_str.contains("midi_map"),
            "saved state missing persisted midi_map"
        );
        assert!(
            state_str.contains("quality_hi"),
            "saved state missing quality_hi"
        );

        load_state(plugin_ptr, &snapshot);
        println!(
            "CLAP_EXT_STATE round-trip OK ({} bytes, includes cables & editor_width)",
            snapshot.len()
        );

        (plugin.stop_processing.unwrap())(plugin_ptr);
        (plugin.deactivate.unwrap())(plugin_ptr);
        (plugin.destroy.unwrap())(plugin_ptr);
        (entry.deinit.unwrap())();
        close_lib(lib);
        println!("SMOKE TEST PASSED CLEANLY!");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use if20_plugin::lfo::{LfoModTarget, LfoPatch, SavedLfoPatch};
    use if20_plugin::params::SavedCable;
    use nih_plug::wrapper::state::{ParamValue, PluginState};

    struct Instance(*const clap_plugin);

    impl Drop for Instance {
        fn drop(&mut self) {
            // SAFETY: the factory returned this unique instance and it was never activated.
            unsafe { ((*self.0).destroy.unwrap())(self.0) }
        }
    }

    fn decode_snapshot(bytes: &[u8]) -> PluginState {
        // NIH-plug prefixes its JSON payload with a little-endian u64 byte count.
        let (length, payload) = bytes.split_first_chunk::<8>().expect("state length prefix");
        assert_eq!(u64::from_le_bytes(*length), payload.len() as u64);
        serde_json::from_slice(payload).expect("saved host state")
    }

    #[test]
    fn host_state_round_trip_into_fresh_instance() {
        let host = host();
        let entry = &if20_plugin::clap_entry;

        // SAFETY: the host and entry outlive both instances and all callbacks are
        // synchronous on this test thread. Neither instance opens an editor or starts audio.
        unsafe {
            assert!((entry.init.unwrap())(c"if20.clap".as_ptr()));
            let factory = (entry.get_factory.unwrap())(CLAP_PLUGIN_FACTORY_ID.as_ptr())
                .cast::<clap_plugin_factory>();
            assert!(!factory.is_null(), "missing CLAP plugin factory");
            let new_instance = || {
                let plugin = ((*factory).create_plugin.unwrap())(
                    factory,
                    &host,
                    c"com.idlefoundry.if-20".as_ptr(),
                );
                assert!(!plugin.is_null(), "create_plugin returned null");
                let instance = Instance(plugin);
                assert!(((*plugin).init.unwrap())(plugin), "plugin.init failed");
                instance
            };

            let original = new_instance();
            let defaults = save_state(original.0);
            let mut fixture = decode_snapshot(&defaults);
            fixture
                .params
                .insert("lp_cut".into(), ParamValue::F32(3.25));
            fixture.params.insert("voices".into(), ParamValue::I32(4));
            fixture
                .params
                .insert("ftype".into(), ParamValue::Bool(true));
            let cables = vec![
                SavedCable {
                    from: "mg_tri".into(),
                    to: "pwm_in".into(),
                    color_idx: 2,
                },
                SavedCable {
                    from: "pink".into(),
                    to: "lp_cv".into(),
                    color_idx: 4,
                },
            ];
            let patch = LfoPatch::new();
            patch.assign(1, LfoModTarget::LpCut, -0.375).unwrap();
            patch.assign(3, LfoModTarget::JackFreq, 0.625).unwrap();
            let routing = patch.saved();
            fixture
                .fields
                .insert("cables".into(), serde_json::to_string(&cables).unwrap());
            fixture
                .fields
                .insert("lfo_patch".into(), serde_json::to_string(&routing).unwrap());

            let check_snapshot = |bytes: &[u8]| {
                let state = decode_snapshot(bytes);
                assert_eq!(state.params.len(), fixture.params.len(), "parameter count");
                for (id, expected) in &fixture.params {
                    assert_eq!(
                        serde_json::to_value(&state.params[id]).unwrap(),
                        serde_json::to_value(expected).unwrap(),
                        "host parameter {id}",
                    );
                }
                assert_eq!(
                    serde_json::from_str::<Vec<SavedCable>>(&state.fields["cables"]).unwrap(),
                    cables,
                    "patch cable order, endpoints, and colors",
                );
                assert_eq!(
                    serde_json::from_str::<SavedLfoPatch>(&state.fields["lfo_patch"]).unwrap(),
                    routing,
                    "LFO source slots, destinations, and signed depths",
                );
            };

            // Seed a non-default patch through the host, then save the live instance.
            let payload = serde_json::to_vec(&fixture).unwrap();
            let mut seed = (payload.len() as u64).to_le_bytes().to_vec();
            seed.extend_from_slice(&payload);
            load_state(original.0, &seed);
            let snapshot = save_state(original.0);
            check_snapshot(&snapshot);
            drop(original);

            let restored = new_instance();
            assert_eq!(save_state(restored.0), defaults, "fresh instance defaults");
            load_state(restored.0, &snapshot);
            check_snapshot(&save_state(restored.0));
            drop(restored);
            (entry.deinit.unwrap())();
        }
    }

    struct ProcessingPlugin<'a> {
        plugin: &'a clap_plugin,
    }

    impl Drop for ProcessingPlugin<'_> {
        fn drop(&mut self) {
            // This guard is created only after activation and start_processing succeed.
            unsafe {
                (self.plugin.stop_processing.unwrap())(self.plugin);
                (self.plugin.deactivate.unwrap())(self.plugin);
                (self.plugin.destroy.unwrap())(self.plugin);
                (if20_plugin::clap_entry.deinit.unwrap())();
            }
        }
    }

    unsafe fn find_param(plugin: &clap_plugin, params: &clap_plugin_params, name: &CStr) -> u32 {
        for index in 0..(params.count.unwrap())(plugin) {
            let mut info = std::mem::zeroed::<clap_param_info>();
            assert!((params.get_info.unwrap())(plugin, index, &mut info));
            if CStr::from_ptr(info.name.as_ptr()) == name {
                return info.id;
            }
        }
        panic!("missing parameter {name:?}");
    }

    #[test]
    fn held_note_responds_to_level_and_placement_automation_then_releases() {
        unsafe {
            // Use the linked export so cargo test can exercise the CLAP process callback
            // without a separately packaged plug-in binary or an audio device.
            let entry = &if20_plugin::clap_entry;
            assert!((entry.init.unwrap())(c"if20-process-test".as_ptr()));
            let factory = (entry.get_factory.unwrap())(CLAP_PLUGIN_FACTORY_ID.as_ptr())
                .cast::<clap_plugin_factory>()
                .as_ref()
                .expect("missing CLAP factory");
            let descriptor = (factory.get_plugin_descriptor.unwrap())(factory, 0)
                .as_ref()
                .expect("missing plug-in descriptor");
            let host = host();
            let plugin = (factory.create_plugin.unwrap())(factory, &host, descriptor.id)
                .as_ref()
                .expect("could not create plug-in");
            assert!((plugin.init.unwrap())(plugin), "plug-in init failed");
            let params = (plugin.get_extension.unwrap())(plugin, CLAP_EXT_PARAMS.as_ptr())
                .cast::<clap_plugin_params>()
                .as_ref()
                .expect("missing CLAP params");
            let level = find_param(plugin, params, c"Level");
            let placement = find_param(plugin, params, c"Placement");

            assert!((plugin.activate.unwrap())(
                plugin,
                SAMPLE_RATE,
                FRAMES as u32,
                FRAMES as u32
            ));
            assert!((plugin.start_processing.unwrap())(plugin));
            let _processing = ProcessingPlugin { plugin };

            let mut sample_pos = 0;
            let mut render = |events: &[RawEvent]| {
                let block = render_block(plugin, events, sample_pos);
                sample_pos += FRAMES as i64;
                block
            };
            let read_param = |id| {
                let mut value = f64::NAN;
                assert!((params.get_value.unwrap())(plugin, id, &mut value));
                value
            };

            render(&[note_ev(CLAP_EVENT_NOTE_ON, 60, 0.8)]);
            // Let the default patch reach sustain before comparing signal levels.
            for _ in 0..128 {
                render(&[]);
            }
            let baseline = render(&[]);
            assert!(baseline.peak > 0.02, "held note is too quiet for the test");
            assert!(baseline.peak < 0.95, "baseline is too close to clipping");
            assert_eq!(read_param(placement), 0.0, "expected Even placement");
            assert!(
                baseline.power[0] > 4.0 * baseline.power[1],
                "Even placement should pan the first polyphonic voice left"
            );

            let assert_held = |block: &RenderedBlock| {
                assert!(
                    block.peak > 0.001,
                    "audio dropped out while the note was held"
                );
            };

            // CLAP expresses continuous values as normalized floats. Level spans -30 to +12 dB.
            let level_minus_12_db = 18.0 / 42.0;
            assert_held(&render(&[param_ev(level, level_minus_12_db)]));
            assert!((read_param(level) - level_minus_12_db).abs() < 1e-6);
            // Eight blocks give the 8 ms level smoother time to settle.
            for _ in 0..8 {
                assert_held(&render(&[]));
            }
            let quieter = render(&[]);
            assert_held(&quieter);
            let gain = (quieter.power[0] / baseline.power[0]).sqrt();
            assert!(
                (0.18..0.34).contains(&gain),
                "expected roughly a -12 dB change on the held note, got a gain of {gain:.3}"
            );

            // Placement is stepped. Center moves the first voice to equal stereo gains.
            assert_held(&render(&[param_ev(placement, 1.0)]));
            assert_eq!(read_param(placement), 1.0, "expected Center placement");
            for _ in 0..12 {
                assert_held(&render(&[]));
            }
            let centered = render(&[]);
            assert_held(&centered);
            let stereo_ratio = centered.power[0] / centered.power[1];
            assert!(
                (0.95..1.05).contains(&stereo_ratio),
                "Center should balance the held note, got L/R power ratio {stereo_ratio:.3}"
            );

            render(&[note_ev(CLAP_EVENT_NOTE_OFF, 60, 0.0)]);
            // Check the last 20 blocks of the default release's 3.2-second tail.
            let mut tail_peak = 0.0_f32;
            for block in 0..600 {
                let peak = render(&[]).peak;
                if block >= 580 {
                    tail_peak = tail_peak.max(peak);
                }
            }
            assert!(
                tail_peak < centered.peak * 0.05,
                "note stayed audible after release: peak {tail_peak:.5} vs {:.5} held",
                centered.peak
            );
        }
    }
}
