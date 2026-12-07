//! Sample-accurate automation (Wave 3): a host's parameter change lands at its own sample, not at
//! the start of the block it comes in. Driven through the plug-in's CLAP entry as a host drives
//! it: two identical instances play the same notes; one gets a LEVEL change at sample 600 of a
//! 1024-sample block. Their outputs must part within one control chunk of sample 600: nih-plug
//! splits the block at the change, and IF-20 steps its smoothers, panel and drift once per
//! 32-sample control chunk ([`CONTROL_CHUNK`], 0.67 ms at 48 kHz), so the chunk the split shortens
//! (576 to 600 here, against 576 to 608 unsplit) is computed on a slightly different grid. (With
//! `SAMPLE_ACCURATE_AUTOMATION` off, nih-plug applies the change at the block's start and the
//! outputs part at sample 0.)
//!
//! A known limit of plugin-kit's nih-plug (`wrapper/clap/wrapper.rs`,
//! `handle_in_events_until`): the block's *first* event is applied at once, whatever its time,
//! and only the events after it can split the block. A block whose only event is one parameter
//! change therefore still has it at sample 0; `a_lone_parameter_change_lands_at_its_own_sample`
//! (ignored) shows it, for the kit's fix.

#![allow(unsafe_code, clippy::unwrap_used)]

use clap_sys::audio_buffer::clap_audio_buffer;
use clap_sys::events::{
    clap_event_header, clap_event_note, clap_event_param_value, clap_input_events,
    clap_output_events, CLAP_CORE_EVENT_SPACE_ID, CLAP_EVENT_NOTE_ON, CLAP_EVENT_PARAM_VALUE,
};
use clap_sys::ext::params::{clap_param_info, clap_plugin_params, CLAP_EXT_PARAMS};
use clap_sys::ext::render::{clap_plugin_render, CLAP_EXT_RENDER, CLAP_RENDER_OFFLINE};
use clap_sys::factory::plugin_factory::{clap_plugin_factory, CLAP_PLUGIN_FACTORY_ID};
use clap_sys::host::clap_host;
use clap_sys::plugin::clap_plugin;
use clap_sys::process::{clap_process, CLAP_PROCESS_ERROR};
use clap_sys::version::CLAP_VERSION;
use if20_plugin::CONTROL_CHUNK;
use std::ffi::{c_void, CStr};
use std::ptr;

const RATE: f64 = 48_000.0;
const FRAMES: usize = 1024;
const AT: u32 = 600;

unsafe extern "C" fn host_get_ext(_: *const clap_host, _: *const i8) -> *const c_void {
    ptr::null()
}
unsafe extern "C" fn host_noop(_: *const clap_host) {}

fn host() -> clap_host {
    clap_host {
        clap_version: CLAP_VERSION,
        host_data: ptr::null_mut(),
        name: c"sample-accurate-test".as_ptr(),
        vendor: c"sample-accurate-test".as_ptr(),
        url: c"sample-accurate-test".as_ptr(),
        version: c"sample-accurate-test".as_ptr(),
        get_extension: Some(host_get_ext),
        request_restart: Some(host_noop),
        request_process: Some(host_noop),
        request_callback: Some(host_noop),
    }
}

enum Event {
    Note(clap_event_note),
    Param(clap_event_param_value),
}

struct List<'a>(&'a [Event]);

