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

## HI: the REV 1 filters

**Rejected cost-first candidate, omarchy, 2026-11-08.** The fixed-panel prototype in
`ms20::hi::filter::Prototype` does not meet the 1.2 us a 48 kHz sample slice. No HI quality mode
has been enabled. Its remaining fidelity work stops at this gate, as the worker brief requires.

The candidate reads the default REV 1 build, trims, parts and device cards from `ms20-circuit`.
It keeps Q2 and Q3 of both Korg35s, all four PEAK diodes and Q19 nonlinear: nine devices,
14 controls, including their charges. The bias and buffer devices, op-amp slew and rail clamps,
and the open INITIAL diode keep their operating-point linearisations. The kit forms the linear
state space with the junction capacitances included; its live engine folds 20 of the 43 modes
algebraically. Those approximations require qualification. This is a reduction of the shared
engine, rather than a completed solve using each filter's circuit structure.

The path runs at 192 kHz, then decimates SIGNAL OUT with two kit `over::Half` stages. Its delay
is 31.5 host samples. The kit has no interpolator at this revision; the bench supplies four
samples of the calibration's repeating PWL drive a host sample. HP and LP probes are retained
for measurement, but their diagnostic outputs are not decimated in the timed path. Moving
controls and state transfer between preparations are not implemented; their cost is excluded.

The matrix was in `examples/filters_hi.rs` before measurement: default panel, LP CUTOFF 7 and
PEAK 7 with HP 0, then both CUTOFFs and PEAKs at 10; drive scales 1, 1 and 2 respectively.
The latter is the calibration jobs' hottest drive. VOLUME is the default 0.5 in the first case
and 1 in the others; EG2 holds the VCA at 5 V throughout. Each case has five 2 s runs, each
375 blocks of 256 frames, paced at 48 kHz, one voice on one thread. Preparation and 50 ms of
warm-up precede timing. Input evaluation, finite/cap checks and SIGNAL OUT decimation are timed.

Production code: `182fbf4`, release with `debug = 1`, nice 19, idle I/O, four build jobs.
`scripts/realtime/bench_filter_hi.sh` builds first, waits for the exclusive timing lock, and
records uptime before and after even on failure. Two consecutive quieter passes are retained
in [rt-filter-hi](rt-filter-hi/README.md). Ordinary background applications remained open.
An earlier run overlapped heavy DAW activity and is excluded. These are elapsed wall times,
including scheduling, rather than an assertion about an isolated core's intrinsic cost.

| Case | Median mean, pass A (us a sample) | Median mean, pass B | Ceiling | Largest block across both (ms) | Result |
|---|---:|---:|---:|---:|---|
| Default, drive 1 | 7.365027 | 7.400232 | 1.2 | 3.125770 | Misses the slice. |
| LP 7, PEAK 7, drive 1 | 8.358711 | 8.370819 | 1.2 | 3.472489 | Misses the slice. |
| Both CUTOFFs and PEAKs 10, drive 2 | Not timed | Not timed | Zero capped solves | Not timed | Rejected in warm-up at native step 3060, 15.9375 ms. |

The larger repeated medians exceed the slice by 6.200232 and 7.170819 us a sample: 6.17 and
6.98 times its cost. Even the smallest measured mean is 7.070526 us. The first two cases have
zero capped solves; the last reaches one Newton cap and returns an error, with 53,409 total
iterations at that point. No worst-block or moving-control acceptance is claimed.

The remaining representation still carries 43 modes and 14 coupled controls. A solve which
eliminates the circuit's algebraic nodes by its structure could reduce that work, but its cost
and fidelity have not been measured here. These figures establish this candidate's failure,
not a lower bound for every possible block model. The recommendation to the lead is to keep
it out of HI and seek a new bounded implementation brief after review. Increasing the CPU
slice alone would not qualify its frozen nonlinearities or its capped high-PEAK case.

Reproduce the timing with:

```sh
bash scripts/realtime/bench_filter_hi.sh crates/ms20/tests/fixtures/rt-filter-hi-period.txt 2
```

It intentionally exits nonzero for this candidate. Fidelity and the workspace check failure
are recorded in [fidelity.md](fidelity.md).

## HI: the REV 1 filters from their own equations (rt-filter-hi-2)

