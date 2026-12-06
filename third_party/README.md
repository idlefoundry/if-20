# Vendored sources for the Audio Unit

The IF-20's Audio Unit (version 2) is clap-wrapper's AUv2 wrapper around the CLAP bundle,
built by `crates/if20-plugin/scripts/package-macos.sh` through
`crates/if20-plugin/scripts/auv2/CMakeLists.txt`. Its sources are vendored here so that a fresh
clone or a CI runner builds the component with no checkout of plugin-kit beside it (it used to
need `PLUGIN_KIT_ROOT`, default `~/Code/plugin-kit/third_party`).

The three directories are copied unchanged from the CA-72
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
MIDI, and a presence-only occlusion capability that hosts without it ignore.

Each `VENDORED.md` and `PATCHES.md` records its tree's SHA-256, computed from that directory as:

```sh
find . -type f ! -name VENDORED.md -print0 | LC_ALL=C sort -z | xargs -0 shasum -a 256 | shasum -a 256
```

To update, take the CA-72's copies at a newer commit (or follow `clap-wrapper/PATCHES.md`),
then build and validate the component on a Mac (`package-macos.sh`, then `scripts/validate.sh`
for auval and pluginval).
