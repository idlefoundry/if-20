//! Drive the same exported factories as a host, without loading a bundle or opening an editor.

use std::ffi::c_void;
use std::ptr::{null, null_mut};

use clap_sys::audio_buffer::clap_audio_buffer;
use clap_sys::events::{
    clap_event_header, clap_event_note, clap_input_events, CLAP_CORE_EVENT_SPACE_ID,
    CLAP_EVENT_NOTE_ON,
};
use clap_sys::process::{clap_process, CLAP_PROCESS_ERROR};
use if20_plugin::clap_entry;
use nih_plug::wrapper::clap::{
    clap_host, clap_plugin_factory, CLAP_PLUGIN_FACTORY_ID, CLAP_VERSION,
};

const FRAMES: usize = 256;

unsafe extern "C" fn no_extension(
    _: *const clap_host,
    _: *const std::ffi::c_char,
) -> *const c_void {
    null()
}

unsafe extern "C" fn no_request(_: *const clap_host) {}

unsafe extern "C" fn event_count(list: *const clap_input_events) -> u32 {
    u32::from(!(*list).ctx.is_null())
}

unsafe extern "C" fn note_event(
    list: *const clap_input_events,
    index: u32,
) -> *const clap_event_header {
    if index == 0 {
        (*list).ctx.cast()
    } else {
        null()
    }
}

#[test]
fn clap_activates_and_processes_at_unusual_sample_rates() {
    clap_activates_and_processes(&[8_000.0, 11_025.0, 22_050.0, 192_000.0, 384_000.0]);
}

/// Native macOS AU hosts can activate on a 512 KiB thread. Cold voice templates are built on
/// their own thread on every platform, so the regression runs everywhere (Linux, Windows and
/// macOS CI included). Shipped bundles are optimized, and unoptimized frames exceed that
/// budget, so it runs under `cargo test --release`.
#[test]
#[cfg_attr(
    debug_assertions,
    ignore = "unoptimized frames exceed a 512 KiB stack; run with --release"
)]
fn clap_activates_cold_on_a_512_kib_host_stack() {
    std::thread::Builder::new()
        .name("if20-host-activation".into())
        .stack_size(512 * 1024)
        // The non-standard rate stays cold even if another test has used 96 kHz.
        .spawn(|| clap_activates_and_processes(&[44_100.0, 48_000.0, 96_000.0, 96_001.0]))
        .expect("start host activation thread")
        .join()
        .expect("activate and process on the host thread's stack");
}

fn clap_activates_and_processes(rates: &[f64]) {
    let host = clap_host {
        clap_version: CLAP_VERSION,
        host_data: null_mut(),
        name: c"IF-20 test host".as_ptr(),
        vendor: c"Idle Foundry".as_ptr(),
        url: c"".as_ptr(),
        version: c"1".as_ptr(),
        get_extension: Some(no_extension),
        request_restart: Some(no_request),
        request_process: Some(no_request),
        request_callback: Some(no_request),
    };
    let mut failed_rates = Vec::new();
    // The host and buffers outlive every call that uses them. Each successful activation
    // is stopped and deactivated before the next one.
    unsafe {
        assert!(clap_entry.init.unwrap()(c"IF-20.clap".as_ptr()));
        let factory = clap_entry.get_factory.unwrap()(CLAP_PLUGIN_FACTORY_ID.as_ptr())
            .cast::<clap_plugin_factory>();
        assert!(!factory.is_null());
        let instance =
            (*factory).create_plugin.unwrap()(factory, &host, c"com.idlefoundry.if-20".as_ptr());
        assert!(!instance.is_null());
        let plugin = &*instance;
        assert!(plugin.init.unwrap()(instance));
        for &rate in rates {
            if !plugin.activate.unwrap()(instance, rate, 1, FRAMES as u32) {
                failed_rates.push(rate);
                continue;
            }
            assert!(plugin.start_processing.unwrap()(instance), "{rate} Hz");
            let mut aux = [[0.0f32; FRAMES]; 2];
            let mut aux_channels = aux.each_mut().map(|channel| channel.as_mut_ptr());
            let input = clap_audio_buffer {
                data32: aux_channels.as_mut_ptr(),
                data64: null_mut(),
                channel_count: 2,
                latency: 0,
                constant_mask: 0b11,
            };
            let mut audio = [[f32::NAN; FRAMES]; 2];
            let mut channels = audio.each_mut().map(|channel| channel.as_mut_ptr());
            let mut output = clap_audio_buffer {
                data32: channels.as_mut_ptr(),
                data64: null_mut(),
                channel_count: 2,
                latency: 0,
                constant_mask: 0,
            };
            let mut note = clap_event_note {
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
                key: 57,
                velocity: 0.8,
            };
            let mut events = clap_input_events {
                ctx: (&mut note as *mut clap_event_note).cast(),
                size: Some(event_count),
                get: Some(note_event),
            };
            let mut data = clap_process {
                steady_time: 0,
                frames_count: FRAMES as u32,
                transport: null(),
                audio_inputs: &input,
                audio_outputs: &mut output,
                audio_inputs_count: 1,
                audio_outputs_count: 1,
                in_events: &events,
                out_events: null(),
            };
            let mut sounded = false;
            let blocks = (0.05 * rate / FRAMES as f64).ceil() as usize;
            for _ in 0..blocks {
                audio.fill([f32::NAN; FRAMES]);
                // The wrapper and the test use ABI-identical clap-sys types from two sources.
                assert_ne!(
                    plugin.process.unwrap()(instance, (&data as *const clap_process).cast()),
                    CLAP_PROCESS_ERROR,
                    "{rate} Hz"
                );
                assert!(
                    audio.iter().flatten().all(|sample| sample.is_finite()),
                    "{rate} Hz"
                );
                sounded |= audio.iter().flatten().any(|sample| sample.abs() > 1e-5);
                data.steady_time += FRAMES as i64;
                events.ctx = null_mut();
                data.in_events = &events;
            }
            assert!(sounded, "CLAP note produced no audio at {rate} Hz");
            plugin.stop_processing.unwrap()(instance);
            plugin.deactivate.unwrap()(instance);
        }
        plugin.destroy.unwrap()(instance);
        clap_entry.deinit.unwrap()();
    }
    assert!(
        failed_rates.is_empty(),
        "CLAP activate() failed at {failed_rates:?} Hz"
    );
}
