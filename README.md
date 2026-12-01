# IF-20

IF-20 is a circuit-derived synthesizer plug-in based on the Korg MS-20. The
workspace contains the real-time voice and the SPICE lab that models the early
production voice with Korg35 filters from the service manual.

## Build and test the plug-in

Run these commands from the repository root with Rust 1.97 or newer. The
plug-in embeds the checked-in panel assets and calibration tables.

On Windows x86-64, build and package VST3 and CLAP in PowerShell.

```powershell
.\crates\if20-plugin\scripts\package-windows.ps1 -NoInstall
```

The script builds the release library and runs a headless CLAP smoke test.
It writes `IF-20.vst3` and `IF-20.clap` to `target/bundled/` by default.
`-NoInstall` keeps the bundles in the build output.

On macOS, the [packaging script](crates/if20-plugin/scripts/package-macos.sh)
builds and ad-hoc signs VST3, CLAP, and AUv2 bundles. It requires CMake and a
local `plugin-kit` checkout with the third-party AUv2 sources. Set
`PLUGIN_KIT_ROOT` if that checkout is outside `~/Code/plugin-kit`.

```sh
INSTALL=0 bash crates/if20-plugin/scripts/package-macos.sh
```

On Linux, the [CLAP install script](scripts/install-linux-clap.sh) builds the
release library and installs it as `~/.clap/if-20.clap`.

Run the plug-in's headless Cargo tests with the following command.

```sh
cargo test -p if20-plugin
```

## What is here

| Path | What |
|---|---|
| [`crates/if20-plugin`](crates/if20-plugin) | The VST3 and CLAP plug-in, editor, presets, and plug-in tests |
| [`crates/ms20`](crates/ms20) | The real-time voice used by the plug-in |
| `crates/ms20-circuit` | The transcription as data and the device models from data sheets |
| `crates/ms20-lab` | Netlists from the transcription, ngspice runs, calibration, the reference and the checks |
| [plugin-kit](https://github.com/idlefoundry/plugin-kit) | `plugin-kit-spice`, the ngspice runner every Idle Foundry lab shares |
| `docs/circuit/` | Sources, the revision modelled, the transcription by block, components, assumptions, and later the reference and its reviews |
| `docs/work/` | The lead's status file, the workers' briefs and their reports |
| `scripts/` | `ngspice.sh` (a run by hand in the machine's slots, at nice 19) |

## Status

The owner made [hardware reference captures on 2026-11-23](docs/calibration/reference-2026-11-23.md).
The analysis and calibration are exercised by the `reference_2026_11_23*`
tests in [`crates/ms20-lab/tests`](crates/ms20-lab/tests).

See the [SPICE brief](docs/brief.md) for the circuit lab baseline, the
[real-time brief](docs/brief-realtime.md) for the voice model's scope, and
[work status](docs/work/STATUS.md) for accepted work and open items.
Project decisions are recorded in [`docs/decisions.md`](docs/decisions.md).

## Licence

GPL-3.0-or-later. "Korg" and "MS-20" appear in these documents only as facts about the
instrument modelled.
