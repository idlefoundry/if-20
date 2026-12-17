# The typed voice's first note

Made on the Linux workstation with ngspice 47 on 2026-10-07, from the twelve typed voice
sections. This is an uncalibrated first note at default solver tolerances,
not the later convergence study or reference set. KLM-128's noise,
sample-and-hold, modulation VCA and wheel are still pending. The phones'
two 4.7k input loads are present; there is no external output load.

`voice.wav` is the volume wiper in volts: mono 96 kHz, 32-bit IEEE float,
where 1.0 is 1 V. `voice-listen.wav` removes the mean DC and applies 5 ms
fades at both ends, without normalising. Both files have 53984 frames and
last 0.562333 s, including the previous-note release before the new key press.
The native simulation continues to 1.550004 s to verify the release cutoff
remains below its threshold. Native rawfiles are retained locally, ignored
by Git. The exact decks, logs and settings are in `5ms/`, `50ms/` and `full/`.
`note.json` collects every setting, the machine, costs and measurements.
The earlier unpressed-key failure is retained in `../voice-unpressed/`.

D23 starts the operating point with key 24 held. Its release begins at 10 us
and finishes at 20 us, with no .ic or UIC. Both VCOs start without current
kicks, and MG has no kick. A VCO kick is permitted only if its last 10 ms
after release stay within 1 uV; neither needs one here. The key is pressed
again at 50.004 ms, held for 0.5 s, then released with a 10 us contact edge.

VCO1 first meets the ten-cycle period limit at 23.751 ms, and VCO2 at
22.132 ms. Period deviation from the ten-cycle mean and cycle-to-cycle
change must both be within 0.1 percent. Their last startup windows'
cycle-to-cycle changes are 0.01684 and 0.01915 percent.
Every EG1 output settles at 32.687 ms and is confirmed at 42.687 ms;
every EG2 output settles at 20.419 ms and is confirmed at 30.419 ms.
Settling means remaining within 0.1 percent of the released excursion,
with a 1 uV floor, about its measured final plateau for 10 ms. EG1's and
EG2's released outputs have nonzero plateaus, retained in the JSON.
The full run independently confirms these same times before its key press.

The output pitch is about 551.286 Hz by normalised autocorrelation, with
correlation 0.999801. VCO1 and VCO2 are 551.892 and 551.118 Hz over
0.250004 to 0.500004 s. Two detuned oscillators do not give one exact
repeating period. The earlier mean-crossing estimate of 949.359 Hz
counted extra waveform crossings and is retained only as a rejected
diagnostic. The periodic estimator passes the complex-wave regression test.

The output envelope uses centred one-period RMS, subtracting each window's
mean, with 1.8125 ms resolution. Its 10 to 90 percent attack is 5.009 ms;
the first 10 percent crossing is 14.960 ms after key press. Its decay from
the peak to within 10 percent of the sustain excursion is 56.813 ms.
The sustained RMS is 4.414 percent of the onset peak, despite SUSTAIN at 1.
That is measured behaviour of the present circuit and models, not a level
correction. Release from 90 to 10 percent is 1.940 ms; it remains 60 dB
below the note's peak RMS from 12.329 ms after key-off. The threshold is
49.020 uV RMS. Electrical envelope timing faster than one carrier period
cannot be resolved precisely by this output measurement.

The only solver options are Gear order 2 and a 2 us maximum step, at
25 degrees Celsius. Each prefix has a 120 CPU second cap. The full run's
cap is 2023 CPU seconds, four times the 50 ms measured rate times its
requested duration, plus 30 CPU seconds. The full run takes 462.433 CPU
seconds, or 298.343 CPU seconds per simulated second with the VCOs active.
It accepts 1063686 points and finishes without a simulator error.
The timing record distinguishes simulated duration from exported duration.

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

Run `CARGO_BUILD_JOBS=4 CARGO_TARGET_DIR=target ionice -c3 cargo run -p ms20-lab
--release -- note <new-out-dir>` from this worktree at nice 19. It measures
the prefixes, proves both settling conditions, runs the note and writes the
WAVs, JSON and timing record. `note-analyse <out-dir>` reuses a locally
retained full rawfile to run the same validation, measurements and export
without another simulation. Pitch analysis added in commit 9d44c0a leaves both WAVs byte-identical
to the initial export at simulation commit 5787d4b. The current timing
record is generated by commit f70ad60.

`typed_voice_joins_and_runs_five_ms` runs the actual joined voice.
`voice_validation_rejects_nan_short_missing_coarse_and_wrong_rails` and
`voice_runner_fails_on_missing_ngspice` enforce its failure guards.
`startup_requires_ten_cycles_within_point_one_percent_and_rejects_invalid_ramps`
and `both_envelopes_must_settle_before_the_second_key_press` enforce D23.
`periodic_pitch_recovers_a_complex_wave_with_extra_mean_crossings` rejects
using extra crossings as the fundamental.
`output_pitch_and_envelope_recover_a_known_modulated_carrier` checks
pitch and envelope against an independent 500 Hz test signal.
