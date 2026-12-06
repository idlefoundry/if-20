use clap_sys::ext::params::{
    clap_param_info, clap_plugin_params, CLAP_EXT_PARAMS, CLAP_PARAM_IS_STEPPED,
};
use clap_sys::factory::plugin_factory::{clap_plugin_factory, CLAP_PLUGIN_FACTORY_ID};
use clap_sys::host::clap_host;
use clap_sys::version::CLAP_VERSION;
use if20_plugin::{clap_entry, GetPluginFactory};
use nih_plug::wrapper::vst3::vst3_sys::{
    base::{kResultOk, IPluginBase, IPluginFactory, PClassInfo},
    vst::{IEditController, ParameterInfo, TChar},
    ComInterface, VstPtr,
};
use std::ffi::{c_char, c_void, CStr, CString};
use std::mem::MaybeUninit;
use std::ptr;

// The values are step indices, as reported by CLAP. VST3 gets the corresponding
// normalized values from the edit controller.
const ALIASES: &[(&str, &str, i32)] = &[
    ("Filter Type", "ON", 1),
    ("Filter Type", " true ", 1),
    ("Filter Type", "Off", 0),
    ("Filter Type", "false", 0),
    ("Filter Type", "rev 1", 0),
    ("Filter Type", "REV 2", 1),
    ("Filter Type", " rev 2 (lm13600) ", 1),
    ("Stereo Mode", "on", 1),
    ("Quality", "True", 1),
    ("Arp Rests & Ties", "off", 0),
    ("VCO1 Waveform", " 2 ", 2),
    ("Priority", "2", 2),
    ("Placement", "1", 1),
    ("Arp Shape", "7", 7),
    ("Arp Rate", "8", 8),
    ("LFO 1 Waveform", "5", 5),
    ("LFO 1 Division", "17", 17),
    ("LFO 1 Mode", "2", 2),
];

fn check_value(
    failures: &mut Vec<String>,
    name: &str,
    label: &str,
    expected: f64,
    actual: Option<f64>,
) {
    if actual != Some(expected) {
        failures.push(format!(
            "{name}, {label:?}: expected {expected}, got {actual:?}"
        ));
    }
}

unsafe extern "C" fn host_get_extension(_: *const clap_host, _: *const c_char) -> *const c_void {
    ptr::null()
}

unsafe extern "C" fn host_noop(_: *const clap_host) {}

#[test]
fn clap_stepped_parameter_text_round_trip() {
    let mut failures = Vec::new();
    let mut steps = 0;
    let mut aliases = 0;
    let host = clap_host {
        clap_version: CLAP_VERSION,
        host_data: ptr::null_mut(),
        name: c"IF-20 tests".as_ptr(),
        vendor: c"Idle Foundry".as_ptr(),
        url: c"".as_ptr(),
        version: c"1".as_ptr(),
        get_extension: Some(host_get_extension),
        request_restart: Some(host_noop),
        request_process: Some(host_noop),
        request_callback: Some(host_noop),
    };

    // Exercise the exported plug-in as an in-process, headless CLAP host.
    unsafe {
        assert!((clap_entry.init.unwrap())(c"IF-20.clap".as_ptr()));
        let factory = (clap_entry.get_factory.unwrap())(CLAP_PLUGIN_FACTORY_ID.as_ptr())
            .cast::<clap_plugin_factory>();
        let factory = factory.as_ref().unwrap();
        let descriptor = (factory.get_plugin_descriptor.unwrap())(factory, 0);
        let plugin = (factory.create_plugin.unwrap())(factory, &host, (*descriptor).id);
        let callbacks = plugin.as_ref().unwrap();
        assert!((callbacks.init.unwrap())(plugin));
        let params = (callbacks.get_extension.unwrap())(plugin, CLAP_EXT_PARAMS.as_ptr())
            .cast::<clap_plugin_params>();
        let params = params.as_ref().unwrap();

        for index in 0..(params.count.unwrap())(plugin) {
            let mut info = MaybeUninit::<clap_param_info>::uninit();
            assert!((params.get_info.unwrap())(plugin, index, info.as_mut_ptr()));
            let info = info.assume_init();
            if info.flags & CLAP_PARAM_IS_STEPPED == 0 {
                continue;
            }
            let name = CStr::from_ptr(info.name.as_ptr()).to_str().unwrap();
            assert!(info.min_value.fract() == 0.0 && info.max_value.fract() == 0.0);
            assert!(info.min_value < info.max_value);
            let parse = |label: &CStr| {
                let mut value = f64::NAN;
                (params.text_to_value.unwrap())(plugin, info.id, label.as_ptr(), &mut value)
                    .then_some(value)
            };
            for step in info.min_value as i32..=info.max_value as i32 {
                let mut buffer = [0; 128];
                assert!((params.value_to_text.unwrap())(
                    plugin,
                    info.id,
                    f64::from(step),
                    buffer.as_mut_ptr(),
                    buffer.len() as u32,
                ));
                let label = CStr::from_ptr(buffer.as_ptr());
                check_value(
                    &mut failures,
                    name,
                    label.to_str().unwrap(),
                    f64::from(step),
                    parse(label),
                );
                steps += 1;
            }
            for &(_, label, step) in ALIASES.iter().filter(|alias| alias.0 == name) {
                let text = CString::new(label).unwrap();
                check_value(&mut failures, name, label, f64::from(step), parse(&text));
                aliases += 1;
            }
        }
        (callbacks.destroy.unwrap())(plugin);
        (clap_entry.deinit.unwrap())();
    }

    assert!(steps > 0);
    assert_eq!(aliases, ALIASES.len());
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    println!("CLAP: {steps} steps and {aliases} aliases round-tripped");
}

