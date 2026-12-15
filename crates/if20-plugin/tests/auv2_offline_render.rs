//! The Audio Unit tells the plugin when a host bounces offline (clap-wrapper change 8), so a
//! bounce switches the IF-20 to ULTRA on its own. The AU is built and validated only on macOS
//! (`auval -strict` in the packaging job); this checks, on every system, that the staged
//! wrapper still declares, reports and forwards `kAudioUnitProperty_OfflineRender`.
//! `smoke_clap` checks the plugin's side (the render extension accepts both modes), and the
//! offline allocation tests check that an offline block renders in ULTRA without allocating.

use std::path::Path;

fn wrapper() -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../third_party/kit/clap-wrapper/src/wrapasauv2.cpp");
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The body of `WrapAsAUV2::<name>(`, up to the next method.
fn method(source: &str, name: &str) -> String {
    let head = format!("WrapAsAUV2::{name}(");
    let start = source
        .find(&head)
        .unwrap_or_else(|| panic!("{head} not found"));
    let rest = &source[start + head.len()..];
    let end = rest.find("\nOSStatus WrapAsAUV2::").unwrap_or(rest.len());
    rest[..end].to_string()
}

#[test]
fn the_audio_unit_declares_reports_and_forwards_offline_render() {
    let source = wrapper();
    let info = method(&source, "GetPropertyInfo");
    let get = method(&source, "GetProperty");
    let set = method(&source, "SetProperty");
    for (name, body) in [
        ("GetPropertyInfo", &info),
        ("GetProperty", &get),
        ("SetProperty", &set),
    ] {
        assert!(
            body.contains("case kAudioUnitProperty_OfflineRender:"),
            "{name} does not handle kAudioUnitProperty_OfflineRender"
        );
    }
    let case = &set[set.find("case kAudioUnitProperty_OfflineRender:").unwrap()..];
    let case = &case[..case
        .find("return noErr;")
        .expect("the case ends with noErr")];
    for needed in [
        "_ext._render",
        "->set(",
        "CLAP_RENDER_OFFLINE",
        "CLAP_RENDER_REALTIME",
        "has_hard_realtime_requirement",
        "kAudioUnitErr_InvalidPropertyValue",
        // A plugin refusing the mode: an error, and the cached flag left as it was.
        "if (!render->set(",
        "kAudioUnitErr_CannotDoInCurrentContext",
    ] {
        assert!(
            case.contains(needed),
            "SetProperty(OfflineRender) lacks {needed}"
        );
    }
    // The flag is stored only after the plugin took the mode, and read and written atomically.
    let refusal = case.find("kAudioUnitErr_CannotDoInCurrentContext").unwrap();
    let store = case
        .find("_offlineRender.store(offline)")
        .expect("an atomic store");
    assert!(
        store > refusal,
        "the flag is set before the plugin's answer"
    );
    assert!(get.contains("_offlineRender.load()"));
    let header = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../third_party/kit/clap-wrapper/src/detail/auv2/auv2_base_classes.h"),
    )
    .unwrap();
    assert!(header.contains("std::atomic_bool _offlineRender{false};"));
    // Writable, one UInt32.
    let declared = &info[info.find("case kAudioUnitProperty_OfflineRender:").unwrap()..];
    let declared = &declared[..declared.find("return noErr;").unwrap()];
    assert!(declared.contains("outWritable = true;"));
    assert!(declared.contains("outDataSize = sizeof(UInt32);"));
}
