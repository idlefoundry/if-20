# Listening diagnostic and default-note preview

[Open the private listening page](https://[tailnet-host-redacted]:8443/).
This is the standing delivery URL, verified from oma-laptop. Browser playback
uses a 48 kHz, 16-bit derivative raised to a comfortable listening level; the
96 kHz originals and all validation labels are retained.

| Note | How it was made and current status |
| --- | --- |
| Whole-circuit single-VCO diagnostic, key 24, D55 trims, VCO1 sawtooth audible, mixer_two zero, 0.5 s hold and 1 s release | Exported on omarchy from the complete retained whole-L1 run made with ngspice 47. L1 is Gear order 2, reltol 1e-3, trtol 7 and 2 us maximum step. This is unvalidated listening audio: oscillator readiness and the chain-versus-whole period comparison failed. No new transient was run. |
| Planned default two-VCO chain | Control L1, oscillators L3, filters L1 and output L1. The full chain and its accuracy acceptance remain incomplete after D58 and D62. No qualified default-chain WAV exists. |

The diagnostic files are checked in under
[`preview/diagnostic-single-vco`](../../preview/diagnostic-single-vco/):
[`diagnostic-listen.wav`](../../preview/diagnostic-single-vco/diagnostic-listen.wav),
[`diagnostic-raw.wav`](../../preview/diagnostic-single-vco/diagnostic-raw.wav) and
[`diagnostic.json`](../../preview/diagnostic-single-vco/diagnostic.json).
Both WAVs are mono 96 kHz, 32-bit IEEE float. Raw sample 1.0 equals 1 V at the
main output. The listening copy starts 5 ms before the new key, removes DC and
adds 5 ms fades. Its complete one-second release is retained. Neither file is
normalized. The pair totals less than 5 MB.

The metadata retains the exact setup, solver, trims, source hashes, failed
readiness and failed whole comparison. Reproduce from the retained original
cache using `cargo run --offline --example diagnostic_wav -- SOURCE OUTPUT`;
this command performs conversion only. It requires omarchy and ngspice 47 for
source identity but never launches a transient.

The [chain-note report](../work/chain-note-report.md),
[joined-fixture report](../work/chain-joined-report.md) and their evidence retain
the unresolved accuracy limits. Listening does not satisfy reference acceptance.
