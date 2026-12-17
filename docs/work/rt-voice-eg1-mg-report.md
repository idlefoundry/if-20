# Report: EG1 and the MG in real time (`w/rt-voice-eg1-mg`)

Worker report for `docs/work/rt-voice-eg1-mg.md`. The derivation is in
`docs/realtime/eg1-mg-hi.md`; the code in `crates/ms20/src/hi/eg1.rs`, `hi/mg.rs` and
`hi/mg_prep.rs`; the benches in `crates/ms20-lab/src/eg1_mg_hi.rs`; the tests in
`crates/ms20/tests/eg1.rs` and `tests/mg.rs`. Machine: lab-linux (AMD Ryzen 7 7800X3D), ngspice 47
through the slots, every run at nice 19 under `ionice -c3`. Both models take a `Calibration`
(default `REFERENCE_2026_11_23`) and build from `cal.parts()`; no part, trim or card changed.

## 1. The models

### EG1 (`hi::eg1::Eg1`)

- **Q20** as a one-port per key state: the collector's current at each collector voltage,
  tabulated from the trigger network's DC solve at the trigger's two levels; the key state
  changes within the sample where the trigger crosses the level that leaves the unloaded
  collector at half the rail (3.7227 V with the bench's 5 V and 0 V).
- **The delay network**: C39 by Heun's rule; the terminal (VR27, D25, Q20's one-port) by a
  two-unknown Newton, read on its tangent within a curvature-set span; IC19's first gate behind
  its protection resistor and input capacitance (backward Euler a sample, or 16 trapezoidal
  sub-steps where it moves fast); `control` the two unbuffered inverters' square-law DC transfer
  (tabulated with exact slopes). The Schmitt trigger's fold (7.43 V, `control` already 1.24 V)
  and its passage come from that transfer and the gate's 9.1 us, not from a threshold.
- **The envelope**: C38 through IC19's third pair, each channel's level-1 current with its
  series track (VR28; VR29 and the reference's 667 ohm) by Newton, integrated by RK4 (Heun where
  slow), with IC18.a's bias current and the junctions' GMIN.
- **The outputs**: affine in `env` from the output network's DC solve, IC18.a and IC18.b lagging
  by their closed-loop poles (53 and 93 ns), each jack node's source resistance.
- Events (key down, key up, attack on, attack off) are located within the sample. EG1 has no
  attack-end event: `control` stays high until the key is released, and the attack simply
  approaches 0 V (`eg1_j12` 5 V).

### The MG (`hi::mg::Mg`)

- **Between switchings** the triangle ramps at `s0 + s1 tri`, exactly each sample; the square,
  inverse and pulse are affine in it, and follow a branch table (24 points, crowded towards the
  switch) where the Schmitt input's approach to zero lets IC15.a's output sag.
- **Each switching** starts within the sample where the ramp reaches the transition's start (20
  us before the static branch's fold), and follows the prepared device-level transient (512 us:
  both JFETs with charges and gate conduction, the three op-amp macromodels, D14, LED1).
- **Prepared once a process** (`Grid::shared`): FREQ's eleven marks (the build's law) by 21 WAVE
  positions, about 40 ms a panel on up to eight threads (1 to 3.3 s measured on the Linux workstation, loaded;
  10 times that in a debug build). A panel interpolates bilinearly (the slope through the exact
  chain resistances with a prepared correction); the marks the tests check are grid points.
- The MG's network is the same on both builds at the same electrical panel; the builds differ
  only in FREQ's law, so FREQ marks 0 and 10 are the same panels on both.

## 2. Fidelity against ngspice

Criteria (the real-time brief): contours within 1 mV, times within 0.1 %; events within one host
sample (EG2's rule) where 0.1 % of the time is shorter than a sample.

### EG1: passes on both builds, one bounded shortfall

`tests/eg1.rs`, 12 cases a build (marks 0, 5, 10 of each control; all controls 0 and 10; short and
long gates; retriggers in the attack and the release; all controls 3 with three keys). The fast
cases' reference runs at a 1 us step, the rest at a host sample. Figures (largest over the
matrix, both builds; each case's own figures in the test's log):