**Measured 2026-11-08 on omarchy; misses the 1.2 us a sample slice about five times at the
default panel and seventeen times at the costliest settings.** The model is
[filter-hi.md](filter-hi.md)'s: each Korg35 and the VCA as its linear network reduced onto its
nonlinear devices' junctions (six controls a filter, two in the VCA), the trapezoidal rule,
Newton with the analytic Jacobian, at four times 48 kHz behind an interpolator and the kit's
decimator (`rev1::Path`). Every solve converged; none reached the cap. Its fidelity is in
[fidelity.md](fidelity.md).

The bench (`examples/filters_hi2.rs`, `scripts/realtime/bench_filter_hi2.sh`) times the whole
path, interpolation and decimation included, paced at 256 frames and 48 kHz on one thread under
the exclusive timing lock, five 2 s runs a case after 50 ms untimed; the drive is the
calibration's period sampled at 48 kHz and computed outside the timed span. Cases as the first
worker's: the default panel at drive 1; LP CUTOFF 7, PEAK 7 (HP 0) at drive 1; both CUTOFFs and
PEAKs at 10 with the calibration's hottest drive (2). Another program's DAW helpers (nice -8,
five to seven cores) ran beside every pass and do not take the lock; the load average was 13 to
20, so these figures are upper bounds. Runs and logs are in [rt-filter-hi-2](rt-filter-hi-2/README.md).

| Case, four times | Pass C median (us a sample) | Pass D median | Pass D on a CPU | Slice | Worst block, C and D (us) | Iterations a solve |
|---|---:|---:|---:|---:|---:|---:|
| Default, drive 1 | 6.94 | 6.14 | 5.83 | 1.2 | 3525 | 1.53 |
| LP 7, PEAK 7, drive 1 | 6.32 | 6.11 | 6.13 | 1.2 | 3304 | 1.66 |
| Both CUTOFFs and PEAKs 10, drive 2 | 20.35 | 20.78 | 20.60 | 1.2 | 7721 | 6.00 |

At eight times (pass A of `cost-8x`, the code before the interpolator's last change) the medians
are 11.68, 10.72 and 23.91 us. The costliest case barely grows there: its oscillation (about
33 kHz) takes fewer iterations when better resolved (4.4 a solve against 6.0). A 256-frame
block lasts 5333 us; the costliest case's worst block, 7.7 ms, overruns it on its own.

**What costs it** (the same build under the lock, the default panel driven by a saw):
a step of all three blocks takes 0.90 to 1.0 us at 1.06 iterations a solve, four of them a host
sample; of each step, the two Korg35s' device evaluations take 0.35 to 0.4 us (160 to 190 ns
each: Q2 and Q3 with four exponentials and, below 0.375 V a junction, four powers for their
depletion charges, Q1 and the diodes one exponential each); the Newton linear algebra (a 6 by 6
system a filter an iteration) and the eight histories' update take the rest. Interpolation and
decimation take 280 ns a host sample, most of it the kit's two decimators. The costliest
setting costs three to four times more for its iterations: a filter oscillating at 33 kHz is
sampled six times a period, so each step's start is far from its solution.

**What would change it** (none measured yet):
1. Twice the host's rate instead of four: about half the cost, but the warping that the
   prewarping does not remove grows fourfold by its square law (estimated: harmonics near
   0.16 dB, mark 8's self-oscillation near 25 cents), outside the brief's aims.
2. Both filters solved side by side in SIMD lanes, as the CA-72 pairs its filters
   (`tick_pair`): the high-pass's output reaching the low-pass a step late is a pure delay of
   5 us, not a loop. Perhaps 1.6 times on the filters' part.
3. Cheaper devices: the depletion charges' powers by a table exact to 1e-12, or held at their
   step's start; fewer device evaluations by reusing the Jacobian (a chord step).
4. A slice nearer the measured cost: this model at four times is about 6 us a sample at the
   default panel on a loaded omarchy, more than the brief's whole HI voice (2.7 to 3.7 us) and
   the CA-72's HI voice in its worst case (3.9 to 4.7 us, its `numerics.md`) for these three
   blocks.
Even all of 1 to 3 together are unlikely to reach 1.2 us without losing the fidelity measured
here; that choice is the owner's.
