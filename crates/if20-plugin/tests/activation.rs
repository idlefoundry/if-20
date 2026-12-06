//! Drive the same exported factories as a host, without loading a bundle or opening an editor.

use std::ffi::c_void;
use std::ptr::{null, null_mut};

use clap_sys::audio_buffer::clap_audio_buffer;
use clap_sys::events::{
    clap_event_header, clap_event_note, clap_input_events, CLAP_CORE_EVENT_SPACE_ID,
    CLAP_EVENT_NOTE_ON,
};
use clap_sys::process::{clap_process, CLAP_PROCESS_ERROR};
use if20_plugin::{clap_entry, GetPluginFactory, If20Test};
use nih_plug::prelude::Vst3Plugin;
use nih_plug::wrapper::clap::{
    clap_host, clap_plugin_factory, CLAP_PLUGIN_FACTORY_ID, CLAP_VERSION,
};
use nih_plug::wrapper::vst3::vst3_sys::{
    base::{kResultOk, IPluginBase, IPluginFactory},
    vst::{
        AudioBusBuffers, IAudioProcessor, IComponent, ProcessData, ProcessModes, ProcessSetup,
        SymbolicSampleSizes,
    },
    ComInterface, VstPtr, IID,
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

#[test]
fn vst3_process_format_reactivates_at_validator_sample_rates() {
    const BLOCK: usize = 64;
    // The Steinberg 3.8.1 Process Format test reconfigures and reactivates the same
    // 32-bit component at each of these rates.
    let rates = [
        22_050.0,
        32_000.0,
        44_100.0,
        48_000.0,
        88_200.0,
        96_000.0,
        192_000.0,
        384_000.0,
        1_234.567_8,
        12_345.678,
        123_456.78,
        1_234_567.8,
    ];
    let mut failed_rates = Vec::new();
    // The factory and component hand us owned COM references. The audio buffers and
    // their channel pointers remain live through each synchronous process call.
    unsafe {
        let factory = VstPtr::<dyn IPluginFactory>::owned(GetPluginFactory().cast()).unwrap();
        let cid = IID {
            data: If20Test::PLATFORM_VST3_CLASS_ID,
        };
        let mut object = null_mut();
        assert_eq!(
            factory.create_instance(&cid, &<dyn IComponent as ComInterface>::IID, &mut object),
            kResultOk
        );
        let component = VstPtr::<dyn IComponent>::owned(object.cast()).unwrap();
        let processor = component.cast::<dyn IAudioProcessor>().unwrap();
        assert_eq!(component.initialize(null_mut()), kResultOk);

        for rate in rates {
            let setup = ProcessSetup {
                process_mode: ProcessModes::kRealtime as i32,
                symbolic_sample_size: SymbolicSampleSizes::kSample32 as i32,
                max_samples_per_block: 8192,
                sample_rate: rate,
            };
            assert_eq!(processor.setup_processing(&setup), kResultOk, "{rate} Hz");
            if component.set_active(1) != kResultOk {
                failed_rates.push(rate);
                continue;
            }
            assert_eq!(processor.set_processing(1), kResultOk, "{rate} Hz");
            let mut aux = [[0.0f32; BLOCK]; 2];
            let mut aux_channels = aux.each_mut().map(|channel| channel.as_mut_ptr().cast());
            let mut input = AudioBusBuffers {
                num_channels: 2,
                silence_flags: 0b11,
                buffers: aux_channels.as_mut_ptr(),
            };

            let mut audio = [[f32::NAN; BLOCK]; 2];
            let mut channels = audio.each_mut().map(|channel| channel.as_mut_ptr().cast());
            let mut output = AudioBusBuffers {
                num_channels: 2,
                silence_flags: 0,
                buffers: channels.as_mut_ptr(),
            };
            let mut data = ProcessData {
                process_mode: setup.process_mode,
                symbolic_sample_size: setup.symbolic_sample_size,
                num_samples: BLOCK as i32,
                num_inputs: 1,
                num_outputs: 1,
                inputs: &mut input,
                outputs: &mut output,
                // StaticVstPtr is a transparent wrapper around a nullable raw pointer.
                input_param_changes: std::mem::zeroed(),
                output_param_changes: std::mem::zeroed(),
                input_events: std::mem::zeroed(),
                output_events: std::mem::zeroed(),
                context: null_mut(),
            };
            assert_eq!(processor.process(&mut data), kResultOk, "{rate} Hz");
            assert!(
                audio.iter().flatten().all(|sample| sample.is_finite()),
                "{rate} Hz"
            );
            assert_eq!(processor.set_processing(0), kResultOk, "{rate} Hz");
            assert_eq!(component.set_active(0), kResultOk, "{rate} Hz");
        }
        assert_eq!(component.terminate(), kResultOk);
    }
    assert!(
        failed_rates.is_empty(),
        "VST3 setActive(true) failed at {failed_rates:?} Hz"
    );
}