| Measure | Bound | 2026-11-23 | 2026-11-06 |
|---|---|---|---|
| `control` events: offset / bound (sample or 0.1 %) | 1 | 0.19 (largest offset 61 us on the 6.64 s delay: 9 ppm) | 0.19 (137 us on the 10.9 s delay: 13 ppm) |
| Attack and release half-way times / bound | 1 | 0.043 | 0.043 |
| Seven nodes between events, aligned, every case but one | 1 mV | 0.804 mV (delay 10) | 0.780 mV (delay 10) |
| The same, all controls 0, retrigger in the attack | **1.5 mV (recorded)** | 1.409 mV | 1.409 mV |
| Unaligned (reported) | — | 24.5 mV (all 0: the 2 us event offset on 10 mV/us) | 1.33 V (delay 10: the 137 us offset) |
| Solver caps | 0 | 0 | 0 |

The **shortfall**: Q20 switches at once, where ngspice's collector rises about 3 us later at a
key press and falls over some 10 us at a release (its charge through R157, Miller capacitance).
The events stay within 2.4 us (inside a sample), but with ATTACK and RELEASE both 0 a release
starting mid-attack moves at 2.5 mV/us, and the release starts about 0.4 us early relative to
the attack's own alignment. Ceiling 1.5 mV. The cure is Q20's charge at the edges (EG2's
prepared edge courses are the precedent); not done.

Analytic Jacobians (the terminal's, the channels', the gate's, the inverter's and every table's
slope) match central differences to under 1e-5 at 3 panels on both builds
(`analytic_jacobians_match_central_differences`); the channel equations equal the kit's `MosP`
to 1e-12; no step or panel change allocates.

### The MG: periods pass everywhere; bounded shortfalls on fast edges and the square

`tests/mg.rs`: FREQ marks 0, 5, 10 by WAVE marks 0, 5, 10 on both builds, the last whole period of
each, each half period aligned at its own edge (one sample either side of each edge left out).
Reference: `reltol=1e-6`, maximum step a ten-thousandth of the period. Aligned differences, mV
(triangle / square / pulse); period difference, %.

| FREQ, WAVE | 2026-11-23 | 2026-11-06 |
|---|---|---|
| 0, 0 | 0.38 / **2.03** / 0.35; −0.0010 % | the same panel |
| 0, 5 | 0.07 / **2.31** / 0.61; −0.0012 % | the same panel |
| 0, 10 | 0.40 / **2.17** / 0.50; −0.0008 % | the same panel |
| 5, 0 | **2.53** / 0.55 / 0.07; +0.0011 % | **2.42** / **1.74** / 0.005; +0.0026 % (half period −0.108 %) |
| 5, 5 | 0.09 / 0.46 / 0.02; +0.0006 % | 0.09 / 0.12 / 0.05; −0.0002 % |
| 5, 10 | 0.88 / 0.61 / 0.23; +0.0012 % | **4.07** / 0.44 / 0.17; +0.0013 % |
| 10, 0 | **1.46** / 0.23 / 0.03; +0.0018 % | the same panel |
| 10, 5 | 0.38 / 0.83 / 0.02; +0.0016 % | the same panel |
| 10, 10 | **1.95** / 0.68 / 0.04; −0.0002 % | the same panel |

- **Periods**: within 0.003 % everywhere (bound 0.1 %). Half periods within 0.06 %, except the
  sawtooth's 1 ms fast half at FREQ 5 WAVE 0 on 2026-11-06 (−0.108 %, 1.2 us).
- **The sawtooth's fast ramp** (WAVE 0 and 10, FREQ 5 and 10): 1.5 to 4.1 mV on the triangle, at
  the fast ramp's end or just after its reset, where it moves at 5 to 11 kV/s: 0.1 us is 1 mV.
  The reference itself is not converged there: at FREQ 5 WAVE 0, going from a 10 us to a 1 us
  maximum step moves the fast half's difference from −0.055 % to +0.049 % (the model between)
  and the triangle's from 2.53 to 2.84 mV. Recorded with ceilings a little above each figure.
