# The real-time model's cost: first figures (deliverable 1 of `docs/brief-realtime.md`)

Started 2026-11-07 (D105). **Preliminary:** way A only (device level, unreduced), each figure one
run on the Linux workstation at nice 19, **not** under the exclusive timing lock; the load average was about 1.5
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
below). One run each on the Linux workstation at nice 19, not under the lock; the load average was 4 to 25 from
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

**Rejected cost-first candidate, Linux workstation, 2026-11-08.** The fixed-panel prototype in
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

**Measured 2026-11-08 on the Linux workstation; misses the 1.2 us a sample slice about five times at the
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
   default panel on a loaded Linux workstation, more than the brief's whole HI voice (2.7 to 3.7 us) and
   the CA-72's HI voice in its worst case (3.9 to 4.7 us, its `numerics.md`) for these three
   blocks.
Even all of 1 to 3 together are unlikely to reach 1.2 us without losing the fidelity measured
here; that choice is the owner's.

## HI REV 1: the measured optimisation round (rt-filter-hi-2, continued)

The lead's order of 2026-11-08: each listed change measured alone for cost and fidelity, the
costliest case's worst block under 34 % of 5.33 ms, then the cheapest combination that keeps every
guarded figure. Each change is an `rev1::Options` switch (`MS20_HI_OPTIONS`);
`scripts/realtime/study_filter_hi2.sh NAME FACTOR OPTIONS` times it with the paced bench under the
exclusive lock (five 2 s runs a case) and then runs every `ms20` test with it, ngspice required.
Its files are in [rt-filter-hi-2/study](rt-filter-hi-2/study). Another program's DAW helpers
loaded the machine for most of the study (load average 10 to 26, outside the lock): wall times
there are dominated by preemption, so the table gives the thread's least time on a CPU a 48 kHz
sample over the five runs (`/proc/thread-self/schedstat`) with the iterations a solve; runs
differ by about 5 % at equal load. "best" and "best-rate2" ran on a quiet machine (load 1 to 2).

| Row | Change | Default | LP 7 PEAK 7 | Both 10, drive 2 | Its worst block (ms, wall) | Load | Guarded figures |
|---|---|---:|---:|---:|---:|---|---|
| base | the accepted model (5d2339e) | 5.10 (1.53) | 5.74 (1.66) | 17.45 (6.00) | 31.9 | 15–19 | all pass |
| rate2 | (a) twice the rate, prewarped | 1.88 (1.16) | 2.43 (1.49) | 11.25 (7.10) | 13.3 | 10–11 | fail: harmonics 0.15–0.20 dB, self-oscillation mark 8 25 cents, the sweep |
| columns | the products by columns (vectorised) | 5.03 (1.53) | 6.09 (1.66) | 19.60 (6.00) | 15.7 | 12–18 | all pass |
| charges-table | (c) Q2's and Q3's depletion power from a table | 4.98 (1.53) | 5.66 (1.66) | 18.16 (6.00) | 29.0 | 10–12 | all pass |
| charges-linear | (c) the depletion charges linear at the operating point | 4.82 (1.53) | 5.35 (1.66) | 17.51 (6.00) | 15.1 | 12–13 | all pass |
| charges-none | (c) the depletion charges left out | 4.76 (1.53) | 5.78 (1.70) | 18.70 (6.17) | 20.9 | 13–16 | fail: harmonics up to 1.76 dB, self-oscillation, the sweep |
| start-parabola | (d) the start extrapolated by a parabola too | 5.47 (1.64) | 5.93 (1.64) | 41.75 (13.92) | 71.9 | 15–16 | fail: the tolerance study |
| chord | (d) the Jacobian reused while the controls move under 1 mV | 4.12 (1.53) | 5.08 (1.66) | 17.30 (6.00) | 40.2 | 14–16 | fail: the tolerance study (1.3e-5 against 3e-7) |
| current-guess | the diodes' voltage guessed from their extrapolated current | 4.92 (1.42) | 5.94 (1.63) | 17.12 (5.62) | 71.6 | 11–14 | all pass |
| current-limit | the diodes' Newton step limited by their current, the 0.1 V limit lifted | 4.91 (1.53) | 6.37 (1.66) | 16.79 (5.43) | 54.6 | 22 | all pass |
| period | the start one oscillation period back, interpolated in the solutions' history | 5.34 (1.53) | 6.11 (1.66) | 4.55 (1.17) | 31.7 | 22–23 | all pass |
| period-linear | period with charges-linear | 5.42 (1.53) | 5.53 (1.66) | 4.51 (1.17) | 59.5 | 26 | all pass |
| period-table | period with charges-table | 5.15 (1.53) | 5.96 (1.66) | 4.56 (1.17) | 12.8 | 19–24 | all pass |
| **best** | **period, the products by rows (1c5a53c)** | **5.17 (1.53)** | **5.99 (1.66)** | **4.44 (1.17)** | **1.76** | **1** | **all pass** |
| best-rate2 | best at twice the rate | 2.08 (1.16) | 2.57 (1.49) | 5.46 (3.47) | 2.84 | 1–2 | fail, as rate2 |

Each cell is us a sample on a CPU with the Newton iterations a solve; the worst block is the
costliest case's.

**What each change did:**
- **(a) Twice the rate** is 2.5 to 2.6 times cheaper at the ordinary settings, but the warping the
  prewarping leaves grows fourfold: harmonics 0.15 to 0.20 dB against ceilings of 0.035 to 0.052,
  mark 8's self-oscillation 25 and 18 cents, the sweep's difference -16.7 dB. Out.
