use crate::If20Test;
use clap_sys::entry::clap_plugin_entry;
use clap_sys::ext::params::{
    clap_param_info, clap_plugin_params, CLAP_EXT_PARAMS, CLAP_PARAM_IS_STEPPED,
};
use clap_sys::factory::plugin_factory::{clap_plugin_factory, CLAP_PLUGIN_FACTORY_ID};
use clap_sys::host::clap_host;
use clap_sys::id::clap_id;
use clap_sys::plugin::{clap_plugin, clap_plugin_descriptor};
use clap_sys::version::CLAP_VERSION;
use nih_plug::wrapper::clap::{PluginDescriptor, Wrapper};
use std::ffi::{c_char, c_void, CStr};
use std::mem::MaybeUninit;
use std::ptr;
use std::sync::{Arc, OnceLock};

struct ParamExtension {
    get_extension: unsafe extern "C" fn(*const clap_plugin, *const c_char) -> *const c_void,
    parse: unsafe extern "C" fn(*const clap_plugin, clap_id, *const c_char, *mut f64) -> bool,
    params: clap_plugin_params,
}

static PARAM_EXTENSION: OnceLock<ParamExtension> = OnceLock::new();
static DESCRIPTOR: OnceLock<PluginDescriptor> = OnceLock::new();
static FACTORY: clap_plugin_factory = clap_plugin_factory {
    get_plugin_count: Some(get_plugin_count),
    get_plugin_descriptor: Some(get_descriptor),
    create_plugin: Some(create_plugin),
};

/// CLAP entry point using NIH-plug's wrapper with stepped text values corrected below.
#[no_mangle]
#[used]
pub static clap_entry: clap_plugin_entry = clap_plugin_entry {
    clap_version: CLAP_VERSION,
    init: Some(init),
    deinit: Some(deinit),
    get_factory: Some(get_factory),
};

unsafe extern "C" fn init(_: *const c_char) -> bool {
    nih_plug::wrapper::setup_logger();
    true
}

unsafe extern "C" fn deinit() {}

unsafe extern "C" fn get_factory(id: *const c_char) -> *const c_void {
    if !id.is_null() && CStr::from_ptr(id) == CLAP_PLUGIN_FACTORY_ID {
        return ptr::from_ref(&FACTORY).cast();
    }
    ptr::null()
}

unsafe extern "C" fn get_plugin_count(_: *const clap_plugin_factory) -> u32 {
    1
}

unsafe extern "C" fn get_descriptor(
    _: *const clap_plugin_factory,
    index: u32,
) -> *const clap_plugin_descriptor {
    if index == 0 {
        return DESCRIPTOR
            .get_or_init(PluginDescriptor::for_plugin::<If20Test>)
            .clap_plugin_descriptor();
    }
    ptr::null()
}

unsafe extern "C" fn create_plugin(
    _: *const clap_plugin_factory,
    host: *const clap_host,
    id: *const c_char,
) -> *const clap_plugin {
    let descriptor = DESCRIPTOR.get_or_init(PluginDescriptor::for_plugin::<If20Test>);
    if host.is_null() || id.is_null() || CStr::from_ptr(id) != descriptor.clap_id() {
        return ptr::null();
    }

    let wrapper = Wrapper::<If20Test>::new(host);
    let plugin = wrapper.clap_plugin.as_ptr();
    // NIH-plug stores these tables per instance, but the callbacks are the same
    // for every instance of this plug-in type. Copy the function pointers only.
    PARAM_EXTENSION.get_or_init(|| {
        let get_extension = (*plugin).get_extension.unwrap();
        let params = *get_extension(plugin, CLAP_EXT_PARAMS.as_ptr()).cast::<clap_plugin_params>();
        ParamExtension {
            get_extension,
            parse: params.text_to_value.unwrap(),
            params: clap_plugin_params {
                text_to_value: Some(text_to_value),
                ..params
            },
        }
    });
    wrapper.clap_plugin.borrow_mut().get_extension = Some(get_extension);
    // As with nih_export_clap!, the wrapper's destroy callback releases this Arc.
    let _ = Arc::into_raw(wrapper);
    plugin
}

unsafe extern "C" fn get_extension(plugin: *const clap_plugin, id: *const c_char) -> *const c_void {
    let extension = PARAM_EXTENSION.get().unwrap();
    if !plugin.is_null() && !id.is_null() && CStr::from_ptr(id) == CLAP_EXT_PARAMS {
        return ptr::from_ref(&extension.params).cast();
    }
    (extension.get_extension)(plugin, id)
}

unsafe extern "C" fn text_to_value(
    plugin: *const clap_plugin,
    id: clap_id,
    text: *const c_char,
    value: *mut f64,
) -> bool {
    let extension = PARAM_EXTENSION.get().unwrap();
    if !(extension.parse)(plugin, id, text, value) {
        return false;
    }

    // NIH-plug widens its normalized f32 before multiplying by the step count.
    // That can leave a fractional residue where CLAP requires an integer.
    for index in 0..(extension.params.count.unwrap())(plugin) {
        let mut info = MaybeUninit::<clap_param_info>::uninit();
        if (extension.params.get_info.unwrap())(plugin, index, info.as_mut_ptr()) {
            let info = info.assume_init();
            if info.id == id {
                if info.flags & CLAP_PARAM_IS_STEPPED != 0 {
                    *value = (*value).round();
                }
                break;
            }
        }
    }
    true
}