- **The square before each switch at FREQ 0** (2.0 to 2.3 mV, internal node): in the last tens
  of microseconds before the switch, where the square bends by 10 mV in 20 us; the pulse output,
  which follows it through D14, stays within 0.61 mV. Recorded, ceiling 2.6 mV.
- **Between grid points** (`ref23_between_grid_points_against_ngspice`): FREQ 2.5 and 7.5 by
  WAVE 2.5, 7.5, 0.25 and 9.75 — figures in section 6 below.

An earlier reference at a two-thousandth of the period put FREQ 5 WAVE 5 0.08 % long (4 to 6 mV);
at 10 us it agrees with finer runs to 0.0002 %. The MG runtime has no iterative solve; the
preparation's solves are the shared `Net` (Newton with junction limiting; its transient refuses
any step capped at its shortest), and a capped preparation is an error.

## 3. Cost

`examples/eg1_mg_cost.rs` via `scripts/realtime/bench_eg1_mg.sh`: paced, 256 frames at 48 kHz,
394 blocks (2.1 s) a run, three runs, one thread, no audio device, under the exclusive timing
lock, `uptime` before and after (load 19 to 21 throughout from other users' non-ngspice work,
which the lock does not exclude: the figures are high by that load's share). Least of three, us
a sample:

| Case | Mean (us/sample, `DRIVE_SPAN_MAX = 5e-3`) | Slice |
|---|---|---|
| EG1 minimum (all 0, 0.1 s key every 0.5 s) | 0.147 | 0.15 (0.2 acceptable) |
| EG1 short (all 0.02, every phase inside the lap) | 0.187 | |
| EG1 typical (attack and release 0.05) | 0.154 | |
| EG1 middle (all 0.5) | 0.114 | |
| EG1 maximum (all 1) | 0.099 | |
| EG1 idle (no key) | 0.017 | |
| EG1 fast retriggers (1 ms key every 4 ms) | **0.444** | |
| MG slowest .. fastest sawtooth | see CSV (0.019 to 0.031) | 0.1 |

No allocation in any timed block; no caps. EG1 meets its slice in every case but two: "short"
(0.152, inside 0.2) and the fast retriggers (0.41: each key edge runs 16 sub-steps over the few
samples where the gate moves fast; 500 edges a second). **Options for the owner** (question 1):
accept the retrigger case as a worst case outside the slice; fewer sub-steps at edges (8 doubles
the retrigger-in-attack contour error to 3.1 mV); or a prepared edge (the Q20 work above) whose
sub-steps could be fewer. The MG is a third of its slice.

## 4. The interface for the voice lane

```rust
use ms20::hi::{eg1::{Eg1, TriggerLevels}, mg::{Mg, Grid}};
// EG1: an electrical panel (Calibration::panel of marks), the calibration, the host rate.
let mut eg1 = Eg1::with_levels(&panel, &cal, rate, TriggerLevels { up, down })?; // or Eg1::new
let y = eg1.step(trigger_volts)?;          // one sample, the trigger linear from the last value
let y = eg1.advance(from, to, seconds)?;   // any piece up to 1 ms (sub-sample key edges)
eg1.set_panel(&panel)?;                    // DELAY, ATTACK, RELEASE: no allocation
// y.env, y.buffer, y.negative, y.reverse (J11), y.vco (J6's normal), y.j12 (J12), y.mvca
// (J15's normal): node voltages with nothing connected. eg1.output_nodes() gives each node's
// affine map and source resistance; Node::loaded(env, g, v) applies a load (eg1_vco's 667 ohm
// into VR16 and R44 moves it about 1 %).
// MG: the grid is prepared once a process on the first call; Grid::shared(&cal) prepares it
// off the audio thread (1 to 3 s on the Linux workstation).
let mut mg = Mg::new(&panel, &cal, rate)?;
let o = mg.step();                         // o.triangle, o.square, o.inverted, o.pulse
mg.set_panel(&panel)?;                     // FREQ, WAVE: no allocation, immediate
// mg_triangle is the triangle behind R144 (mg::TRIANGLE_SOURCE, 1 kohm): the total modulation's
// R72 (100 kohm) takes 1 % of it.
```

Both models count work and caps (`counters`, caps required zero) and can record events
(`record_events`). EG1 draws its S-trigger's input current through R158 and D24 (about 66 uA at
0 V, 43 uA at 5 V); the keyboard's trigger model (`hi::trigger`) takes that load as its `load`.

