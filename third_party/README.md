# Shared plug-in dependencies

Run `python3 scripts/prepare-deps.py` from the repository root before using Cargo directly
(`python` on Windows). The bundle and standalone scripts run it for you. Repeat after changing
the plugin-kit revision or any patch. The first run needs network access for any dependencies
Cargo has yet to download. After that, `CARGO_NET_OFFLINE=true` works with a populated cache.

The script reads the locked Cargo graph, including the desktop application, and stages files
from [plugin-kit at 2052ab55](https://github.com/idlefoundry/plugin-kit/tree/2052ab554a3c2dda247a6d3058c9c94fb87cb868/third_party)
in the ignored `third_party/kit/` directory. It applies patches to a temporary copy before
replacing the staged tree. Cargo's checkout stays untouched.

- The [nih-plug manifest](nih-plug/Cargo.toml) points at the staged library. The workspace
  patch gives the plug-in and MIDI Learn one copy of that library. Its derive macro, baseview,
  softbuffer and the production standalone host come directly from the same revision.
- The VST3 and Audio Unit builds use clap-wrapper 0.16.0 with the CLAP 1.2.6 headers. The
  Audio Unit also uses AudioUnitSDK 1.1.0. The separate Steinberg VST3 SDK comes from the
  bundle scripts. Its licence remains here.

## Local changes

- [CLAP event timing](patches/clap-first-event.patch) lets the first automation point split
  the block at its timestamp. The [host test](../crates/if20-plugin/tests/sample_accurate.rs)
  compares both channels with a host that splits the audio at the same frame.
- The [event loop patch](patches/event-loop.patch) builds native event loops only for the legacy
  standalone and VST3 features. The shipped VST3 uses the CLAP wrapper.
- [Audio Unit offline rendering](patches/auv2-offline-render.patch) forwards the host's
  offline flag through the CLAP render extension so bounces still select ULTRA. The
  [offline-render test](../crates/if20-plugin/tests/auv2_offline_render.rs) checks the
  property on every platform.

When updating plugin-kit, update the revision in both Cargo manifests, compare the local
nih-plug manifest with the kit's, refresh the lockfile and drop patches already upstream.
Run preparation again, regenerate `THIRD-PARTY-NOTICES.txt` with `python3 scripts/notices.py`
and check the plug-in and standalone builds.
