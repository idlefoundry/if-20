//! Backward compatibility with IF-20 0.1.0's saved states (Wave 3). Real 0.1.0 states
//! (`tests/fixtures`, saved by the 0.1.0 plug-in through its CLAP state extension) are loaded
//! into this build the way a host loads them, through the plug-in's own CLAP entry (nih-plug's
//! state loader and `Plugin::filter_state`), and saved again:
//!
//! - every one of 0.1.0's 120 parameters keeps its id, its kind and its value;
//! - the new MIDI expression parameters come back at the values that play as 0.1.0 did, even on
//!   an instance that had them elsewhere before the load (nih-plug leaves a parameter a state
//!   lacks where it was);
//! - the patch cables load, 0.1.0's MIDI learn bindings become the kit's map, `mpe_mode` reads
//!   `Auto` and `state_version` is written;
//! - this build's own state loads back unchanged.

#![allow(unsafe_code, clippy::unwrap_used)]

use clap_sys::entry::clap_plugin_entry;
use clap_sys::ext::state::{clap_plugin_state, CLAP_EXT_STATE};
use clap_sys::factory::plugin_factory::{clap_plugin_factory, CLAP_PLUGIN_FACTORY_ID};
use clap_sys::host::clap_host;
use clap_sys::plugin::clap_plugin;
use clap_sys::stream::{clap_istream, clap_ostream};
use clap_sys::version::CLAP_VERSION;
use if20_plugin::expression::{Mode, Routing};
use if20_plugin::midi_learn::learnable_index;
use if20_plugin::params::{SavedCable, EXPRESSION_DEFAULTS, STATE_VERSION};
use if20_plugin::If20Test;
use nih_plug::prelude::*;
use nih_plug::wrapper::state::{ParamValue, PluginState};
use plugin_kit_learn::Incoming;
use std::ffi::c_void;
use std::ptr;

const DEFAULT_0_1_0: &str = include_str!("fixtures/state-0.1.0-default.json");
const PATCH_0_1_0: &str = include_str!("fixtures/state-0.1.0-patch.json");

// ----- A host, as far as the state goes -----

unsafe extern "C" fn host_get_ext(_: *const clap_host, _: *const i8) -> *const c_void {
    ptr::null()
}
unsafe extern "C" fn host_noop(_: *const clap_host) {}

fn host() -> clap_host {
    clap_host {
        clap_version: CLAP_VERSION,
        host_data: ptr::null_mut(),
        name: c"state-test".as_ptr(),
        vendor: c"state-test".as_ptr(),
        url: c"state-test".as_ptr(),
        version: c"state-test".as_ptr(),
        get_extension: Some(host_get_ext),
        request_restart: Some(host_noop),
        request_process: Some(host_noop),
        request_callback: Some(host_noop),
    }
}

unsafe extern "C" fn write(stream: *const clap_ostream, buffer: *const c_void, size: u64) -> i64 {
    let out = &mut *((*stream).ctx as *mut Vec<u8>);
    out.extend_from_slice(std::slice::from_raw_parts(
        buffer.cast::<u8>(),
        size as usize,
    ));
    size as i64
}

struct Input<'a> {
    data: &'a [u8],
    pos: usize,
}

