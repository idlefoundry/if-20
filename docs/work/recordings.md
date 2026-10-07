# Worker brief: what the recordings of real units show

Written 2026-10-07 by the lead for one Codex worker. Read `AGENTS.md`, `docs/brief.md` (its rule on
recordings and deliverable 16), `docs/decisions.md` (D36), `docs/circuit/sources/recordings.tsv` and
the TR-808's `~/Code/808-circuit/docs/circuit/recordings.md` first.

## The task and why

The brief's deliverable 16 compares the reference with recordings of real units, measured with the
same code that measures the reference. The reference is not made yet (its solver settings wait on
the owner), but the recordings can be measured now, so that the comparison is ready when it is.
The owner approved and the lead downloaded (D36), into `~/.cache/ms20-sources/recordings/`:

- Polynominal's five WAVs of a 1978 unit ("fully working and calibrated"; filter production not
  stated): `polynominal-lpms20.wav` (the low-pass filter with resonance), `trims20.wav`,
  `sawms20.wav` (triangle and saw), `widthms20.wav` (a pulse-width sweep), `lfoms20.wav` (the
  modulation generator). Private measurement only: never commit or copy them anywhere else.
- Alchemy Studio's ZIP of raw VCO takes (2003): VCO1's triangle, saw, five pulse widths and
  noise, VCO2's saw and two pulses, Cs of several octaves (the readme's note numbers 36 to 108).
  Free to distribute with its readme; still keep the audio out of git.

1. **Check each file against its manifest hash first** (fail if one differs).
2. **Measure, with the lab's measuring code** (extend `crates/ms20-lab/src/measurements.rs` where
   it lacks a measure, with tests on synthetic signals that fail on NaN and short input):
   - every steady tone: its pitch (and the cents from equal temperament at A = 440 Hz), its first
     twenty harmonics' levels relative to the fundamental, and its waveform's shape: for a saw, the
     ramp's linearity and the reset's duration; for a triangle, its symmetry; for a pulse, its duty
     cycle;
   - the pulse-width sweep: the duty cycle's range, from its start to its end;
   - the resonant low-pass recording: the resonance's frequency and its sharpness through the clip
     (a spectrogram's peak), whether it self-oscillates and at what frequency;
   - the modulation generator: its rate or rates and its waveform's shape;
   - the noise: its spectrum's slope in third-octave bands.
   Never level: the recording chains' gains are unknown (the brief).
3. **`docs/circuit/recordings.md`**: per file, its provenance (from the manifest), what it is, what
   was measured, in tables; what each measure can and cannot tell about the circuit (for example
   the pulse-width range against VCO1's PW control, the saw's reset against assumption A15 and
   D38's reset, the triangle's symmetry, the tuning spread between octaves against the keyboard's
   halving and the VCOs' scaling); and which measures the reference set will be compared on, with
   the reference notes they need (by name from `reference-plan.md`, or a note to add).

## Don't touch

`docs/decisions.md`, `docs/work/STATUS.md`, `docs/circuit/assumptions.md` (the lead's), the
sections, cards, trims, solver options, `main`, any other branch, any remote, the recordings
themselves (read only, never copied into the repository), `~/Code/ms20-reference`, other
repositories, the machine's settings, other agents' processes. No push, no merge, no download.

## Done when

- Every recording is hash-checked and measured; the measures have tests.
- `docs/circuit/recordings.md` holds the tables and what each measure can tell.
- `REQUIRE_NGSPICE=1 cargo test --workspace`, fmt and clippy pass.
- `docs/work/recordings-report.md`: at most 30 lines of plain prose.

Commit as you go on your branch, `w/recordings`; nothing left uncommitted at the end.

## Stop rule

Three experiments in a row without an identified cause, two hours on one failure, or anything
outside this task: stop, commit, and write the report.
