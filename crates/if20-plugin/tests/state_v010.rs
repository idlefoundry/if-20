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
use if20_plugin::params::{
    ParamDefault, SavedCable, EXPRESSION_DEFAULTS, STATE_VERSION, WAVE3_IDS, WAVE5_DEFAULTS,
};
use if20_plugin::If20;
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
    for (id, default) in WAVE5_DEFAULTS {
        s.params.insert(
            id.to_owned(),
            match default {
                ParamDefault::Bool(b) => ParamValue::Bool(!b),
                ParamDefault::F32(v) => ParamValue::F32(v + 50.0),
            },
        );
    }
    s.fields
        .insert("mpe_mode".into(), u32::from(Mode::Off.code()).to_string());
    s.fields.insert("macro_patch".into(), MOVED_MACROS.into());
    serde_json::to_string(&s).unwrap()
}

/// MACRO 1 on the low-pass cutoff, MACRO 6 on DRIVE (a state field, as nih-plug keeps it).
const MOVED_MACROS: &str = r#"{"macros":[[{"target":"lp_cut","depth":0.5}],[],[],[],[],[{"target":"drive","depth":-0.25}]]}"#;

/// Every Wave 5 parameter at its default and no MACRO assigned: as a state from before them
/// played.
fn assert_wave5_defaults(now: &PluginState, p: Option<&If20>) {
    for (id, default) in WAVE5_DEFAULTS {
        let want = match default {
            ParamDefault::Bool(b) => j(ParamValue::Bool(b)),
            ParamDefault::F32(v) => j(ParamValue::F32(v)),
        };
        assert_eq!(j(now.params.get(id)), want, "{id}");
    }
    let macros: serde_json::Value = serde_json::from_str(&now.fields["macro_patch"]).unwrap();
    assert!(
        macros["macros"]
            .as_array()
            .unwrap()
            .iter()
            .all(|l| l.as_array().unwrap().is_empty()),
        "{macros}"
    );
    if let Some(p) = p {
        assert!(p.ms20_params().macro_patch.patch.saved().is_empty());
    }
}

#[test]
fn every_0_1_0_parameter_id_is_kept_and_the_new_ones_are_only_added() {
    let old = state(DEFAULT_0_1_0);
    assert_eq!(old.version, "0.1.0");
    assert_eq!(old.params.len(), 120, "0.1.0 saved 120 parameters");
    let p = If20::default();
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
    // Only Wave 3's eleven and Wave 5's eight were added.
    let mut expected: Vec<&str> = EXPRESSION_DEFAULTS
        .iter()
        .map(|&(id, _)| id)
        .chain(WAVE5_DEFAULTS.iter().map(|&(id, _)| id))
        .collect();
    expected.sort_unstable();
    assert_eq!(added, expected);
    assert_eq!(
        ptrs.len(),
        120 + EXPRESSION_DEFAULTS.len() + WAVE5_DEFAULTS.len()
    );
    assert_eq!(
        WAVE3_IDS.to_vec(),
        EXPRESSION_DEFAULTS
            .iter()
            .map(|&(id, _)| id)
            .collect::<Vec<_>>()
    );
    // Each new parameter's own default is the value that plays as 0.1.0 did.
    for (id, value) in EXPRESSION_DEFAULTS {
        // SAFETY: the pointer is `p`'s, alive here.
        assert_eq!(unsafe { ptrs[id].default_plain_value() }, value, "{id}");
    }
    for (id, value) in WAVE5_DEFAULTS {
        let plain = match value {
            ParamDefault::Bool(b) => f32::from(u8::from(b)),
            ParamDefault::F32(v) => v,
        };
        // SAFETY: the pointer is `p`'s, alive here.
        assert_eq!(unsafe { ptrs[id].default_plain_value() }, plain, "{id}");
    }
    // The parameters keep their order: 0.1.0's first, then Wave 3's, then Wave 5's last (the
    // host's lists and generic editors show them in this order).
    let order: Vec<String> = p
        .params()
        .param_map()
        .into_iter()
        .map(|(id, _, _)| id)
        .collect();
    let at = |id: &str| order.iter().position(|o| o == id).unwrap();
    let last_old = old.params.keys().map(|id| at(id)).max().unwrap();
    let first_w3 = WAVE3_IDS.iter().map(|id| at(id)).min().unwrap();
    let last_w3 = WAVE3_IDS.iter().map(|id| at(id)).max().unwrap();
    let w5: Vec<usize> = WAVE5_DEFAULTS.iter().map(|&(id, _)| at(id)).collect();
    assert!(
        last_old < first_w3,
        "a Wave 3 parameter moved before 0.1.0's"
    );
    assert!(w5.iter().all(|&i| i > last_w3), "a Wave 5 parameter moved");
    assert!(w5.windows(2).all(|w| w[0] < w[1]), "Wave 5's order changed");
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
        assert_wave5_defaults(&now, None);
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
        s.params.insert("macro3".into(), ParamValue::F32(64.0));
        s.params
            .insert("quality_ultra".into(), ParamValue::Bool(true));
        s.fields.insert("macro_patch".into(), MOVED_MACROS.into());
        a.load(&serde_json::to_string(&s).unwrap());
        a.save()
    };
    assert_eq!(f32_of(&first, "macro3"), 64.0);
    assert_eq!(j(&first.params["quality_ultra"]), j(ParamValue::Bool(true)));
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&first.fields["macro_patch"]).unwrap(),
        serde_json::from_str::<serde_json::Value>(MOVED_MACROS).unwrap()
    );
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
    If20::filter_state(&mut saved);
    let p = If20::default();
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

/// A Wave 4 state (layout 2: no ULTRA, MACROs or BYPASS) loaded over an instance that has them
/// moved plays as Wave 4 did: each at its default, no MACRO assigned.
#[test]
fn a_wave_4_state_loads_with_the_wave_5_parameters_at_rest() {
    let p = If20::default();
    let fresh = p.params().serialize_fields();
    let mut wave4 = state(PATCH_0_1_0);
    If20::filter_state(&mut wave4);
    for (id, _) in WAVE5_DEFAULTS {
        wave4.params.remove(id);
    }
    wave4.fields.remove("macro_patch");
    wave4.fields.insert("state_version".into(), "2".into());
    assert!(fresh.contains_key("macro_patch"));

    // The instance's MACROs moved first.
    let moved: PluginState = serde_json::from_str(&moved(&wave4)).unwrap();
    p.params().deserialize_fields(&moved.fields);
    assert!(!p.ms20_params().macro_patch.patch.saved().is_empty());

    let mut loaded = wave4.clone();
    If20::filter_state(&mut loaded);
    assert_eq!(loaded.fields["state_version"], STATE_VERSION.to_string());
    p.params().deserialize_fields(&loaded.fields);
    assert_wave5_defaults(&loaded, Some(&p));
}