unsafe extern "C" fn read(stream: *const clap_istream, buffer: *mut c_void, size: u64) -> i64 {
    let input = &mut *((*stream).ctx as *mut Input<'_>);
    let n = (input.data.len() - input.pos).min(size as usize);
    ptr::copy_nonoverlapping(input.data.as_ptr().add(input.pos), buffer.cast::<u8>(), n);
    input.pos += n;
    n as i64
}

/// An IF-20 made through its CLAP entry.
struct Instance {
    plugin: *const clap_plugin,
}

impl Instance {
    fn new(host: &clap_host) -> Self {
        unsafe {
            let entry: &clap_plugin_entry = &if20_plugin::clap_entry;
            let factory = (entry.get_factory.unwrap())(CLAP_PLUGIN_FACTORY_ID.as_ptr())
                .cast::<clap_plugin_factory>();
            let desc = (*factory).get_plugin_descriptor.unwrap()(factory, 0);
            let plugin = ((*factory).create_plugin.unwrap())(factory, host, (*desc).id);
            assert!(!plugin.is_null());
            assert!(((*plugin).init.unwrap())(plugin));
            Self { plugin }
        }
    }

    fn state(&self) -> &clap_plugin_state {
        unsafe {
            let ext = ((*self.plugin).get_extension.unwrap())(self.plugin, CLAP_EXT_STATE.as_ptr());
            assert!(!ext.is_null());
            &*ext.cast::<clap_plugin_state>()
        }
    }

    /// Loads a state as nih-plug's CLAP wrapper saves it (its JSON, after a length).
    fn load(&self, json: &str) {
        let mut bytes = (json.len() as u64).to_le_bytes().to_vec();
        bytes.extend_from_slice(json.as_bytes());
        let mut input = Input {
            data: &bytes,
            pos: 0,
        };
        let stream = clap_istream {
            ctx: ptr::from_mut(&mut input).cast(),
            read: Some(read),
        };
        assert!(unsafe { (self.state().load.unwrap())(self.plugin, &stream) });
        assert_eq!(input.pos, bytes.len());
    }

    fn save(&self) -> PluginState {
        let mut out = Vec::new();
        let stream = clap_ostream {
            ctx: ptr::from_mut(&mut out).cast(),
            write: Some(write),
        };
        assert!(unsafe { (self.state().save.unwrap())(self.plugin, &stream) });
        let len = u64::from_le_bytes(out[..8].try_into().unwrap()) as usize;
        assert_eq!(out.len(), 8 + len);
        serde_json::from_slice(&out[8..]).expect("this build's state")
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        unsafe { ((*self.plugin).destroy.unwrap())(self.plugin) };
    }
}

fn state(json: &str) -> PluginState {
    serde_json::from_str(json).expect("a 0.1.0 state")
}

/// A value as JSON (nih-plug's `ParamValue` has no `PartialEq`).
fn j<T: serde::Serialize>(x: T) -> serde_json::Value {
    serde_json::to_value(x).unwrap()
}

fn f32_of(s: &PluginState, id: &str) -> f32 {
    match s.params.get(id) {
        Some(ParamValue::F32(v)) => *v,
        other => panic!("{id}: {other:?}"),
    }
}

/// A state of this build's layout with every new parameter far from its default and MPE's mode
/// off: loaded first, so that a 0.1.0 state loaded after it must move them back.
fn moved(from: &PluginState) -> String {
    let mut s = from.clone();
    for (id, default) in EXPRESSION_DEFAULTS {
        s.params
            .insert(id.to_owned(), ParamValue::F32(default * 0.5 + 0.75));
    }
    s.fields
        .insert("mpe_mode".into(), u32::from(Mode::Off.code()).to_string());
    serde_json::to_string(&s).unwrap()
}

#[test]
fn every_0_1_0_parameter_id_is_kept_and_the_new_ones_are_only_added() {
    let old = state(DEFAULT_0_1_0);
    assert_eq!(old.version, "0.1.0");
    assert_eq!(old.params.len(), 120, "0.1.0 saved 120 parameters");
    let p = If20Test::default();
    let ptrs: std::collections::BTreeMap<String, ParamPtr> = p
        .params()
        .param_map()
        .into_iter()
        .map(|(id, ptr, _)| (id, ptr))
        .collect();
    for (id, value) in &old.params {
        let ptr = ptrs
            .get(id)
            .unwrap_or_else(|| panic!("0.1.0's {id} is gone"));
        let same_kind = matches!(
            (ptr, value),
            (ParamPtr::FloatParam(_), ParamValue::F32(_))
                | (ParamPtr::IntParam(_), ParamValue::I32(_))
                | (ParamPtr::BoolParam(_), ParamValue::Bool(_))
                | (
                    ParamPtr::EnumParam(_),
                    ParamValue::I32(_) | ParamValue::String(_)
                )
        );
        assert!(same_kind, "{id} changed kind: {ptr:?} vs 0.1.0's {value:?}");
    }
    let added: Vec<&str> = ptrs
        .keys()
        .filter(|id| !old.params.contains_key(*id))
        .map(String::as_str)
        .collect();
    let mut expected: Vec<&str> = EXPRESSION_DEFAULTS.iter().map(|&(id, _)| id).collect();
    expected.sort_unstable();
    assert_eq!(added, expected);
    assert_eq!(ptrs.len(), 120 + EXPRESSION_DEFAULTS.len());
    // Each new parameter's own default is the value that plays as 0.1.0 did.
    for (id, value) in EXPRESSION_DEFAULTS {
        // SAFETY: the pointer is `p`'s, alive here.
        assert_eq!(unsafe { ptrs[id].default_plain_value() }, value, "{id}");
    }
    assert_eq!(p.ms20_params().routing_target(), Routing::default());
}

/// Through the plug-in's CLAP entry: the 0.1.0 states, then this build's own.
#[test]
fn saved_states_load_through_clap() {
    let host = host();
    unsafe { assert!((if20_plugin::clap_entry.init.unwrap())(c"".as_ptr())) };
    let fresh = Instance::new(&host).save();
    for fixture in [DEFAULT_0_1_0, PATCH_0_1_0] {
        let saved = state(fixture);
        let instance = Instance::new(&host);
        instance.load(&moved(&fresh));
        instance.load(fixture);
        let now = instance.save();
        // Every 0.1.0 parameter where the state put it, exactly.
        for (id, value) in &saved.params {
            assert_eq!(j(now.params.get(id)), j(Some(value)), "{id}");
        }
        // The new ones as 0.1.0 played.
        for (id, value) in EXPRESSION_DEFAULTS {
            assert_eq!(f32_of(&now, id), value, "{id}");
        }
        assert_eq!(
            now.fields["mpe_mode"],
            u32::from(Mode::Auto.code()).to_string()
        );
        assert_eq!(now.fields["state_version"], STATE_VERSION.to_string());
        assert_eq!(now.fields["cables"], saved.fields["cables"]);
        if fixture == DEFAULT_0_1_0 {
            // A 0.1.0 default state is a fresh instance.
            assert_eq!(j(&now.params), j(&fresh.params));
        }
    }
    let patch = state(PATCH_0_1_0);
    assert_eq!(f32_of(&patch, "lp_cut"), 4.2);
    assert_eq!(j(&patch.params["voices"]), j(ParamValue::I32(6)));
    assert_eq!(j(&patch.params["quality_hi"]), j(ParamValue::Bool(true)));

    // This build's own state, with the new parameters moved, loads back unchanged.
    let first = {
        let a = Instance::new(&host);
        a.load(PATCH_0_1_0);
        let mut s = a.save();
        s.params
            .insert("velocity_curve".into(), ParamValue::F32(-40.0));
        s.params
            .insert("timbre_filter".into(), ParamValue::F32(2.5));
        s.params
            .insert("midi_bend_range".into(), ParamValue::F32(12.0));
        s.fields
            .insert("mpe_mode".into(), u32::from(Mode::Lower.code()).to_string());
        a.load(&serde_json::to_string(&s).unwrap());
        a.save()
    };
    let b = Instance::new(&host);
    b.load(&moved(&fresh));
    b.load(&serde_json::to_string(&first).unwrap());
    let second = b.save();
    assert_eq!(j(&second.params), j(&first.params));
    assert_eq!(second.fields, first.fields);
    assert_eq!(f32_of(&second, "midi_bend_range"), 12.0);
    assert_eq!(
        second.fields["mpe_mode"],
        u32::from(Mode::Lower.code()).to_string()
    );
    drop(b);
    unsafe { (if20_plugin::clap_entry.deinit.unwrap())() };
}

/// The cables and 0.1.0's MIDI learn bindings, as the plug-in's parameters hold them after the
/// load (the persisted fields, through `filter_state` as nih-plug runs it).
#[test]
fn a_0_1_0_patch_s_cables_and_midi_bindings_load() {
    let mut saved = state(PATCH_0_1_0);
    If20Test::filter_state(&mut saved);
    let p = If20Test::default();
    p.params().deserialize_fields(&saved.fields);
    let m = p.ms20_params();
    assert_eq!(
        m.cables.snapshot(),
        vec![SavedCable {
            from: "mg_tri".into(),
            to: "lp_cv".into(),
            color_idx: 2,
        }]
    );
    let lp = learnable_index("lp_cut").unwrap();
    let hp = learnable_index("hp_cut").unwrap();
    assert!(matches!(m.midi_map.incoming(0, 21), Incoming::Assigned(i) if i == lp));
    assert!(matches!(m.midi_map.incoming(3, 22), Incoming::Assigned(i) if i == hp));
    assert!(matches!(m.midi_map.incoming(0, 22), Incoming::Unassigned));
    assert_eq!(m.mpe_mode(), Mode::Auto);
    assert_eq!(
        m.state_version.load(std::sync::atomic::Ordering::Relaxed),
        STATE_VERSION
    );
}
