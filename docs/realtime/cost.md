# The real-time model's cost: first figures (deliverable 1 of `docs/brief-realtime.md`)

Started 2026-11-07 (D105). **Preliminary:** way A only (device level, unreduced), each figure one
run on omarchy at nice 19, **not** under the exclusive timing lock; the load average was about 1.5
throughout. The brief's measured table (the median of five runs of 2 s or more under the lock, the
worst block, way B) is still to come. The figures are far enough from the budgets that the lock
would not change the conclusion.

## What was run

Each path is the lab's own isolated bench (`ms20-lab`'s `filters::deck_with`), its typed parts
converted by `crates/ms20/src/adapt.rs` and run on plugin-kit's circuit engine
(`plugin-kit-circuit`, its full network, its modal state space with the devices as ports, and
its stepper: Newton on every device's controls each step). Nothing reduced, nothing replaced.

- **REV 1 filters** (D87's calibrated build): high-pass, low-pass and VCA, LP 7 PEAK 7, HP 0, driven
  at the high-pass input by the takes' drive (`period.txt`, drive 1) as `filter_drive` drives
  ngspice, 0.45 s at 192 kHz (`examples/filters_drive.rs --reference 0 0 0.7 0.7`).
- **REV 2 filters** (D95 and D97's KLM-307 build), the same (`--rev2-reference`).
- **EG2** (drawing, factory trims), the diagnostic B pattern (`jobs/eg2-diag.txt`: HOLD 0, ATTACK 0,
  DECAY 0.175, SUSTAIN 0.5, RELEASE 0.215), 36 s at 48 kHz, a sample with a trigger edge in 16
  sub-steps (`examples/eg2_notes.rs`).

## Fidelity against fresh ngspice runs (smoke)

Compared by `scripts/realtime/compare_drive.py` and `compare_eg2.py`.

| Path | Output | Harmonics 1 to 20 (dB, largest) | Note |
|---|---|---|---|
| REV 1 | low-pass out | 0.035 | the drive itself reads 0.021: the comparison's resampling of 192 kHz samples |
| REV 1 | signal out | 0.020 | |
| REV 2 | low-pass out | 0.049 | |
| REV 2 | signal out | 0.056 | |

The differences rise smoothly with the harmonic's number, as the drive's own column does, so most of
each is the linear interpolation of the engine's samples, not the model.

**EG2:** `eg2_vca` within 3 to 5 mV of ngspice between events (rms 2.9 mV over 36 s), but 0.30 V off
just after the retrigger at 5.07 s and 52 mV around the short notes at 17 s; `eg2_reverse` (a
switching node) 5.8 V off at the retrigger. **158 steps stopped at the Newton cap**, which the brief
forbids. Both are open: the stepper's switching handling for the CMOS envelope (its edges, sub-steps
and the cap), and ngspice's own 100 us maximum step on this bench, which bounds what the comparison
can show at an edge.

## Cost (way A)

| Path | Network | Rate | Newton iterations a step | Time a step | Per 48 kHz output sample |
|---|---|---|---|---|---|
| REV 1 filters and VCA | 100 nodes, 26 devices | 192 kHz | 2.9 | 56 us | **224 us** |
| REV 2 filters and VCA | 304 nodes, 94 devices | 192 kHz | 3.1 | 1098 us | **4.4 ms** |
| EG2 | 97 nodes, 68 devices | 48 kHz | 2.0 | 329 us | **329 us**; worst 256-sample block 536 ms |

Against the brief's budgets for the whole voice: **HI** about 2.7 to 3.7 us a sample (13 to 18 % of a
core), **Reference** about 21 us a sample (one core). Way A is 10 times over the whole voice's
Reference budget for REV 1's filters alone, 200 times for REV 2's, 16 times for EG2; against HI, 60 to
1200 times.

## Why, and what would change it

The stepper's work each Newton iteration is a dense factorisation of the devices' coupled controls
(the ports after the linear network is eliminated), so it grows with the cube of the ports: 71 for
REV 1, 289 for REV 2 (thirteen transistors and four diodes in each LM13600 section), and EG2's CMOS
chips are expanded into 23 MOS transistors and 40 junction diodes. The costs follow that.

Options, each to be measured before it is chosen (none is built yet):

1. **The TR-808's remaining performance engines**: its reduced stepper (`fast`) and live engine
   (`live`, its D131 to D136), which K-CIRCUIT staged to "move when an instrument needs them".
   Moving them into the kit is reuse, not a new solver; what they buy here is to be measured.
2. **Fewer ports at the same circuit** (way B): each LM13600 section as one transconductance device
   (the kit has one, `Ota`) fitted to its transistor-level transfer and checked against it; the
   protection and pad diodes of the CMOS chips, which conduct only beyond the rails, out of Newton
   until they turn on; the op-amps' 3 MHz pole as an ideal amplifier where the circuit allows.
3. **A lower rate for the filters** with the oversampling only where the nonlinearity needs it
   (the kit's `over`), measured by the same harmonics.

## Option 1: the TR-808's live engine (D106)

The owner's order, 2026-11-07: option 1 first, then option 2, option 3 later. The live engine
(`plugin_kit_circuit::live`, plugin-kit pull request #24, K-CIRCUIT-LIVE) steps the same equations
for speed: the modes packed, Newton over the controls alone with its Jacobian kept while they stay
near, Woodbury corrections, and Newton by blocks (the Jacobian split where its couplings are under
0.05). The benches take `--live` (`MS20_LIVE_BLOCKS` for blocks, `MS20_LIVE_RETRY` for the retry
below). One run each on omarchy at nice 19, not under the lock; the load average was 4 to 25 from
other work, so these are upper bounds.

| Path | Full stepper | Live | Live, Newton by blocks | Per 48 kHz output sample, best |
|---|---|---|---|---|
| REV 1 filters and VCA, 192 kHz | 56 us a step | 7.5 us | 9.8 us (with the `prof` timers) | **30 us** |
| REV 2 filters and VCA, 192 kHz | 1098 us | 258 us | 76 us | **304 us** |
| EG2, 48 kHz | 329 us | 29 us | 18.6 us; worst 256-sample block 63 ms | **18.6 us** |

On REV 2 without blocks, 81 % of the time was new Jacobians (152 controls, one about every three
steps); blocks factor 59 small ones instead. Fidelity is the full stepper's: REV 1 within 0.035 dB
of ngspice on harmonics 1 to 20, REV 2 within 0.041 dB, blocks within 4 uV of the dense solve.

**EG2's edges, found and fixed in the kit.** The capped steps fell about 2.4 ms after each gate edge,
where the hold latch (IC23.b and c, two inverters closed by R188, 10 Mohm) snaps. Every sample in 16
sub-steps removed the error, so it was the step. Its root was the kit's MOS limiting: each of a
transistor's four controls limited alone by 0.5 V a step, which on a latch cycles between two drain
voltages (a two-gate latch in the kit's tests stuck at 5.47 V with every step capped, at 1/64 of a
sample too). The kit now limits them as `mos1load.c` does (`DEVfetlim`, `DEVlimvds`, the source
side's `DEVpnjlim`). Fourteen samples still failed at the snap, where no step of a microsecond
converges, and the live engine now takes such a sample again in 16 sub-steps from its start
(`Live::set_retry`). Over the 36 s pattern:

| EG2 against ngspice | Before (D105) | Live, MOS limiting and retry |
|---|---|---|
| Capped steps | 158 (full), 217 (live) | 0 (22 samples taken again) |
| `eg2_vca`, largest | 0.30 V at the retrigger | 9.3 mV (rms 0.81 mV) |
| `eg2_reverse`, largest | 5.8 V at the retrigger | 19 mV |

**Still over budget.** For the whole voice at Reference (about 21 us a sample), REV 1's filters alone
take 30 us and REV 2's 304 us; EG2's worst block, 63 ms for 256 samples (5.3 ms of audio), comes from
the 40 ms after each gate edge, when its 127 controls move every sample. Way B (option 2) reduces
the controls: the LM13600 sections, the CMOS chips' pad and protection diodes, the op-amps.

## HI: EG2

**Stopped at the 0.15 us slice, 2026-11-08.** The C40 timing-network precursor alone costs
0.35 to 0.53 us per 48 kHz sample, with the hold latch, trigger pulse and comparator supplied
for free. This method therefore misses the slice before completing EG2. It is not a shipping
HI model, and this result does not rule out a different circuit-derived method.

`ms20::hi::eg2::Timing` retains IC22's four timing channels: the attack PMOS, the two series
decay NMOS devices through their shared node, and the release NMOS. It uses plugin-kit's
MOS equations, with their source dependence, saturation and channel-length modulation. The
attack and sustain dividers are eliminated analytically, including the sustain wiper's
load and movement as decay current enters it. Values, electrical pot positions, the IC22
card and IC21's input current come through `ms20-circuit`'s build/trims interface. EG2 has
no trimmer. Four algebraic nodes use one scalar, one 2 by 2 and another scalar Newton solve
together; the cap is 32 iterations and returns an error, with a counter. C40 uses exponential
midpoint, exact for affine current. Successful steps allocate nothing.

This precursor omits the gate-generating circuitry, the channels' junction charge and
reverse leakage, and the output amplifiers' dynamics. It uses 1 pS regularisation on the
shared and decay nodes. Its limited ngspice comparison is in `fidelity.md`; fidelity for the
complete envelope and the individual control ends and middles is **not established**.

### Paced measurement

`examples/eg2_timing_cost.rs`, model commit `a5504f6`, omarchy, AMD Ryzen 7 7800X3D, release
with `debug = 1`, nice 19, `ionice -c3`, `CARGO_BUILD_JOBS=4`, its own target directory.
The exclusive `~/.cache/daw-timing.lock` was acquired normally and held for all runs.
Each setting has five independently initialised runs of 394 blocks (2.1013 s), 256 frames
at 48 kHz, paced by sleeping to block deadlines; no audio device or real-time priority.
Construction, input preparation and warm-up are outside the measured intervals. The
measured loop includes output consumption and `black_box`; no CSV formatting is timed.

Gate voltages are synthetic: release, attack, decay and release every half second, or
every millisecond for fast retriggers. They are not a simulation of the missing logic.
HOLD changes no part of this reduced network. Controls in the first, third and fourth rows
are all at 0, 0.5 and 1; the other two use diagnostic B's controls.

| Setting | Median mean, us/sample | Times the 0.15 us slice | Worst block, us | Worst block containing a supplied gate edge, us |
|---|---:|---:|---:|---:|
| Minimum | 0.446950 | 2.98 | 487.489 | 163.780 |
| Diagnostic B | 0.534884 | 3.57 | 2510.878 | 192.610 |
| Middle | 0.369666 | 2.46 | 426.689 | 168.560 |
| Maximum | 0.347845 | 2.32 | 207.740 | 123.470 |
| Fast retriggers | 0.386814 | 2.58 | 161.010 | 161.010 |

Every run had zero capped solves. The worst blocks include scheduler delays; none was
discarded. Diagnostic B's 2.511 ms worst block exceeds even the brief's entire HI voice
bound of 34 % of 5.333 ms, or 1.813 ms. The largest supplied-edge block was 0.193 ms.
The 32-iteration cap is exercised by
`hi::eg2::tests::every_algebraic_iteration_cap_is_counted_and_fails`.

`uptime`, inside the lock before and after (omarchy's local time):

```text
16:02:00 up 19 days, 20:09, 10 users, load average: 0.70, 3.42, 3.93
16:02:52 up 19 days, 20:10, 10 users, load average: 2.29, 3.51, 3.93
```

All 25 runs, their iteration counts and consumed-output checksums are in
`eg2-hi-cost-2026-11-08.csv`. Reproduce with `scripts/realtime/bench_eg2_timing.sh`, which
builds first, waits for the exclusive lock, and records both uptimes. It never breaks a lock.

### What would change the result

The direct nonlinear timing solve must become at least 3.57 times cheaper on diagnostic B
just to use the whole EG2 slice; the missing pulse, hold latch and comparator still need
time. An analytically integrated channel law or a prepared current/time-coordinate table
could replace those repeated solves, but would need its own error bounds against ngspice,
with the latch and C43's retrigger memory retained. Raising the slice to 0.54 us would cover
only this precursor's median, not a faithful complete EG2 or a guaranteed worst block.
No alternative method, calibration change or larger slice was adopted. The worker stopped
model development on the first paced result as the brief requires.

### Continuation: audit of the 2.511 ms block

The lead restarted the task on 2026-11-08: retain 0.15 us as the target, report a faithful
complete model at up to 0.3 us, and first investigate the old worst block. The original
record identifies **diagnostic B, run 4, a block without a supplied gate edge**. It did not
retain the block index or thread CPU time. Its exact historical ordinal and scheduler
state cannot be recovered; the earlier record does not prove that the machine caused it.

Before changing the model, the same code and stimuli were replayed with per-block
thread CPU clocks, context switches, allocation counts and solver work. These diagnostics
are confined to the example; no unsafe code enters the model. Set `MS20_EG2_AUDIT=1` on
`eg2_timing_cost` to reproduce them. All 9,850 blocks allocated zero times and each ran
exactly 768 solves. Diagnostic B used 1,080 to 1,799 iterations per block; its aggregate
iteration count and checksum match the old runs. There is no table build or first-call
initialisation in a measured block: construction and warm-up precede timing. Thus neither
an allocation nor a burst of different model work explains the old outlier.

The replay's largest block was **minimum, run 2, block 200 (zero based), samples 51,200 to
51,455**, with no supplied edge: 240.540 us wall, 224.079 us thread CPU, two context
switches, zero allocations, 768 solves and 1,633 iterations. Diagnostic B's worst wall
block was 173.280 us. The largest work burst was fast retriggers, run 1, block 13:
1,899 iterations, 159.280 us wall. Maximum, run 1, block 383 took 236.090 us wall but
82.929 us thread CPU with the ordinary 1,280 iterations. Time outside thread CPU accounts
for that new stall; context switches alone do not account for interrupt time.

These results support a machine delay as the old outlier's cause by elimination, but do
not retroactively establish its exact block or scheduler event. The old 2.511 ms remains
recorded, not discarded. Subsequent acceptance measurements retain per-block identities,+CPU time and work, and must themselves meet the 1.813 ms wall-time limit. The selected
largest wall/CPU/work/delay rows are in `eg2-hi-block-audit-2026-11-08.csv`; the full trace
is on omarchy at `~/.cache/ms20-rt-eg2-hi/cost-audit.txt`. The exclusive lock covered all
25 paced runs, from 16:17:05 (load 0.99, 3.74, 5.46) to 16:17:58 (0.54, 3.20, 5.18),
at nice 19 and idle I/O priority as before.