#[test]
fn vst3_stepped_parameter_text_round_trip() {
    let mut failures = Vec::new();
    let mut steps = 0;
    let mut aliases = 0;

    // Exercise the same COM interfaces a VST3 host uses.
    unsafe {
        let factory = VstPtr::<dyn IPluginFactory>::owned(GetPluginFactory().cast()).unwrap();
        let mut class = MaybeUninit::<PClassInfo>::uninit();
        assert_eq!(factory.get_class_info(0, class.as_mut_ptr()), kResultOk);
        let class = class.assume_init();
        let mut controller = ptr::null_mut();
        assert_eq!(
            factory.create_instance(&class.cid, &<dyn IEditController>::IID, &mut controller),
            kResultOk,
        );
        let controller = VstPtr::<dyn IEditController>::owned(controller.cast()).unwrap();
        assert_eq!(controller.initialize(ptr::null_mut()), kResultOk);

        for index in 0..controller.get_parameter_count() {
            let mut info = MaybeUninit::<ParameterInfo>::uninit();
            assert_eq!(
                controller.get_parameter_info(index, info.as_mut_ptr()),
                kResultOk
            );
            let info = info.assume_init();
            if info.step_count == 0 {
                continue;
            }
            let name = vst3_text(&info.title);
            let parse = |text: &[TChar]| {
                let mut value = f64::NAN;
                (controller.get_param_value_by_string(info.id, text.as_ptr(), &mut value)
                    == kResultOk)
                    .then_some(value)
            };
            // Use the controller's exact normalized representation for each exposed step.
            let min = controller.normalized_param_to_plain(info.id, 0.0);
            let normalized = |step| {
                let plain = min + f64::from(step);
                let value = controller.plain_param_to_normalized(info.id, plain);
                assert_eq!(controller.normalized_param_to_plain(info.id, value), plain);
                value
            };
            for step in 0..=info.step_count {
                let expected = normalized(step);
                let mut buffer = [0; 128];
                assert_eq!(
                    controller.get_param_string_by_value(info.id, expected, buffer.as_mut_ptr()),
                    kResultOk,
                );
                check_value(
                    &mut failures,
                    &name,
                    &vst3_text(&buffer),
                    expected,
                    parse(&buffer),
                );
                steps += 1;
            }
            for &(_, label, step) in ALIASES.iter().filter(|alias| alias.0 == name) {
                let text: Vec<TChar> = label
                    .encode_utf16()
                    .chain([0])
                    .map(|c| c as TChar)
                    .collect();
                check_value(&mut failures, &name, label, normalized(step), parse(&text));
                aliases += 1;
            }
        }
        assert_eq!(controller.terminate(), kResultOk);
    }

    assert!(steps > 0);
    assert_eq!(aliases, ALIASES.len());
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    println!("VST3: {steps} steps and {aliases} aliases round-tripped");
}

fn vst3_text(buffer: &[TChar]) -> String {
    let units: Vec<u16> = buffer
        .iter()
        .take_while(|&&c| c != 0)
        .map(|&c| c as u16)
        .collect();
    String::from_utf16(&units).unwrap()
}
