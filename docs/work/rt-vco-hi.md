# Worker brief: the keyboard and the VCOs' HI model, against its CPU slice and ngspice

Written 2026-11-08 by the lead for one worker. Read the shared-machine rules, `docs/brief-realtime.md`
(the stage's frozen brief), the last records of `docs/decisions.md` (D100 to D114),
`docs/realtime/cost.md` and `docs/realtime/fidelity.md` (the filters' and EG2's HI sections, how
they were measured and guarded) first. Then the CA-72, the gold standard (`~/Code/ca-72`, read
with `git show github/main:<path>`): `docs/circuit/numerics.md` ("Real-time oscillator",
"Real-time keyboard circuit", "High Fidelity", "Potato") and its oscillator and keyboard code
under `crates/ca72`. The transcription: `docs/circuit/keyboard.md`, `vco1.md`, `vco2.md`.

## The task and why

HI is a model per block, held to ngspice (D108). The filters and EG2 have theirs (D111, D113);
this task builds the pitch path: **the keyboard's CV, trigger and portamento, the exponential
converters, and VCO 1 (triangle, saw, pulse with PW, and its noise position as the circuit
routes it) and VCO 2 (saw, square, pulse; the ring modulator is a later task), with PITCH, the
scales and MASTER TUNE.** Its slice is **0.6 us a 48 kHz sample** for all of it (D114).

1. **The model,** in `ms20::hi` (as you judge), every value and trim read from `ms20-circuit` as
   data, at the default build (`Build::REFERENCE_2026_11_06`, `Trims::REFERENCE_2026_11_06`) with
   the drawing selectable: the keyboard's network and portamento as their exact discrete-time
   equivalents where linear; each exponential converter's law from its transistors and its
   temperature-free card; each core's ramp and reset as the circuit makes them, the reset's
   timing and duration located within a sample (the pitch depends on it), band-limited at the
   output as the CA-72 does (its polyBLEP at an oversampled rate and a half-band decimator, or a
   cheaper band-limiting that you measure against it); the waveshapers as their circuits. Any
   iterative solve counts its stops at its cap.
2. **Against ngspice** (the lab's VCO and keyboard benches, as the calibration and the block chain
   ran them): pitch at every scale across the keyboard (C-1 to C-4 at least, every scale) within
   the brief's 0.1 cent; harmonics 1 to 20 of each waveform within 0.05 dB; PW and portamento
   times; the trigger's timing. Record each figure with a test and a ceiling a little above it.
   Where HI does not reach a Reference figure at its cost, record the distance, as D113 did.
3. **The cost,** paced at 256 frames and 48 kHz under the exclusive timing lock with the load
   recorded: one note and both VCOs at the default panel, the highest pitch at 4 feet, fast
   portamento, the narrowest PW; the worst block under 34 % of the period.
4. Tables in `docs/realtime/cost.md` and `fidelity.md`; a listening comparison with ngspice on the
   local-network listening page (the shared-machine rules), labelled with its measured distances, verified from another
   local-network machine.

If the slice cannot be met faithfully, stop and say by how much and what would change it.

## Branch and machine

Your own checkout: `git fetch origin && git switch -c w/rt-vco-hi origin/w/realtime`. Your own
`CARGO_TARGET_DIR` (`~/.cache/ms20-target-rt-vco-hi`). Linux workstation, at nice 19 under `ionice -c3`,
`CARGO_BUILD_JOBS=4`; ngspice only through the lab's runner; `TMPDIR` on your own scratch if `/tmp`
is short. Another worker (the filters' HI mode) works beside you.

## Don't touch

`docs/decisions.md`, `docs/work/STATUS.md`, `docs/brief-realtime.md`, `docs/circuit/assumptions.md`
(the lead's), any part value, trim or device card, the reference's netlists, plugin-kit, `main`,
any other branch, any remote, other repositories, the machine's settings, other users'
processes. No push, no merge, no download. Open no audio device.

## Done when

- The pitch path runs, its fidelity tabulated and guarded, its cost measured paced under the lock,
  the listening comparison published; or the stop above with its figures.
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` and
  `REQUIRE_NGSPICE=1 cargo test --workspace --no-fail-fast` in debug pass (load-gated refusals at
  a load of 24 or more said).
- `docs/work/rt-vco-hi-report.md`: at most 40 lines of plain prose, with the commits.

Commit as you go; nothing left uncommitted at the end. Do not end your turn while a run you need
is still going.

## Stop rule

Three experiments in a row without an identified cause, two hours on one failure, or anything
outside this task: stop, commit and write the report. Never answer a failure by loosening a
tolerance or voicing by ear.
