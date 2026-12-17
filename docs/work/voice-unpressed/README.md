# The typed voice's first run

Made on the Linux workstation with ngspice 47, on 2026-10-07. This directory records a
startup failure. No WAV or output pitch and envelope measurement exists.
The simulator finished both prefixes; the note command's startup guard failed.

`note.json` collects the settings, costs and observed keyboard CV and ramps.
`5ms/` and `50ms/` retain the exact executable decks, logs and settings. Their
native binary rawfiles remain locally and are ignored by Git. `timing.md` is
the command's timing record; `../../circuit/timing.md` adds the interpretation.

The patch is `Controls::default()` at `2c66ae6`, rather than a newly inferred
owner's-manual patch. Positions are electrical fractions, with no taper law.
Key 24 is selected. Portamento is 0, master tune 0.5 and interval 0.5. VCO1's
range has two ladder sections (8 foot), and VCO2's has four (8 foot). Both
waveforms are saws. Pulse width is 0. Both mixer levels are 1; pitch MG and EG1
depths are 0. The high-pass cutoff is 0, the low-pass cutoff is 1, and both
filters' peak, EG depth and modulation depth are 0. EG1 delay, attack and
release are 0. EG2 hold, attack, decay and release are 0; sustain is 1. MG rate
and shape are 0.5. Volume is 0.1. Wheel is 0.5 and its button is released;
the wheel's parts are pending. No cable is patched. The unused ESP controls
are each 0.5; the ESP is outside this voice.

The archive's provisional trim fractions are keyboard ratio 0.48486328125,
keyboard null 0.241943359375, VCO1 pitch 0.389385714671, VCO1 null 0, VCO2
pitch 0.266937808247, VCO2 null 0, high-pass 0.515991210938, low-pass
0.516015625, sample-and-hold null 0.328125, modulation VCA 0.359375, and noise
0.7625066394028127. The typed shape's unused EG1 null and ESP null placeholders
are 0.5. The auxiliary and ESP trim fields do not yet instantiate those parts.
These are isolated archive solutions, not a calibration of the new models.
The archive intended octave pitch ratios and null, the concert C3 to C6
convention at 1 to 8 V in the 8 foot VCO range, and 500 Hz filters at cutoff
0.5 and peak 1. Key 24's earlier intended output pitch was 523.251 Hz; that
intention is unverified here.

The freely computed operating point has the key unpressed. The prefixes put
the next key press at 10 s so that all their data precede the note. The hold
is 0.5 s with 10 us contact edges. VCO1, VCO2 and MG receive 1 uA kicks at
1.02 ms, with 10 us rise, plateau and fall. No .ic or UIC is present. The
only solver choices are Gear order 2 and a 2 us maximum step, at 25 degrees
Celsius. All other tolerances are ngspice's defaults. Each prefix is bounded
by `ulimit -t 120`, inside the kit's slot and shared timing lock.

Run `CARGO_BUILD_JOBS=4 CARGO_TARGET_DIR=target ionice -c3 cargo run -p ms20-lab
--release -- note <new-out-dir>` from this worktree at nice 19. It writes its
settings and logs before reporting a failure. A successful startup would press
the key at 60 ms, hold 0.5 s, simulate up to 1 s after release, then export
through the first sustained fall of 60 dB or the time limit. Its full-note CPU
bound is four times the 50 ms measured rate times the requested duration, plus
30 CPU seconds, with a 120 CPU second floor. No full-note path was run here.

The WAV path reuses the earlier linear interpolation at 768 kHz and 513-tap
Blackman low-pass at 44 kHz, producing mono 96 kHz 32-bit float samples where
1.0 is 1 V. The listening path removes the mean DC and adds 5 ms end fades,
without normalising. Output pitch uses rising mean crossings; both VCO ramps
are also measured separately. The output envelope uses one-period centred RMS
with each window's mean removed. Its timing resolution is one carrier period;
with sustain at 1, a separate decay may not be resolved. These measurement
paths pass the known-carrier synthetic test, but have no live note result.

`typed_voice_joins_and_runs_five_ms` exercises the actual joined voice.
`voice_validation_rejects_nan_short_missing_coarse_and_wrong_rails` and
`voice_runner_fails_on_missing_ngspice` enforce the failure guards.
`startup_requires_five_steady_cycles_and_rejects_stopped_or_invalid_ramps`
enforces the startup requirement; the full note does not bypass it.
`output_pitch_and_envelope_recover_a_known_modulated_carrier` checks the
measurement path against a 500 Hz carrier with a known envelope.
