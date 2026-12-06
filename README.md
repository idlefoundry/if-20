# The MS-20's voice in SPICE

Ground truth for a circuit-derived MS-20 plug-in: the Korg MS-20's voice (early production,
with the Korg35 filters) transcribed from Korg's service manual into typed Rust, written as
ngspice netlists, and a set of reference notes simulated by ngspice 47. The brief is
[`docs/brief.md`](docs/brief.md); every decision is in [`docs/decisions.md`](docs/decisions.md);
the work in progress is in [`docs/work/STATUS.md`](docs/work/STATUS.md).

## What is here

| Path | What |
|---|---|
| `crates/ms20-circuit` | The transcription as data and the device models from data sheets |
| `crates/ms20-lab` | Netlists from the transcription, ngspice runs, calibration, the reference and the checks |
| [plugin-kit](https://github.com/idlefoundry/plugin-kit) | `plugin-kit-spice`, the ngspice runner every Idle Foundry lab shares |
| `docs/circuit/` | Sources, the revision modelled, the transcription by block, components, assumptions, and later the reference and its reviews |
| `docs/work/` | The lead's status file, the workers' briefs and their reports |
| `scripts/` | `ngspice.sh` (a run by hand in the machine's slots, at nice 19) |

## Windows build check

From PowerShell, run `./scripts/check-windows.ps1` with a Rust toolchain that supports
`x86_64-pc-windows-msvc`. It checks every workspace target, including tests and examples.
Fresh runs of the lab's original convergence study require Linux load and child CPU accounting.

## Status

Started 2026-10-06. No reference yet; see `docs/work/STATUS.md`.
The owner's MS-20 clone is the final sound benchmark (D79). The
[capture plan](docs/work/owner-ms20-reference.md) starts with identifying that
unit and recording chain; no owner capture has been received yet.

## Licence

GPL-3.0-or-later. "Korg" and "MS-20" appear in these documents only as facts about the
instrument modelled.