- **(b) The two filters in SIMD lanes,** as the CA-72 pairs its filters (`vcf::tick_pair`, its
  `pair::L` two `f64` lanes, SSE2's width), was measured by its effect rather than built: the
  products written by columns, which the compiler puts in the same two-wide registers, gained
  nothing measurable (row against column, alternated twice on a quiet machine: 5.17 and 5.22
  against 4.98 and 5.73 us at the default panel); the whole step built for AVX2 (four wide, a
  diagnostic, not a shipping build) took 706 ns against 670 with SSE2. The step is not bound by
  the vectors' width but by its dependent chains (the 6 by 6 elimination, the devices'
  exponentials and divisions), which lanes do not shorten; pairing the filters also needs the
  high-pass's output a step late at the low-pass (a 5 us delay). Not pursued.
- **(c) Cheaper charges:** the table and the linear form keep every figure and save at most 5 to
  7 %, about the runs' spread (the depletion powers are a small part of a device evaluation, 140
  to 160 ns, mostly the junctions' exponentials); leaving the charges out breaks the harmonics.
  Neither is in the best combination.
- **(d) The start and the chord step:** extrapolation by the line through the last two solutions
  (or the last where the line guessed worse) is the model's own; a parabola guesses worse at
  33 kHz. The chord step (the Jacobian kept while the controls move under 1 mV) saves 15 to 20 %
  but breaks the tolerance study, as the CA-72 found it would (its numerics.md: the stale
  Jacobian's error accumulates in a self-oscillating filter). Out.
- **The costliest case** iterated six times a solve because both filters oscillate near 33 kHz,
  under six samples a period: the limiting diodes' voltage swings across them each half period
  and every start lies far from its solution. Guessing the diodes from their current, or
  limiting their step by it, moves this by 10 %. **Guessing one oscillation period back** (the
  period from the diode control's rising crossings of its mean, steady within 5 %; the solutions'
  history interpolated there by a cubic through four steps; taken only where it guessed best at
  the step before) brings it to 1.17 iterations a solve and 4.4 us a sample, and its worst
  block to 1.76 ms, 33 % of the period: **under the brief's 34 %.** It changes nothing at the
  other settings, where the filters do not oscillate.

**The final A/B** ([rt-filter-hi-2/final](rt-filter-hi-2/final), the accepted model's build and
the best's alternated three times under the lock at load 0.7 to 2.7): the accepted model 4.9 to
5.1, 5.6 to 5.7 and 18.0 us a sample (wall medians), its costliest worst block 5.3 to 5.8 ms; the
best 5.2 to 5.3, 5.9 to 6.1 and 4.4 to 4.9 us, its costliest worst block 1.59 to 1.73 ms (30 to
32 % of the period). The period start's bookkeeping (the history, the crossings, the cubic)
costs about 5 % at the ordinary settings, where the filters do not oscillate and it gains
nothing.

**The best combination** is the model with the period start (now `Options::DEFAULT`): on a quiet
Linux workstation (load 1), 5.17 us a sample at the default panel, 5.99 at LP 7 PEAK 7 and 4.44 at both
PEAKs and CUTOFFs 10 with drive 2, every guarded figure kept. The ordinary settings are where they
were (the baseline measured 4.8 to 5.1 us there); the costliest falls from 18 to 4.4 us. The
1.2 us slice is missed 4.3 to 5 times; at twice the rate it would be 2.1 to 2.6 us, outside the
figures. **What remains:** per 192 kHz step, two 6-control Newton solves (each iteration a 6 by 6
elimination and the devices' six exponentials, about 150 ns for a Korg35's devices) and the eight
histories' update; four steps a sample. Reaching 1.2 us faithfully would need a discretisation
accurate enough at twice the rate (the warping, not the nonlinearity, is what fails there), or a
budget near 5 us for these three blocks: the owner's decision.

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

`examples/eg2_timing_cost.rs`, model commit `a5504f6`, Linux workstation, AMD Ryzen 7 7800X3D, release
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

`uptime`, inside the lock before and after (the Linux workstation's local time):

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
recorded, not discarded. Subsequent acceptance measurements retain per-block identities,
CPU time and work, and must themselves meet the 1.813 ms wall-time limit. The selected
largest wall/CPU/work/delay rows are in `eg2-hi-block-audit-2026-11-08.csv`; the full trace
is on the Linux workstation at `~/.cache/ms20-rt-eg2-hi/cost-audit.txt`. The exclusive lock covered all
25 paced runs, from 16:17:05 (load 0.99, 3.74, 5.46) to 16:17:58 (0.54, 3.20, 5.18),
at nice 19 and idle I/O priority as before.

### Continuation: contour rate and the remaining logic

The CA-72's `ControlPart::tick_for` (`github/main:crates/ca72/src/voice.rs`) ticks
Potato's contours every eight host samples and interpolates their outputs. Its contour
code locates a flip-flop's peak crossing within the tick. EG2's `RateTiming` likewise
solves at one eighth of 48 kHz, but predicts a cubic segment from the present state so
it adds no interpolation delay. An event discards the unused prediction and restarts
at the interpolated present. The step is third-order exponential Rosenbrock integration;
the affine current is integrated exponentially and the midpoint residual corrects its
curvature. Each interval uses three four-node solves. No table is built while stepping.

Diagnostic B's gate-supplied ngspice comparison still passes the 1 mV VCA and 0.1 %
crossing-time targets (`fidelity.md`). A 10 uV change between supplied gate inputs starts
a fresh prediction during analog transitions; quiet intervals use the contour rate.
The input is still supplied for this precursor: this does not certify an event generator.

The same five-run paced matrix, exclusive timing lock, release with `debug = 1`, 256
frames at 48 kHz, nice 19 and idle I/O priority gives:

| Timing network, every eight samples | Median mean, us/host sample | Worst block, us | Worst supplied-edge block, us |
|---|---:|---:|---:|
| Minimum | 0.064442 | 43.050 | 28.220 |
| Diagnostic B | 0.059822 | 77.060 | 24.400 |
| Middle | 0.051553 | 30.480 | 21.890 |
| Maximum | 0.052646 | 29.420 | 21.370 |
| Fast retriggers, 1 ms period | 0.078959 | 43.380 | 43.380 |

All 9,850 blocks allocated zero times and no solve capped. The largest wall block is
diagnostic B/run 1/block 161, samples 41,216 to 41,471: 77.060 us wall, 17.210 us thread
CPU, 96 solves and 224 iterations. This measured precursor is under 0.15 us and the
1.813 ms worst-block limit. The raw runs are in `eg2-hi-rate-eight-2026-11-08.csv`.
Uptime inside the lock was 16:25:44 (load 0.98, 1.60, 3.63) to 16:26:37 (0.56, 1.39,
3.44). Reproduce with `MS20_EG2_STRIDE=8 MS20_EG2_AUDIT=1 scripts/realtime/bench_eg2_timing.sh`.

**The next method exceeds the lead's new 0.3 us ceiling.** `eg2_logic::Logic` separates
the event circuitry from C40: Q22, C43 and its pulse memory, all six IC23 inverters,
the hold latch and C42, Q21 and C41, and IC22's input loading/protection are built from
the typed parts on the shared live engine. The reverse-biased protection diodes retain
their operating-point linearisation. The buffered C40 voltage is a free boundary input;
the timing channels and output amplifiers are absent. The prepared circuit has 59 nodes,
20 moving devices, 58 controls and 18 modes. It uses Newton by blocks and the existing
failed-tick retry, with storage reserved before timing.

This event-circuit candidate was timed at **one tick per sixteen host samples**. Five
2.1013 s runs per completed setting used the same pacing and exclusive lock. The source
trigger is held low/high for 0.25 s each, and the free C40 boundary ramps to 5.4 V over
0.225 s, exercising Q21. These are cost stimuli, not ngspice fidelity certification.

| Event circuit only, every sixteen samples | Median mean, us/host sample | Worst block, ms |
|---|---:|---:|
| Diagnostic B controls | 1.522396 | 11.605442 |
| HOLD middle, other controls as diagnostic B | 1.499450 | 12.757252 |
| Fast retriggers, 1 ms low and 1 ms high | Failed at the Newton cap | Not accepted |

The worst block is **HOLD middle/run 1/block 0**, samples 0 to 255: 12.757252 ms wall,
12.712302 ms thread CPU, one context switch, zero allocations, 271 steps and 1,663
Newton iterations. This is model work, not an allocation or a table build. One retry
replaces a coarse tick with 256 substeps, increasing 16 ordinary ticks to 271 steps in
that block. Each completed run has nine such retries, 8,599 steps and zero capped steps.
Diagnostic B/run 1/block 0 similarly takes 11.524822 ms wall, 11.469076 ms CPU, 271
steps and 1,539 iterations. Even diagnostic B's 385 blocks without retries in run 1
average 0.942327 us/host sample wall (0.940078 us thread CPU); the mean failure is not
confined to the retry bursts. All 3,940 completed blocks allocated zero times.

The separate fast-case reproduction fails at **run 1/block 2/sample 752** (15.6667 ms),
with one capped step after 4,128 steps, 17,710 Newton iterations and 16 retries. The
error is returned, not hidden. Both the mean and worst-block requirements fail; event
localisation and coupling the timing network would add work. Model development stopped
at this measurement under the lead's instruction to stop above 0.3 us after reduction.
This result rejects this shared-engine event-circuit method, not all possible EG2 models.

Rows and identified worst blocks are in `eg2-hi-logic-sixteen-2026-11-08.csv` and
`eg2-hi-logic-blocks-2026-11-08.csv`. The lock covered 16:31:58 (load 0.25, 0.77, 2.58)
to 16:32:19 (0.31, 0.75, 2.53). The fast failure was reproduced under the exclusive lock
at 16:35:42 (0.20, 0.50, 2.07). The complete logs are on the Linux workstation in
`~/.cache/ms20-rt-eg2-hi/{cost-logic-sixteen,logic-fast-failure}.txt`.
Reproduce with `MS20_EG2_EXAMPLE=eg2_logic_cost MS20_EG2_STRIDE=16 scripts/realtime/bench_eg2_timing.sh`;
`MS20_EG2_CASE=fast-retriggers` selects the failing case by itself.

The timing network reduction succeeded; the remaining bottleneck is the event circuit's
coupled analog CMOS solves and their retry bursts. A future method would need a compact
hybrid/integrated description of the event circuit, including its charge memory and
latch thresholds, or prepared circuit-derived maps with demonstrated error bounds. Merely
giving this method a 0.3 us slice cannot cover its 1.5 us subtotal or its 12.8 ms burst.
No new event method, larger slice or reference change was adopted after this stop.

### Dedicated hybrid event model: rejected at cost

The next attempt couples the accepted eight-sample contour to its own Q22/C43 pulse,
C42/IC23 hold latch and Q21/C41 comparator (`hi/eg2_hybrid.rs`). No shared live engine,
network stepper, retry or integration substep runs in it. Prepared affine RC cells and
commutation regions propagate in closed form; bracketed Brent roots locate their events.
The circuit derivation and approximations are in [eg2-hi.md](eg2-hi.md).

`eg2_hybrid_cost` measured three independently prepared runs per case on the Linux workstation, Ryzen 7
7800X3D, release with `debug = 1`, nice 19, idle I/O priority, four build jobs and the
worker's own target directory. The exclusive timing lock was acquired normally and held
through all fifteen runs. Each run is 394 blocks of 256 frames at 48 kHz, paced to block
deadlines. No audio device was opened. Preparation, formatting and trace allocation are
outside the timed blocks; the complete model, source-knot splitting and consumed outputs
are inside. The ordinary pattern is 100 ms notes every 500 ms, starting at 50 ms; the fast
case is 1 ms notes every 4 ms. Source ramps last 10 us.

| Controls | Median mean, us/sample | Worst block, us | Worst source-edge block, us |
|---|---:|---:|---:|
| Diagnostic B | 0.944305 | 9577.852 | 464.750 |
| All minimum | 0.988362 | 7114.689 | 476.371 |
| All middle | 1.126929 | 8336.341 | 8336.341 |
| All maximum | 1.068292 | 7153.629 | 7153.629 |
| Fast retriggers, B controls | 0.617160 | 334.991 | 334.991 |

These medians cost 4.11 to 7.51 times the 0.15 us target, or 3.09 to 5.63 times the
0.2 us reporting ceiling. Mean thread CPU time agrees with wall time: 0.933089 us/sample
for B and 1.137034 for middle. Every timed block has zero allocations and every solve has
zero caps. All results, including outliers, are retained.

The worst block is diagnostic B, run 2, zero-based block 198, covering 1.056000 to
1.061333 s. It includes the internally generated hold/attack start following the 1.05 s
source edge, although no source knot lies inside it. Its 9.577852 ms wall time contains
9.524934 ms thread CPU, one context switch, zero allocations, 1,164 internal flow/logic
events, 1,383 bracketed roots, 9,657 event-root iterations and 465 contour current solves.
This is a burst of model work, not a first-call table build or scheduler-only delay. It
exceeds the 1.813333 ms whole-voice worst-block limit by 5.28 times. No retry is involved.

Uptime inside the exclusive lock, before and after:

```text
18:00:05 up 19 days, 22:07, 10 users, load average: 5.64, 15.47, 15.42
18:00:41 up 19 days, 22:08, 10 users, load average: 3.52, 13.86, 14.88
```

The fifteen runs are in `eg2-hi-hybrid-cost-2026-11-08.csv`; first, worst wall, worst CPU
and worst source-edge blocks are in `eg2-hi-hybrid-blocks-2026-11-08.csv`. Raw traces remain
at `~/.cache/ms20-rt-eg2-hi/hybrid-cost{,-blocks}.txt` on the Linux workstation. Reproduce with
`scripts/realtime/bench_eg2_hybrid.sh`. The retained contour cost is unchanged; this rejects
the event-cell method at this slice. An integrated event-flow/time-coordinate map that
crosses entire nonlinear transitions without walking every affine cell would need a
separate derivation and measurement. Its fidelity is unproven. Raising the slice alone
would still leave the measured worst-block and voltage misses.

### Events as logic: the complete EG2 (rt-eg2-hi-2)

`eg2_events_cost` times `hi::eg2_events::Envelope`, the complete EG2 (contour and events),
on the Linux workstation's Ryzen 7 7800X3D: release with `debug = 1`, nice 19, idle I/O priority, the
exclusive timing lock (`scripts/realtime/bench_eg2_timing.sh` with
`MS20_EG2_EXAMPLE=eg2_events_cost`), three independently prepared runs per case of 394
blocks of 256 frames at 48 kHz, paced to block deadlines, one thread, no audio device.
The patterns are the hybrid bench's (100 ms notes every 500 ms, or 1 ms notes every 4 ms;
10 us source ramps) and an idle case without notes. Preparation (about 0.13 s) is outside
the timed blocks. Every timed block allocated nothing and no solve capped.

| Controls | Median mean, us/sample | Worst block, us (thread CPU) | Context switches in it |
|---|---:|---:|---:|
| Diagnostic B | 0.202008 | 1507.136 (1501.294) | 0 |
| All minimum | 0.198027 | 961.277 (958.976) | 0 |
| All middle | 0.155222 | 809.707 (808.127) | 0 |
| All maximum | 0.153413 | 839.018 (835.287) | 0 |
| Fast retriggers, B controls | **0.239276** | 174.739 (176.449) | 0 |
| Idle, B controls | 0.081927 | 35.960 (38.190) | 0 |

```text
19:47:12 up 19 days, 23:54, 10 users,  load average: 3.19, 2.59, 3.32
19:47:52 up 19 days, 23:55, 10 users,  load average: 1.94, 2.35, 3.21
```

The middle and maximum controls are at the 0.15 us target, B and minimum within the 0.2
allowance; fast retriggers miss it by 20 %, all of it per-edge work (Q22's prepared edge
and the latch's planning, about 15 us an edge). The worst block of every case is within
the brief's 1.813 ms whole-voice limit, but B's (the attack's start: the pulse-governed
reset's schedule, C41 following the decay gate and Q21 leaving saturation in about 780
steps of 20 to 100 ns) uses 83 % of it. A second series run at 19:49 was discarded: other
work raised the load from 6.61 to 16.32 and wall time ran far past thread CPU (8.6 ms
against 40 us in one block); it is kept as `~/.cache/ms20-rt-eg2-hi-2/cost/paced-2.txt`.
The runs are `eg2-hi-events-cost-2026-11-08.csv`; the raw log is
`~/.cache/ms20-rt-eg2-hi-2/cost/paced-1.txt` on the Linux workstation.

By simplification, before the prepared edge: the run-time integrated Q22 edge cost 1.03
us/sample with fast retriggers (about 43 implicit steps an edge); Q22 at its DC threshold
0.217, at 5.17 us of event offset. Restarting the contour on every attack-gate change, or
holding the window to its first step-size rule, cost 0.6 to 1.0 us/sample on the short B
bench; the restart and lag rules above brought it to 0.2.

## HI REV 1: discretisations for twice the rate (rt-filter-disc, D112)

The question: a discretisation that keeps every guarded figure at 96 kHz (twice 48 kHz) at 2 us
a 48 kHz sample or less at the default panel and LP 7 PEAK 7. **None does.** Each candidate is
an `rev1::Options` switch (`disc`) or a native rate (`MS20_HI_NATIVE`), held to the same tests
with ngspice required; costs are on-CPU time under the exclusive lock, evidence in
[rt-filter-disc](rt-filter-disc).

| Candidate | Default (us a sample) | LP 7 PEAK 7 | Guarded figures |
|---|---:|---:|---|
| Trapezoidal, 4x (D109's model) | 5.17 | 5.99 | all kept |
| Trapezoidal, 2x | 1.85 (1.62 without resampling) | 2.37 (2.17) | out: harmonics 0.15 to 0.20 dB (ceilings 0.035 to 0.052), mark 8's self-oscillation 25 and 18 cents, the sweep -16.7 dB, the in-band response near 20 kHz |
| Trapezoidal, 3x | about 2.6 (2.38 without resampling) | about 3.3 (3.14) | out: harmonics 0.071 and 0.084 dB (default), 0.060 and 0.079 (LP 7 PEAK 7), mark 8's self-oscillation 11.8 and 9.0 cents, the sweep -21.3 dB (ceiling -22), the band near 20 kHz |
| 1. Exponential integrator, 2x | 3.09 | 3.28 | out: harmonics at drive 2 0.108 and 0.099 dB; diverges at both PEAKs and CUTOFFs 10 and in two self-oscillating cases; 292 capped solves in the sweep; the high-pass's small-signal corners off (unexplained, below). Kept: harmonics at drive 1 0.009 and 0.015 to 0.018 dB, the VCA's law 2e-6 dB, the low-pass's resonances |
| 2. Higher-order implicit (TR-BDF2, two-stage Radau IIA), 2x | at least 3.2 | at least 4.3 | not built: two Newton solves a step (TR-BDF2), or one of twice the size (Radau IIA: a 12 by 12 system, eight times the elimination), each at least the trapezoidal step's 0.81 and 1.09 us |
| 3. Prewarping per pole, 2x | as 1 | as 1 | not built apart: the poles that set the resonance are formed through the transistors' conductance, so per-pole warping needs candidate 1's linearised state space, its per-step cost and its stale linearisation |
| 4. Trapezoidal, 3x | (row above) | (row above) | |

**Why none can.** The trapezoidal rule at twice the rate already costs 2.37 us at LP 7 PEAK 7
(2.17 before resampling), over the 2 us gate; every candidate does at least its work a step.
And at twice the rate the junctions' nonlinearity itself, taken to second order over the step,
costs about 0.1 dB of harmonics at the takes' hottest drive whatever the linear part's
treatment: the exponential integrator, exact for the linear network and the junctions'
small-signal conductance, still reads 0.108 dB there, as the trapezoidal rule reads 0.079 to
0.104. Keeping that figure at twice the rate needs a higher order for the junctions, which costs
two or more solves a step.

**The exponential integrator** (candidate 1, `hi::exp`, derivation in
[filter-hi.md](filter-hi.md)): each block's network with the junctions' operating-point
conductance and charge capacitance exact (`e^(A h)` and its phi-functions), the signal input a
cubic through four samples (one sample of look-ahead, so each block lags its input one step), the
junctions' remainder a line over the step. Its small-signal response is three to four times
closer to ngspice than the trapezoidal rule's at 2x (5 kHz: 0.037 against 0.118 dB from the 4x
model; 10 kHz 0.13 against 0.53), and it keeps the harmonics at the ordinary drive. It fails
where the circuit moves far from the point it was linearised at: as EG2 raises the low-pass's
CUTOFF the transistors' conductance grows many times, the remainder becomes the stiff part, and
the solve diverges (fc 6.9 V in the sweep); and at a 33 kHz oscillation, three samples a period.
Re-linearising as the cutoff moves would rebuild a 70 by 70 matrix exponential (milliseconds),
or tabulate the matrices against fc for every PEAK and VOLUME setting. Its high-pass corners at
PEAK 0 sit 0.2 to 95 cents off, a defect not traced (it would not change the cost). With its 14
states (the eight capacitors and the six junction capacitances) it costs 1.4 to 1.7 times the
trapezoidal step, and it iterates more (1.65 against 1.16 a solve at the default).

**So, as D112 orders,** HI's filters run at twice the rate with the trapezoidal rule and its
measured distances (the 2x row above; their figures in `rt-filter-hi-2/study/rate2-tests.log`
and `best-rate2-tests.log`), and the four-times model stays as the higher quality.

## HI REV 1: the quality setting (rt-filter-hi-mode)

The filter path at each quality (`Path::with_quality`; D113), paced at 256 frames and 48 kHz under
the exclusive timing lock by `scripts/realtime/bench_filter_hi2.sh PERIOD 2 FACTOR`: five 2 s runs
a case, 50 ms untimed first, the resampling included. On-CPU time a sample (schedstat), the
median of five with the range; the worst block is wall time against the 5.33 ms period, whose
34 % is 1.81 ms. Evidence in [rt-filter-hi-mode](rt-filter-hi-mode).

| Case | HI (twice) | Worst block | Higher quality (four times) | Worst block |
|---|---:|---:|---:|---:|
| Default panel | 2.34 (2.29 to 2.44) us | 0.78 to 0.87 ms; one 1.69 ms (32 %) | 5.45 (5.35 to 5.48) us | 1.66 to 2.05 ms |
| LP 7 PEAK 7 | 2.94 (2.84 to 3.04) us | 0.90 to 1.02 ms (19 %) | 6.27 (6.18 to 6.40) us | 1.84 to 2.27 ms |
| Both PEAKs and CUTOFFs 10, drive 2 | 5.32 (5.28 to 5.51) us | **2.59 to 2.77 ms (49 to 52 %)** | 4.77 (4.55 to 5.06) us | 1.44 to 1.65 ms; one 3.70 |

HI ran 21:44 to 21:45 at load 3.2 to 2.2 (`cost-2.csv`, `cost-2.load`); the higher quality 21:28
to 21:29 at load 3.5 to 2.3 (`cost-4-quiet.csv`; a repeat at load 16 to 20 is not used). No solve
reached its cap in any run.

**HI misses the block limit at its costliest settings by 0.8 to 1.0 ms.** Its default and LP 7
PEAK 7 blocks are within it. With both PEAKs and CUTOFFs at 10 the filters oscillate near 25 kHz
at 96 kHz, 3.8 steps a period, where no start predicts the next step well. Newton takes 3.25
iterations a solve, against 1.17 at four times, so this setting costs more at twice the rate than
at four. The worst blocks fall in the first 0.25 s after the filters start, where the oscillation
builds up: up to 9,200 iterations a block (6 a solve), against 4,800 once it is steady.
At twice the rate these settings first capped 80 solves a run. A bounded retry now drops a start
not converged in four iterations once for the last solution (`rev1::RETRY`); it removes every
cap; at four times it retries 524 of 600,000 solves at these settings, which then take 1.173
iterations a solve against 1.160 without it. Measured
without success at twice the rate, the iterations a solve staying 3.2 to 3.4:
- the period start read whole periods back, by an 8-point interpolation, or as the step one
  period back added to the last solution;
- the update limit at 0.2 V (which capped 3,452 solves) and 0.4 V;
- the diodes' current guess, their current limit, and both together (34 capped solves).

What would meet it, unmeasured as a mode: HI running these settings at four times, where they
cost less (1.44 to 1.65 ms); or a larger block budget for the filters. Both are the lead's to
choose.

## HI REV 1: the rate chosen from the settings (rt-filter-hi-mode, D115)

**The threshold, measured** (`scripts/realtime/study_filter_switch.sh threshold`, under the
exclusive lock at load 1.0 to 2.0, `rt-filter-hi-mode/switch/threshold*.csv`). For CUTOFF sweeps at
PEAK 10, each setting settles 50 ms and runs 1 s in 256-frame blocks back to back, at twice and
at four times; the iterations a solve, the most in one block, and the worst block's wall time,
against each filter's predicted pair (`rev1::pairs`). Near the top, both filters at the CUTOFF
under drive 2, then the high-pass alone under drive 1:

| CUTOFF | High-pass pair | Both: twice | Both: four times | High-pass alone: twice | High-pass alone: four times |
|---|---:|---|---|---|---|
| 9.0 | 16.9 kHz | 3.67 a solve, 2.13 ms | 3.55, 3.14 ms | 2.90, 1.35 ms | 2.47, 2.13 ms |
| 9.5 | 24.2 kHz | 1.35, 0.72 ms | 2.37, 2.26 ms | 1.18, 0.55 ms | 2.11, 2.15 ms |
| 9.6 | 26.0 kHz | 7.64, 3.96 ms | 2.41, 2.83 ms | 5.69, 2.98 ms | 2.00, 1.87 ms |
| 9.7 | 27.8 kHz | 6.67, 2.84 ms | 4.60, 4.08 ms | 5.22, 2.52 ms | 3.13, 3.14 ms |
| 9.8 | 29.6 kHz | 5.74, 2.50 ms | 4.36, 3.88 ms | 4.00, 1.73 ms | 2.03, 2.34 ms |
| 9.9 | 31.6 kHz | 2.86, 2.07 ms | 2.00, 3.48 ms | 2.27, 1.61 ms | 1.38, 2.06 ms |
| 9.92 | 32.0 kHz | 2.93, 2.56 ms | **1.17, 1.26 ms** | 2.36, 1.91 ms | **1.16, 1.06 ms** |
| 10 | 33.6 kHz | 3.43, 2.29 ms | **1.17, 1.12 ms** | 2.48, 1.69 ms | **1.16, 1.09 ms** |

Four times turns cheap exactly where the high-pass's pair reaches 32 kHz: there the model's
oscillation locks to four steps a period (48 kHz) and the period start predicts it. Below, four
times costs more than twice almost everywhere. The low-pass alone never gains: at its pair of
34.7 and 35.9 kHz (CUTOFF 9.9 and 10) four times iterates as often a block as twice, with twice
the steps (1.55 against 1.44 ms). So HI changes rate on the high-pass's pair alone: up at
32.2 kHz, down below 31.9 kHz (the band between the last measured pair where four times is
costly and the first where it is cheap), at least 10 ms apart. At PEAK 7 no filter's cost
depends on the rate this way (`threshold-peak7.csv`: twice at most 1.03 ms, four times at most
1.90 ms), and its pair stays below the threshold up to CUTOFF 10 (28.7 kHz).

**Where no rate meets the limit.** At PEAK 10 between CUTOFF 9.6 and 9.9 (the high-pass's pair
26 to 31.6 kHz), the model oscillates at five or six steps a period at four times, two or three
at twice, and Newton takes 2 to 7.6 iterations a solve at either rate. The worst blocks are 1.6
to 4.1 ms; eight times is worse still (2.4 to 3.4 iterations, 3.7 to 6.2 ms), and without the
period start both rates take 4 to 7 iterations. This is the cause found, not cured; no rate change
helps there. A sweep through the threshold at PEAK 10 passes it.

**The paced bench with HI's path** (`bench_filter_hi2.sh PERIOD 2 hi`, with the switch sweeps
at PEAK 7 and PEAK 10 added as cases) has not run. Its first queue for the exclusive lock
(2026-11-08 23:19 to 01:15) ended when the owner gave another project's real-time measurements
priority. Then it waited two hours twice on 2026-11-09, 04:39 to 06:39 and 10:08 to 12:08, without
the lock ever coming free. Other projects held it shared without a gap: the SY-1 lab's reference batch,
the 808 plug-in's audition renders (four ngspice jobs on two-hour timeouts), and another ms20
worker's tests. Two other exclusive waiters were starved with it. The SY-1 session stopped its
batch for a window at 08:40, but the other holders kept the lock. Until it runs, HI's cost is the
threshold study above (under the lock at load 1 to 2) and the figures of the fixed rates: at
twice where HI runs at twice, at four times where it runs at four.

## Keyboard and VCOs: stopped at the reset precursor (rt-vco-hi, 2026-11-08)

**No pitch-path cost or acceptance result.** The regenerative reset subtotal failed
without an identified cause. Counting its initial 4x failure, the switching-window
trial was a fourth attempt, one beyond the brief's three-experiment limit. That
overrun is recorded in the worker report; model work stopped. This does not establish
that D114's 0.6 us slice is impossible. No larger slice was adopted.

`ms20::hi::vco_reset::Reset` retains the three reset transistors, reset diode, half-rail
divider, timing capacitor and declared ESR from `ms20-circuit`, including the devices'
terminal resistances and junction charges. It reuses HI's existing linear reduction
and seven-control Newton block. The keyboard, converters, grounded-gate cascodes,
buffers, shapers and band-limiting are outside this precursor; their cost is absent.
The exact boundary and rejected solves are recorded in [fidelity.md](fidelity.md#keyboard-and-vcos-stopped-at-the-reset-precursor-rt-vco-hi-2026-11-08).

| Requested measure, 256 frames at 48 kHz | Result |
|---|---|
| Entire pitch path, mean at most 0.6 us a sample | Unmeasured; no working pitch path. |
| Default note and both VCOs | Unmeasured. |
| Highest key at 4 feet, fast portamento, narrowest PW | Unmeasured. |
| Worst block below 34 % of 5.333333 ms | Unmeasured. |
| Complete accepted runs and zero capped solves | No accepted runs; the reset subtotal reaches its cap. |

`scripts/realtime/bench_vco_reset.sh` builds the rejected subtotal in release, then
takes the exclusive timing lock normally, at nice 19 and idle I/O priority, four build
jobs and `~/.cache/ms20-target-rt-vco-hi`. Its warm-up must complete before any paced
block is timed. A warm-up failure is an error and cannot produce a CPU acceptance row.
The release build completed, but the worker cancelled its own queued lock request
after the model stop; the binary did not run and no locked timing was collected.
The required next work is to identify the reset integration/solve failure before
measuring a completed cost matrix. A circuit-derived event/flow map, as the CA-72's
core uses, is a possible separate brief, not a demonstrated remedy or a measured cost.

## VCO cores: the reset as an event (rt-vco-hi-2, 2026-11-08)

`ms20::hi::vco_core::Core` alone (one VCO's core at 48 kHz, its map prepared before timing; the
converters, keyboard and shapers are not built), `examples/vco_core_cost.rs`, 256 frames, paced,
two 2.1 s runs a case, one thread, no allocation in any timed block. **Preliminary: run outside
the exclusive timing lock** (`scripts/realtime/bench_vco_core.sh` waited 50 minutes for it and
timed out: two of another project's lab processes held it shared, with all four ngspice slots,
for over an hour), at a load of 4.3 (`rt-vco-hi-2/cost-unlocked-2026-11-08.csv`).

| Case | Mean a sample | Worst block, wall | Worst block, CPU |
|---|---|---|---|
| C-3 at 8' (261.6 Hz), steady | 0.006 to 0.011 us | 4.8 to 124 us | 6 to 10 us |
| C-4 at 4' (2093 Hz), steady | 0.031 to 0.038 us | 37 to 129 us | 28 to 35 us |
| The map's top (10.5 kHz), steady | 0.055 to 0.060 us | 22 to 36 us | 23 to 38 us |
| The current swept across the map in 0.1 s (a lookup every sample) | 0.044 us | 26 to 30 us | 25 to 28 us |

So one core is at most a tenth of D114's 0.6 us for the whole pitch path, and its worst block is
at most 2.4 % of the 5.333 ms period (the brief's limit 34 %). Each reset adds a 64-tap step (the
cost grows with pitch); a lookup is a logarithm and three Catmull-Rom interpolations. The map
costs about 1.0 s a section on eight threads once a process. The locked, paced matrix and the
whole path's cost remain to be measured (the queued locked run was stopped at the owner's priority
pause on 2026-11-09).

### The whole pitch path (rt-vco-hi-2, 2026-11-09)

`ms20::hi::pitch::PitchPath`: the keyboard's held CV with portamento, the output network into both
ladders, MASTER TUNE's bus loaded by both converters' bases, both converters' tables and both full
cores (`examples/pitch_cost.rs`, `scripts/realtime/bench_pitch.sh`). The currents are kept while the
CV is still. **Preliminary, outside the lock** at a load of 11 to 13 (one 2.1 s run a case):

| Case | Mean a sample | Worst block, CPU |
|---|---|---|
| A held C-3, the default panel | 0.055 us | 16 us |
| The keyboard's top C at 4' on both VCOs | 0.099 us | 51 us |
| A legato line with portamento 0.3 (the CV moving every sample) | 0.233 us | 70 us |

Within D114's 0.6 us for the path (without the shapers, PW and the trigger, not built). The locked, paced runs (`bench_vco_core.sh`, `bench_pitch.sh`) waited 3.7 to 3.9 hours for the exclusive lock, held shared by other projects' runs, and were stopped; none is claimed.

### Locked, paced (rt-vco-hi-2, 2026-11-09, commit 47192a4)

Under the exclusive timing lock at 256 frames and 48 kHz on the Linux workstation, load 4.1 to 6.5
(`rt-vco-hi-2/cost-locked-core-47192a4.csv`, `cost-locked-pitch-47192a4.csv`); no allocations in any
timed block.

| Case | Mean a sample | Worst block, CPU |
|---|---|---|
| One core, C-3 at 8' | 0.009 to 0.012 us | 9 us |
| One core, C-4 at 4' | 0.019 to 0.023 us | 40 us |
| One core, the map's top | 0.060 to 0.062 us | 34 us |
| One core, the current swept | 0.086 to 0.092 us | 43 us |
| The path, held C-3 | 0.058 to 0.067 us | 52 us |
| The path, top C at 4' | 0.18 to 0.25 us | 82 us |
| The path, legato line with portamento | 0.28 to 0.34 us | 92 us |
| The path with both VCOs' shapers, held C-3 | 0.57 to 0.58 us | 351 us |
| The path with shapers, top C at 4' | 1.58 to 1.64 us | 705 us |
| The path with shapers, legato line | 0.77 to 0.78 us | 317 us |

Without the shapers the path is within D114's 0.6 us at every case (its wall-clock worst blocks, up
to 5 ms, were other processes preempting it: their CPU time was at most 82 us). With the shapers
it is not: 0.57 to 1.64 us a sample. Every worst block is at most 13 % of the 5.333 ms period (the
brief's limit 34 %).

### The pitch path on both reference builds (vco-merge, 2026-11-24)

After the merge into the reference-build line, the VCO models take a `Calibration`; their per-sample
code is unchanged and the 2026-11-06 render bit-identical
(`docs/work/reference-2026-11-23-vco-merge-report.md`). `scripts/realtime/bench_pitch.sh` with
`MS20_CALIBRATION`, under the exclusive timing lock, 08:22 to 08:24 at load 25 to 28 (other projects'
processes that take no lock), three 2.1 s runs a case, no allocations in any timed block
(`docs/work/reference-2026-11-23-vco-merge-evidence/cost/`). Mean a sample (wall), and the worst block's
CPU time:

| Case | 2026-11-06 | Worst, CPU | 2026-11-23 | Worst, CPU |
|---|---|---|---|---|
| The path, held C-3 | 0.044 to 0.046 us | 29 us | 0.041 to 0.046 us | 25 us |
| The path, top C at 4' | 0.083 to 0.089 us | 110 us | 0.067 to 0.074 us | 113 us |
| The path, legato line with portamento | 0.31 to 0.35 us | 87 us | 0.31 to 0.33 us | 90 us |
| With both VCOs' shapers, held C-3 | 0.67 to 0.73 us | 187 us | 0.65 to 0.72 us | 181 us |
| With shapers, top C at 4' | 1.70 to 1.78 us | 482 us | 1.83 to 1.94 us | 534 us |
| With shapers, legato line | 0.82 to 0.89 us | 267 us | 0.90 to 0.93 us | 288 us |

2026-11-06's figures with the shapers sit 6 to 17 % above the locked table's (commit 47192a4), at a load five times
higher, on the same code. 2026-11-23 costs the same without the shapers and about 5 to 8 % more with
them at the top C and on the legato line. With the shapers the path stays over D114's 0.6 us on both
builds, as recorded; every worst block's CPU time is within 10 % of the 5.333 ms period (wall-clock
worst blocks to 2.5 ms were preemption at that load). The core bench was not re-run: both builds'
cores are the same parts.