unsafe extern "C" fn size(list: *const clap_input_events) -> u32 {
    let list = &*((*list).ctx as *const List<'_>);
    list.0.len() as u32
}

unsafe extern "C" fn get(list: *const clap_input_events, i: u32) -> *const clap_event_header {
    let list = &*((*list).ctx as *const List<'_>);
    match &list.0[i as usize] {
        Event::Note(e) => &e.header,
        Event::Param(e) => &e.header,
    }
}

unsafe extern "C" fn push(_: *const clap_output_events, _: *const clap_event_header) -> bool {
    true
}

fn header(size: usize, time: u32, type_: u16) -> clap_event_header {
    clap_event_header {
        size: size as u32,
        time,
        space_id: CLAP_CORE_EVENT_SPACE_ID,
        type_,
        flags: 0,
    }
}

fn note_on(key: i16) -> Event {
    Event::Note(clap_event_note {
        header: header(size_of::<clap_event_note>(), 0, CLAP_EVENT_NOTE_ON),
        note_id: -1,
        port_index: 0,
        channel: 0,
        key,
        velocity: 1.0,
    })
}

fn param(id: u32, time: u32, value: f64) -> Event {
    Event::Param(clap_event_param_value {
        header: header(
            size_of::<clap_event_param_value>(),
            time,
            CLAP_EVENT_PARAM_VALUE,
        ),
        param_id: id,
        cookie: ptr::null_mut(),
        note_id: -1,
        port_index: -1,
        channel: -1,
        key: -1,
        value,
    })
}

struct Instance {
    plugin: *const clap_plugin,
    steady: i64,
}

impl Instance {
    fn new(host: &clap_host) -> Self {
        unsafe {
            let entry = &if20_plugin::clap_entry;
            let factory = (entry.get_factory.unwrap())(CLAP_PLUGIN_FACTORY_ID.as_ptr())
                .cast::<clap_plugin_factory>();
            let desc = (*factory).get_plugin_descriptor.unwrap()(factory, 0);
            let plugin = ((*factory).create_plugin.unwrap())(factory, host, (*desc).id);
            assert!(((*plugin).init.unwrap())(plugin));
            // Offline: every voice waited for (in real time a voice past the block's deadline
            // is silent for its run, which would part the two renders by chance).
            let render = ((*plugin).get_extension.unwrap())(plugin, CLAP_EXT_RENDER.as_ptr())
                .cast::<clap_plugin_render>();
            assert!(!render.is_null(), "the plug-in offers clap.render");
            assert!(((*render).set.unwrap())(plugin, CLAP_RENDER_OFFLINE));
            assert!(((*plugin).activate.unwrap())(
                plugin,
                RATE,
                1,
                FRAMES as u32
            ));
            assert!(((*plugin).start_processing.unwrap())(plugin));
            Self { plugin, steady: 0 }
        }
    }

    fn param_id(&self, name: &str) -> u32 {
        unsafe {
            let ext =
                ((*self.plugin).get_extension.unwrap())(self.plugin, CLAP_EXT_PARAMS.as_ptr())
                    .cast::<clap_plugin_params>();
            for i in 0..((*ext).count.unwrap())(self.plugin) {
                let mut info: clap_param_info = std::mem::zeroed();
                assert!(((*ext).get_info.unwrap())(self.plugin, i, &mut info));
                if CStr::from_ptr(info.name.as_ptr()).to_str().unwrap() == name {
                    return info.id;
                }
            }
        }
        panic!("no parameter named {name}");
    }

    fn value(&self, id: u32) -> f64 {
        let mut v = 0.0;
        unsafe {
            let ext =
                ((*self.plugin).get_extension.unwrap())(self.plugin, CLAP_EXT_PARAMS.as_ptr())
                    .cast::<clap_plugin_params>();
            assert!(((*ext).get_value.unwrap())(self.plugin, id, &mut v));
        }
        v
    }

    fn render(&mut self, events: &[Event]) -> [Vec<f32>; 2] {
        let mut l = vec![f32::NAN; FRAMES];
        let mut r = vec![f32::NAN; FRAMES];
        let mut outs = [l.as_mut_ptr(), r.as_mut_ptr()];
        let mut out = clap_audio_buffer {
            data32: outs.as_mut_ptr(),
            data64: ptr::null_mut(),
            channel_count: 2,
            latency: 0,
            constant_mask: 0,
        };
        let [mut a, mut b] = [[0.0f32; FRAMES]; 2];
        let mut ins = [a.as_mut_ptr(), b.as_mut_ptr()];
        let side = clap_audio_buffer {
            data32: ins.as_mut_ptr(),
            data64: ptr::null_mut(),
            channel_count: 2,
            latency: 0,
            constant_mask: 0,
        };
        let list = List(events);
        let in_events = clap_input_events {
            ctx: ptr::from_ref(&list).cast_mut().cast(),
            size: Some(size),
            get: Some(get),
        };
        let out_events = clap_output_events {
            ctx: ptr::null_mut(),
            try_push: Some(push),
        };
        let proc = clap_process {
            steady_time: self.steady,
            frames_count: FRAMES as u32,
            transport: ptr::null(),
            audio_inputs: &side,
            audio_outputs: &mut out,
            audio_inputs_count: 1,
            audio_outputs_count: 1,
            in_events: &in_events,
            out_events: &out_events,
        };
        let status = unsafe { ((*self.plugin).process.unwrap())(self.plugin, &proc) };
        assert_ne!(status, CLAP_PROCESS_ERROR);
        self.steady += FRAMES as i64;
        [l, r]
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        unsafe {
            ((*self.plugin).stop_processing.unwrap())(self.plugin);
            ((*self.plugin).deactivate.unwrap())(self.plugin);
            ((*self.plugin).destroy.unwrap())(self.plugin);
        }
    }
}

/// Whether the instances' outputs agree, bit for bit, until the control chunk that holds `at`,
/// and part within a control chunk of it.
fn parts_at(x: &[Vec<f32>; 2], y: &[Vec<f32>; 2], at: usize) {
    for ch in 0..2 {
        assert!(
            x[ch].iter().chain(&y[ch]).all(|s| s.is_finite()),
            "finite output"
        );
        let first = (0..FRAMES)
            .find(|&i| x[ch][i] != y[ch][i])
            .expect("the change must be heard in its block");
        assert!(
            first + CONTROL_CHUNK > at,
            "the outputs parted at sample {first}, a control chunk before the change's sample {at}"
        );
        assert!(
            first < at + CONTROL_CHUNK,
            "the change was heard at sample {first}, more than a control chunk after {at}"
        );
    }
    assert!(
        y[0][at..].iter().any(|s| s.abs() > 1e-3),
        "the chord sounds"
    );
}

/// Two instances holding the same chord, its blocks alike so far.
fn pair(host: &clap_host) -> (Instance, Instance, u32, f64) {
    let mut a = Instance::new(host);
    let mut b = Instance::new(host);
    let level = a.param_id("Level");
    assert_eq!(level, b.param_id("Level"));
    let now = a.value(level);
    let chord = [note_on(48), note_on(55), note_on(60)];
    for i in 0..6 {
        let events: &[Event] = if i == 0 { &chord } else { &[] };
        let (x, y) = (a.render(events), b.render(events));
        assert_eq!(x, y, "the two instances must play alike (block {i})");
    }
    (a, b, level, now)
}

#[test]
fn a_parameter_change_lands_at_its_own_sample() {
    let host = host();
    unsafe { assert!((if20_plugin::clap_entry.init.unwrap())(c"".as_ptr())) };
    let (mut a, mut b, level, now) = pair(&host);
    // Both get the block's first event (LEVEL where it is, at sample 0); one of them also LEVEL
    // fully down at sample 600.
    let x = a.render(&[param(level, 0, now), param(level, AT, 0.0)]);
    let y = b.render(&[param(level, 0, now)]);
    parts_at(&x, &y, AT as usize);
    drop((a, b));
    unsafe { (if20_plugin::clap_entry.deinit.unwrap())() };
}

#[test]
#[ignore = "plugin-kit's nih-plug applies a block's first event at once (see the module's note)"]
fn a_lone_parameter_change_lands_at_its_own_sample() {
    let host = host();
    unsafe { assert!((if20_plugin::clap_entry.init.unwrap())(c"".as_ptr())) };
    let (mut a, mut b, level, _) = pair(&host);
    let x = a.render(&[param(level, AT, 0.0)]);
    let y = b.render(&[]);
    parts_at(&x, &y, AT as usize);
    drop((a, b));
    unsafe { (if20_plugin::clap_entry.deinit.unwrap())() };
}