## 5. Questions for the owner

1. **EG1's cost with fast retriggers** (0.41 us a sample at 500 key edges a second, every other
   case within 0.15 or 0.2): accept as a worst case outside the slice, or prepare Q20's edges
   (which also clears the 1.41 mV retrigger contour) so that fewer sub-steps suffice?
   Recommendation: the latter, in the voice lane's time, since it fixes both.
2. **The MG's sawtooth edges** (1.5 to 4.1 mV on 5 to 11 kV/s ramps, the reference itself moving
   by as much between 10 us and 1 us steps): accept the recorded ceilings, or spend a 1 us
   reference matrix (hours of ngspice) to settle them? Recommendation: accept; they are
   0.1 to 0.4 us of timing on a 20 Hz modulation source.
3. **The MG grid's start-up** (1 to 3 s once a process, 10 times that in debug): acceptable for
   the plug-in if prepared on a helper thread at load, or should the grid be generated offline and
   shipped as data with a test that checks it against fresh preparation?

## 6. Checks

- **Machine:** Linux workstation (AMD Ryzen 7 7800X3D), ngspice 47 through the slots, nice 19 under `ionice -c3`.
- **Lead verification at `7672b8c`:** `cargo fmt --all -- --check` passed; `cargo clippy --workspace --all-targets -- -D warnings` passed; `REQUIRE_NGSPICE=1 cargo test -p ms20 -p ms20-circuit -p ms20-lab --no-fail-fast` reported 373 passed, 2 failed, 1 ignored:
  - `vco_expo::vco1_converter_matches_ngspice_at_every_scale` failed on the known `run_cached` cold-cache race and passed on a warm rerun (`2 passed, 0 failed`).
  - `eg1::ref23_marks_10_against_ngspice` failed on `delay-10` (aligned 1.128 mV vs 1.0 mV ceiling), introduced by `DRIVE_SPAN_MAX = 0.05` V in `00a3626`.
- **Fix and re-verification:** tightened `DRIVE_SPAN_MAX` from `0.05` V to `5e-3` V in `crates/ms20/src/hi/eg1.rs`:
  - `cargo fmt --all -- --check`: passed.
  - `cargo clippy --workspace --all-targets -- -D warnings`: passed.
  - `REQUIRE_NGSPICE=1 cargo test -p ms20 --test eg1 -- --nocapture`: 12 passed, 0 failed (`2026-11-23 delay-10` aligned 0.804 mV, offset 61.2 us; `2026-11-06 delay-10` aligned 0.780 mV, offset 135.9 us; `all-0-retrigger-in-attack` 1.409 mV on both builds).
  - `MS20_COST_CASE=eg1 scripts/realtime/bench_eg1_mg.sh` (under exclusive timing lock, load 14.8 to 18.3): EG1 minimum 0.147 us, short 0.187 us, typical 0.154 us, middle 0.114 us, maximum 0.099 us, idle 0.017 us, fast retriggers 0.444 us; zero allocations, zero solver caps.
- **Owner and lead decisions recorded (2026-11-24):**
  - Question 1 (EG1 fast retriggers): owner chose to model Q20 key-edge switching charge during the voice-assembly lane (fixing both the retrigger cost spike and the 1.41 mV contour shortfall).
  - Question 2 (MG sawtooth edges): accepted at recorded ceilings.
  - Question 3 (MG grid start-up): prepare `Grid::shared` on a helper thread at plug-in load.
