# Brief: the MS-20's voice in real time, then the plug-in

Written 2026-11-07, after the owner's answers of the same day (D100). This brief is the frozen
baseline for the stage after the reference (`docs/brief.md` was the reference's): don't edit it.
Record every decision, deviation and open question in `docs/decisions.md` (dated, with the reason,
and whether the owner approved it), taking the next free D number only after checking every branch.

Before anything else: pull the `circuit-plugin` skill, read its `SKILL.md`, then
`references/realtime-model.md`, `references/conduct.md` and `references/owner.md`. They hold what the
CA-72, the SY-1 and the TR-808 taught, and this brief does not repeat it.

## The goal

A real-time model of the MS-20's voice, **faithful to the circuit**, scored against this
repository's ngspice reference, at **the CA-72's level of quality and fidelity and about its CPU
cost** (the owner: "It's our gold standard. We want to try and aim for approximately the same CPU
usage, and more importantly, aim for the same level of quality and fidelity"). Then, once the owner
has signed off the model, the plug-in (stage 2), in a private repository of its own on plugin-kit.

**The circuit it models.** The default is **the hardware reference's calibration** (the owner,
D100): `circuit::Build::REFERENCE_2026_11_06` with `Trims::REFERENCE_2026_11_06` (D87, D89, D90);
FILTER TYPE switches to `REFERENCE_2026_11_06_REV2` (the KLM-307's filters, D95, D97); the VCA has its
own switch (`circuit::Vca`, D97). The drawing (`Build::DRAWING`, `Trims::FACTORY`) stays selectable.
Several of these values are provisional and will move after the next session at the hardware
reference (D94): every part value, trim and law the calibration touches is data in the model, read
from `ms20-circuit` where it can be, never a constant buried in a solver.

"Faithful" means each block behaves as its circuit does: where a network is linear, its exact
discrete-time equivalent; device-level models where the circuit is nonlinear (the exponential
converters, the oscillators' resets and comparators, the Korg35's and the LM13600s' cores and the
PEAK limiters, the VCAs, the envelopes' CMOS switching, the MG). Nothing voiced by ear.

## The precedent to follow

| What | Where |
|---|---|
| The gold standard: quality modes, numerics, every figure against ngspice | the CA-72, `github.com/idlefoundry/ca-72` `main` (on the Linux workstation `~/Code/ca-72`, read with `git show github/main:`): `docs/circuit/numerics.md`, `docs/history.md`, `docs/decisions.md`, `crates/ca72` |
| A sibling's real-time voice and its scoring | `<sy1-lab>`: `docs/circuit/fidelity.md`, `cost.md` |
| A real-time brief of the same shape | `<tr808-lab>/docs/brief-realtime.md` |
| Measuring renders (pitch, LUFS, spectra, onsets) | `plugin-kit-analysis` |
| Running ngspice for block tests | `plugin-kit-spice`, already this repository's runner |
| The worker pool and real-time threads | `plugin-kit-rt` |

You may copy and adapt code from the CA-72 and the SY-1 (the owner's, GPL-3.0-or-later); what the
plug-ins share comes from plugin-kit and is never copied here.

## Scope

**In scope (stage 1), the plain voice as played without cables:** the keyboard's CV, trigger and
portamento; VCO 1 (triangle, saw, pulse with PW, noise) and VCO 2 (saw, square, pulse, ring) with
PITCH, scales and MASTER TUNE; the ring modulator; the mixer; both filter types with CUTOFF, PEAK and
their MG and EG2 depths; both VCAs; EG1 (delay, attack, release) and EG2 (hold, attack, decay,
sustain, release); the MG (rate, shape); the total modulation and the wheel; the noise source;
VOLUME. The model's interface is a note (key, gate) and the panel's controls, with no MIDI yet.

**Out of scope (stage 1):** the patch panel's cables (but build every block with its native levels
at the nodes its jacks reach, as `patches.rs` names them, so patching can come without cutting
blocks apart), the external signal processor, sample and hold, the modulation VCA, MIDI, the
editor, presets, the plug-in.

## Quality modes, as the CA-72's

1. **Reference** (the CA-72's No Compromises): device-level, every block held to ngspice with the
   figures below. Not for playing; the yardstick of the others.
2. **ULTRA** (the CA-72's High Fidelity), against Reference, each path apart (rendered without
   the others' differences): pitch within **0.01 cent** (a one-sample shift allowed), contours within
   **1e-5 V**, audio within **-120 dBFS** with pitch and contours held at Reference, events within one
   sample.
3. **HI** (the CA-72's Potato): the shipping quality's model; its distances from Reference
   measured and reported per scenario, with a ceiling set a little above each first figure.
4. **LO** (the default for a new instance, as the CA-72's): a light voice, its laws fitted through
   the circuit and checked against it; within **1 dB** of HI's level and with a spectral-centroid
   ratio of **0.87 to 1.13** on every scenario.

## Budgets

**Fidelity, Reference against ngspice, block by block** (fed the reference's boundary waveforms
where that helps; at least as tight as the CA-72's figures):
- linear networks' small-signal responses within **0.01 dB and 0.1 degree**, 10 Hz to 20 kHz;
- DC transfers to four significant digits over each input's range;
- oscillator pitch within **0.1 cent**, at every scale and across the keyboard; waveform harmonics
  1 to 20 within **0.05 dB**;
- the filters' resonance within **0.5 cent and 0.5 dB** at every CUTOFF mark and PEAK mark, small
  signal and at the takes' drive (`filter_drive`); self-oscillation pitch within 1 cent;
- envelopes and the MG within **1 mV** (of their 5 to 10 V swing) and their times within **0.1 %**;
- noise spectra within **0.5 dB** in octave bands, 31 Hz to 16 kHz;
- **whole notes** against ngspice's whole voice (L1, which completes; D58, D99), each path apart as
  the CA-72's `hifi` does (pitch, contours, audio), on the scenario set below.

Record every shortfall with a ceiling a little above its figure, so a regression still fails. Never
loosen a tolerance to pass.

**CPU**, as the CA-72's, on the same machine: the Linux workstation is its Linux reference (AMD Ryzen 7 7800X3D).
48 kHz, paced, one voice on one thread unless stated:
- **HI:** about **13 to 18 %** of a core at 256 frames, worst block within **34 %**; at 128 frames
  the worst block within **1 ms**;
- **LO:** about **2 %** of a core a voice, worst block within **0.2 ms** at 256 frames;
- **ULTRA:** reported, and no more than the CA-72's ULTRA (about one core a voice);
- **POLY** to 10 voices on plugin-kit's pool, as the CA-72's: ten HI voices and ten LO voices
  measured paced on the Linux workstation;
- **the acceptance gate** (the CA-72's R11): the Mac (M-series), 48 kHz, 256 frames, POLY 10, every
  scenario for 60 s, headless, every block within **60 %** of its period, worst block included;
- idle: effectively nothing (a voice sleeps when its output and contours have settled).

**Scenarios** (written as code before the first review): the default note across the keyboard at
each scale; each waveform of each VCO; each filter type at CUTOFF marks 0 to 10 and PEAK 0, 7 and 10;
each EG at its extreme times; the MG at its extremes into pitch and each filter; a fast legato line
with portamento; the hardware reference's takes' panels (`k2stage.py`'s home and stages); the most
expensive settings found by the cost work.

## Rules

These are the owner's standing rules (the shared-machine rules).
- **The machine is shared:** heavy work at nice 19 under `ionice -c3`, `CARGO_BUILD_JOBS=4`; ngspice
  only through `plugin-kit-spice` or `scripts/ngspice.sh`; timing runs under the timing lock held
  exclusively, with `uptime` before and after. Kill only your own processes, by exact PID, after
  reading their command lines. Open no audio device. Keep windows off the owner's screen.
- **Git:** this work on its own branch and worktree (`w/realtime`); push to the private remote
  freely; merge to `main` only on the owner's go. Small commits.
- **plugin-kit:** never edit or copy its crates here. If one needs a change, report it.
- **Don't read** `~/Code/DAW-v2`, `~/Code/daw-scratch` or `~/Code/daw-corpus-*`. No other emulations
  or plug-ins as references.
- **Trademarks:** "Korg" and "MS-20" only as facts about the instrument modelled, in documents; the
  hardware reference unnamed. The plug-in's name is the owner's.

## What to deliver (stage 1)

1. **The cost first.** Before modelling everything: a prototype of the costliest path (the Korg35
   filter with its PEAK limiter at 4x, or the KLM-307's LM13600 pair, and EG2's CMOS switching), each
   block timed against its slice of the HI budget, in `docs/realtime/cost.md`. Report it to the
   owner. If a slice cannot be met faithfully, stop with options.
2. **A crate `ms20`** in this repository, the real-time model, with no dependency on ngspice: each
   block separable, the voice the sum of them as wired, in the four quality modes.
3. **Each block tested against ngspice** with the figures above; every check fails on NaN, on short
   input and on a missing tool (`REQUIRE_NGSPICE=1`); every iterative solve counts the times it stops
   at its cap, and the tests require none; analytic Jacobians checked against central differences.
4. **The scenarios scored** in `docs/realtime/fidelity.md`: Reference against ngspice, ULTRA and HI
   against Reference, LO against HI, each measure with its tolerance, pass or bounded shortfall.
5. **A bench** for the CPU budgets, paced, its matrix written before the first review: one voice and
   POLY 10 in each mode; 44.1, 48 and 96 kHz; 128 and 256 frames; the Linux workstation, the Windows machine and
   the Mac.
6. **Something the owner can hear early,** on the listening page (`scripts/publish-listening.sh`):
   the model beside ngspice and beside the hardware reference's takes.
7. **An independent review** with fresh context, of the code and of every fidelity claim against
   its evidence. Fix its findings or record why not.

## Stage 2: the plug-in (after the owner signs off stage 1)

In a new private repository (`idlefoundry/<the owner's name>`), on plugin-kit, as the CA-72 is: the
skill's feature baseline (POLY to 10, ENTROPY, MIDI Learn, the presets at -18 LUFS, the update
check, the helper thread), FILTER TYPE and the VCA as switches, the realistic editor mocked up and
agreed first, host testing and the release runbook. A brief of its own may come.

## Pitfalls found on the siblings

- **The fidelity reference was the model's own renders** (the CA-72's first passes): score against
  ngspice only.
- **The CPU budget came after the methods** (the CA-72: days of exact work, 3.8 times short): cost
  first, deliverable 1.
- **A plain subtraction counts an inaudible phase offset as error** (the CA-72): compare pitch,
  contours and audio each with the others held, as its `hifi` does.
- **Solves stopping at their caps unnoticed** (the CA-72's contours: 20 to 447 times a render): count
  them, require none.
- **Benchmarks of the default patch only** (the SY-1's hi-hat): the matrix covers the extremes.
- **Spinning at real-time priority froze the Linux workstation:** never spin.
- **Release builds hid faults that debug builds catch:** test in debug.
- **Here:** the calibration is provisional and two-headed (REV 1 and REV 2, two VCAs): keep every
  calibrated value data, and render each switch position in the scenarios.

## When to stop and ask

- A decision that is the owner's: the plug-in's name, any change to the reference or the calibration,
  a budget that cannot be met faithfully.
- **Stuck:** three experiments in a row end without an identified cause, or one working day passes
  with no progress towards "Done when". Stop, and report the blocker with options and a
  recommendation. Don't open another diagnostic.

## Done when (stage 1)

- Every block passes its ngspice figures; every scenario is scored in the four modes, every shortfall
  bounded and explained (`docs/realtime/fidelity.md`).
- The CPU budgets are met on the Linux workstation and the acceptance gate on the Mac, measured paced
  (`docs/realtime/cost.md`); an idle voice costs effectively nothing.
- The owner has heard the model beside ngspice and the hardware reference.
- The review is done, and its findings are fixed or recorded.
- `cargo fmt --all -- --check`, clippy `-D warnings`, and `cargo test --workspace` in debug pass on
  the Linux workstation with `REQUIRE_NGSPICE=1`, on the Mac and on the Windows machine.
