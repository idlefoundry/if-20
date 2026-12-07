# Vendored sources for the Audio Unit

The IF-20's Audio Unit (version 2) is clap-wrapper's AUv2 wrapper around the CLAP bundle,
built by `crates/if20-plugin/scripts/package-macos.sh` through
`crates/if20-plugin/scripts/auv2/CMakeLists.txt`. Its sources are vendored here so that a fresh
clone or a CI runner builds the component with no checkout of plugin-kit beside it (it used to
need `PLUGIN_KIT_ROOT`, default `~/Code/plugin-kit/third_party`).

The three directories are copied from the CA-72
([idlefoundry/ca-72](https://github.com/idlefoundry/ca-72), `third_party/`, at commit
`bd7f5ad8`), which builds the same wrapper around another NIH-plug instrument:

| Directory | Upstream | Notes |
|---|---|---|
| `clap/` | free-audio/clap 1.2.6 | Unmodified; `clap/VENDORED.md` |
| `clap-wrapper/` | free-audio/clap-wrapper 0.16.0 | Patched; `clap-wrapper/PATCHES.md` |
| `AudioUnitSDK/` | apple/AudioUnitSDK 1.1.0 | Unmodified; `AudioUnitSDK/VENDORED.md` |

The `decisions.md` and issue numbers in those files are the CA-72's. The clap-wrapper patches
fix NIH-plug and AUv2 behaviour that is not specific to the CA-72: parameter changes from any
thread, saved state including the host's latest changes, restored values visible at once,
parameter order, editor changes flushed while the host is stopped, channel pitch bend kept as
MIDI, a presence-only occlusion capability that hosts without it ignore, and (the IF-20's own
change 8) the host's offline-render flag passed on to the plugin.

Each tree's SHA-256 is computed from its directory, leaving out its own record file
(`VENDORED.md`, or `PATCHES.md` for clap-wrapper), as:

```sh
find . -type f ! -name VENDORED.md ! -name PATCHES.md -print0 | LC_ALL=C sort -z | xargs -0 shasum -a 256 | shasum -a 256
```

| Tree | SHA-256 |
|---|---|
| `clap/` (unmodified, as in `clap/VENDORED.md`) | `67259d07eca07bb095486e09c7d177a3d4f6217ffc48c95bcb409b1bfadbbb57` |
| `AudioUnitSDK/` (unmodified, as in `AudioUnitSDK/VENDORED.md`) | `8a49a7e53a5e0f8fe4518671e1ab35a232a0117cf820df87ab5c58a9ce7a86bd` |
| `clap-wrapper/` upstream v0.16.0 as copied, before the patches (`clap-wrapper/PATCHES.md`) | `8a2ba5677ba806cee610fef7247df7787fc34455f07608c9181eedd76026b8ae` |
| `clap-wrapper/` as vendored here, with the patches applied | `0238053e9fa3842cff891f7c2b71fdc3f2512b2a7341416418106a833191debc` |

The patched clap-wrapper hash differs from the pristine one because `PATCHES.md`'s changes edit
`src/wrapasauv2.cpp`, `src/detail/auv2/` and the files it lists; recompute it after any update.

To update, take the CA-72's copies at a newer commit (or follow `clap-wrapper/PATCHES.md`),
then build and validate the component on a Mac (`package-macos.sh`, then `scripts/validate.sh`
for auval and pluginval).
