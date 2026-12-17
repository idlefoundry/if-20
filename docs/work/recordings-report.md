Completed the recordings brief on w/recordings, on the Linux workstation, 2026-10-07.
All six downloads matched their manifest SHA-256 hashes and byte counts before decoding.
The five Polynominal WAVs were read in place; eleven Alchemy WAVs were decoded in memory.
No audio was extracted to disk, copied to the worktree, changed or committed.

The tables in docs/circuit/recordings.md and recordings-data.json cover all 16 WAVs.
They include 67 Alchemy tones, two Polynominal tones, four pulse snapshots and one carrier snapshot.
Every available harmonic through twenty, pitch, cents and the requested waveform shapes are recorded.
The pulse trajectory, resonant ridge and apparent widths, modulation proxies and noise slope are retained.
The reusable Rust measurements take the actual sample rate and are ready for reference signals.
The driver checks hashes first and regenerates both the JSON and marked tables; its --check fails on drift.
The data record Linux workstation and measurement-code commit 03bdb08.

Alchemy VCO1 sounds an octave below its centre-note labels; VCO2 follows them.
The narrowest VCO1 pulse file contains four tones rather than the readme's usual seven.
The recorded positive-duty sweep spans 41.26 to 83.11 percent, with start/end means 42.75 and 81.06.
The 32 to 54 us recorded resets cannot distinguish A15 or D38's 1.3 us capacitor discharge.
The low-pass ridge starts near 19.2 kHz, but undocumented inputs prevent confirming self-oscillation.
The modulation clip contains a carrier; differing broad proxy peaks do not establish a direct MG rate or shape.
No absolute recording level is compared, and both sets' filter production remains unspecified.

The document maps comparisons to reference-plan.md and proposes isolated oscillator series,
a known pulse sweep, direct MG exports, and an input-muted resonant filter note for the lead.
Final debug workspace tests with REQUIRE_NGSPICE=1 and MS20_REQUIRE_RECORDINGS=1 passed: 147 tests.
The existing factory adjustment re-derivation test remains ignored; fmt and clippy with -D warnings passed.
Fifteen recording tests include six Python driver cases and exact regeneration of all cached sources.
For the circuit-plugin skill: Check sounding octaves against sample labels and retain recording-band limits on resets.
