# The real-time models on `REFERENCE_2026_11_23`: worker report

Branch `w/reference-2026-11-23-build` (worktree `~/Code/ms20-circuit-w-reference-2026-11-23-build` on the Linux workstation),
from 6c8145b. Brief: `docs/work/reference-2026-11-23-realtime.md`. Every simulation is ngspice 47 on the Linux workstation
through plugin-kit-spice's slots; every timing run under the timing lock held exclusively. Builds and tests ran at
nice 19 under `ionice -c3` with `CARGO_BUILD_JOBS=4`, offline, in the task's own `CARGO_TARGET_DIR`
(`~/.cache/ms20-rt23/target`). No other machine ran anything.

## 1. The survey (written before any change)

Every place in `crates/ms20` (at 6c8145b) that fixes a build, trim, part value or pot law.

### What the crate holds

The crate's HI models on this branch are the REV 1 filters with the early VCA (`hi/rev1.rs`, D109 to D117) and
EG2 (`hi/eg2.rs`'s contour with `hi/eg2_events.rs`'s events, D110 and D111). The rest of `src` is the
device-level Reference engine's adapter (`adapt.rs`), the LM13600 section fit (`lm13600.rs`, D107), the reduced
filter prototype of D105 and D106 (`hi/filter.rs`), the rejected EG2 candidates (`hi/eg2_hybrid.rs`,
`hi/eg2_logic.rs`) and shared numerics (`hi/lin.rs`, `exp.rs`, `expm.rs`, `up.rs`).

**The VCO cores are not on this branch.** The accepted VCO cores and pitch path (D118, D119) and the shapers
(D120) live on `w/rt-vco-hi-2` (7a6171f), which `w/realtime` (3f158f6) never merged: `git merge-base
--is-ancestor w/rt-vco-hi-2 HEAD` is false, and its `hi/vco_core.rs`, `vco_expo.rs`, `vco_reset.rs`,
`vco_prep.rs`, `pitch.rs`, `keyboard.rs`, `shapers.rs`, `total.rs` and `trigger.rs` are absent here. This task
may not touch other branches, so they are not re-verified here (question 1).

### Fixed builds, trims and parts

| Where | What is fixed | Effect on `REFERENCE_2026_11_23` |
|---|---|---|
| `hi/rev1.rs:38`, `BUILD` | `Build::REFERENCE_2026_11_06`, used by `Rev1::build`, `Rev1::set_panel` and `pairs` | the REV 1 HI path can only render 2026-11-06 |
| `hi/rev1.rs:39`, `TRIMS` | `Trims::REFERENCE_2026_11_06`, the same three uses | `Trims::REFERENCE_2026_11_23` equals it today, so no figure moves; a later trim would not flow |
| `hi/rev1.rs`, `LP.borrowed` | the low-pass block takes the early VCA's input, R123 6.2 kΩ and R121 220 Ω (`Section::VcaOutput`), as LP OUT's load | on `Vca::Klm307` those parts don't exist (R38 3.3 kΩ and R39 220 Ω take their place), so the path fails to build; the build report found this load moves PEAK 10's low CUTOFF pitch by up to 125 cents |
| `hi/rev1.rs`, `VCA_LINEAR`, `vca_lin` and Q19 | the VCA block is the early Q19 stage | there is no HI model of the KLM-307's 2SC945 pair (two transistors, C8 into IC-5's virtual ground) |
| `hi/rev1.rs`, `HP`, `LP`, `HP_CONTROL`, `LP_CONTROL`, `RAIL` | part lists by designator, every value read from the typed parts | values flow from `circuit::parts_with`; the lists assume FILTER TYPE REV 1 (`Filters::Korg35`) |
| `hi/filter.rs:61` (the D105 prototype, not the HI path) | `Build::REFERENCE_2026_11_06` with its trims | experimental only; reads the whole three sections through the adapter |
| `lm13600.rs:58` (the D107 fit) | `Build::REFERENCE_2026_11_06_REV2` with its trims, as the fit's bench | a device fit: only the LM13600 section's transistors enter; none of the new build's parts touch it |
| `hi/eg2.rs`, `hi/eg2_events.rs` | nothing fixed in `src`: both take `(panel, trims, build)` and read R169, R181, the time rheostats' tracks, C40 to C43 and the device cards from `circuit::parts_with(&[Section::Eg2], ..)` | the new build's R181 39 kΩ, R169 4.12 kΩ and the seven tracks reach the model; it was accepted (D111) on `Build::DRAWING`, whose EG2 equals 2026-11-06's |
| `hi/eg2_hybrid.rs`, `hi/eg2_logic.rs` | the same, parameterised | rejected candidates, not re-verified |
| `adapt.rs` | build-agnostic: it adapts whatever typed parts it is given | the KLM-307 cards are already in its device library |
| tests and examples | `tests/common/mod.rs` (the lab bench at 2026-11-06), `tests/hi_filter.rs`, `tests/adapt.rs`, `examples/listen_filter_hi2.rs`, `filters_drive.rs`, `lm13600_fit.rs` at 2026-11-06; every EG2 test and example at `Build::DRAWING` with `Trims::FACTORY` | no test runs the new build |
| `tests/common/mod.rs:172`, `tests/hi_filter.rs:133`, `examples/listen_filter_hi2.rs:70` | the ngspice run cache under the worktree's own `target/rt-filter-hi/test-cache` | not this task's directory; it must follow `CARGO_TARGET_DIR` |

### Pot laws: panel marks to fractions

The real-time path never converts a mark. `ms20_circuit::Panel` holds electrical fractions (`panel.rs`: "Pot
settings are electrical fractions"), and every HI model takes a `Panel`. The conversion from a dial mark through
the build's taper exists only in the lab, `ms20_lab::patches::Control::taper` and `Control::electrical_with`,
and `ms20-lab` is only a dev-dependency of `ms20` (it carries ngspice). So `Tapers::Reference20261123`'s measured
laws (`part::MeasuredLaw`, on each pot's `Kind::Pot { taper }`) never reach the real-time path: a caller setting
CUTOFF 7 would have to know the law itself.

### Two things the brief expects

- **The VCA:** no HI model of `Vca::Klm307` exists (above).
- **PWM IN:** the PW threshold (VR9 and its top) belongs to VCO 1's shapers, which are not on this branch.

## 2. What changed

| Change | Where | Effect on 2026-11-06 |
|---|---|---|
| **The circuit as a parameter.** `ms20::calibration::Calibration` (a `Build` with its `Trims`: `DRAWING`, `REFERENCE_2026_11_06`, `REFERENCE_2026_11_23`, `with_filters` for FILTER TYPE), and `calibration::DEFAULT`, the one line that picks the real-time default | `src/calibration.rs` | none: `DEFAULT` is `REFERENCE_2026_11_06` |
| `hi/rev1.rs`'s `BUILD` and `TRIMS` removed. `Rev1::on(cal, ..)`, `pairs_on(cal, ..)` and `Path::on(cal, read, host, rate, ..)` take the circuit; every older constructor is these on `DEFAULT` | `src/hi/rev1.rs` | bit-identical: a checksum of 60,000 steps of `Rev1` at 192 kHz and 60,000 host samples of HI's `Path` at three panels is `b28f43971b765625` at 6c8145b and after |
| **LP OUT's load follows the build's VCA** (`rev1::vca_input`): R123 and R121 on the early VCA, R38 and R39 on the KLM-307's | `src/hi/rev1.rs` | the same parts in the same order |
| **The VCA block only where an HI model exists** (`Rev1::vca: Option<VcaStage>`, `rev1::models_vca`). On `Vca::Klm307` the path ends at LP OUT, `Rev1::step`'s SIGNAL OUT is NaN, and `Path` refuses `Read::SignalOut` and renders `Read::LpOut`. FILTER TYPE REV 2 is refused (no HI model) | `src/hi/rev1.rs` | none |
| **Marks to fractions through the build's tapers.** `patches::Control` and `AudioLaw` moved unchanged from `ms20-lab` into `ms20_circuit::controls` (the lab re-exports them), with `Control::get` and `controls::electrical_panel`; `Calibration::panel(marks)` turns a panel of dial marks into the electrical panel every model takes, measured laws on 2026-11-23, printed letters on the drawn builds | `ms20-circuit/src/controls.rs`, `ms20-lab/src/patches.rs`, `src/calibration.rs` | the lab's conversion is the same code; no lab test changed |
| **The PWM IN normal** (`hi::pw::reference`): VCO 1's PW reference (VR9's top and its wiper, IC2.a's threshold) from the build's parts, the jack's switched normal included where the build has it | `src/hi/pw.rs` | the drawn divider |
| The lab's EG2 bench on any build (`eg2_hi::deck_on`, `run_on`); `deck` and `run_with_options` are these on the drawing, their decks unchanged | `ms20-lab/src/eg2_hi.rs` | unchanged |
| The ngspice run cache follows `CARGO_TARGET_DIR` (it wrote to the worktree's own `target/`) | `tests/common/mod.rs`, `tests/hi_filter.rs` | where the cache lives only |
| The cost benches take `MS20_CALIBRATION=2026-11-23` | `examples/filters_hi2.rs`, `examples/eg2_events_cost.rs` | unset, unchanged |

The 2026-11-06 tests now name their calibration (`OLD`); each re-verification on 2026-11-23 (`NEW`, tests named
`ref23_*`) runs the same function with the same cases and ceilings, and a ceiling changes only where a figure
exceeds it, with the reason in the test.

## 3. Each HI model against ngspice on both builds

Figures from the final runs (`docs/work/reference-2026-11-23-realtime-evidence/final-figures.log`,
`final-hi-rev1-ac-cold.log`). "4x" is the higher quality at 192 kHz, "HI" twice the rate at 96 kHz. On
2026-11-23 every filter figure is read at LP OUT; the 2026-11-06 figure is given at LP OUT too where the test
prints it, so the two compare at one node. The same electrical panels on both builds, except the resonance
test, which runs each build at its own marks.

### 3.1 The REV 1 filters (`hi::rev1`): bounded shortfall on 2026-11-23, at LP OUT only

| Figure (ceiling, 2026-11-06) | 2026-11-06 | 2026-11-23 | Verdict on 2026-11-23 |
|---|---|---|---|
| Harmonics 1 to 20 at the takes' drive, LP OUT, own samples, 4x: default, LP 7 PEAK 7, HP 3 PEAK 7 with LP 6 PEAK 7 (0.045, 0.035, 0.012 dB) | 0.0389, 0.0307, 0.0100 dB | 0.0389, 0.0304, 0.0098 dB | pass |
| The same at HI (0.17, 0.15, 0.085 dB) | 0.1652, 0.1462, 0.0791 dB | 0.1652, 0.1460, 0.0788 dB | pass |
| LP 5 PEAK 10, first harmonic, LP OUT: 4x (0.012 dB), HI (0.003 dB) | 0.0076, 0.0022 dB | 0.0026, **0.0236** dB | HI: shortfall, ceiling 0.026 dB |
| Self-oscillation, low-pass marks 2 to 6: cents, dB, 4x (0.4, 0.012) | 0.30 cent, 0.009 dB | **0.64** cent, **0.027** dB | shortfall, ceilings 0.7 cent, 0.03 dB |
| The same at HI (1.0, 0.012) | 0.92 cent, 0.009 dB | 0.91 cent, **0.027** dB | shortfall, ceiling 0.03 dB |
| Self-oscillation, low-pass mark 8, 4x and HI (8.0 and 27 cents; 0.17 and 0.24 dB) | 7.35 and 25.26 cents; 0.149 and 0.219 dB | 7.35 and 25.11 cents; 0.165 and 0.235 dB | pass |
| Self-oscillation, high-pass, every mark | as 2026-11-23 | identical to 2026-11-06 | pass |
| Cutoff sweep (EG2 0 to 8 V at LP 3 PEAK 7): window levels, LP OUT, 4x (0.05 dB) and HI (0.042 dB) | 0.0441, 0.0393 dB | **0.1152**, **0.0674** dB | shortfall, ceilings 0.125, 0.075 dB |
| The same: the difference under the window, 4x (−22 dB) and HI (−16 dB) | −23.6, −16.7 dB | −23.5, −16.8 dB | pass |
| Resonance at every CUTOFF and PEAK mark (36 a rate): features' cents, marks 0 to 8 but mark 8 PEAK 10 (0.6) | 0.38 (4x), 0.52 (HI) | 0.60, 0.60 | pass |
| The same: features' level (0.007 dB) | 0.005 dB | **0.010** dB (the low-pass at CUTOFF 0 and 2) | shortfall, low-pass ceiling 0.012 dB |
| The same: the high-pass's band near 20 kHz, marks 0 to 8 (0.18 dB 4x, 0.75 HI) | 0.161, 0.724 dB | **0.210**, **0.906** dB, at mark 8 PEAK 7 | the new mark's setting (below), ceilings 0.23, 0.95 dB |
| The same: the low-pass's band (0.7, 3.0 dB), mark 10's (0.4, 2.2 dB), mark 8 PEAK 10 (3.5, 16 cents) | 0.643, 2.862; 0.366, 2.113; 3.34, 14.30 | 0.645, 2.873; 0.292, 1.575; 3.26, 14.08 | pass |
| Small signal, stepped against linearised (1e-4) | within 3.7e-5 | within 1.4e-5 (HP OUT and LP OUT) | pass |
| HI's rate change, forced every 30 ms: difference 10 to 30 ms after (−95 dB at SIGNAL OUT) | −99.2 dB (SIGNAL OUT); −84.6 dB at LP OUT (probe) | −84.6 dB, at LP OUT | the node, not the build: ceiling −83 dB at LP OUT |
| The switch sweep through the threshold, PEAK 7, levels against ngspice (1.0 dB) | 0.95 dB (SIGNAL OUT); 1.30 at LP OUT (probe) | 1.18 dB, at LP OUT | the node: ceiling 1.25 dB at LP OUT |
| The same at PEAK 10 (35 dB, D117's recorded shortfall) | 34.40 dB | 32.58 dB | pass |
| The VCA's law (2e-4 and 1.2e-4 dB) | 2.4e-5, 9.7e-5 dB | no HI model of the KLM-307's VCA | missing model (section 5) |

Solves at their cap: none, in every run on both builds.

**The cause of the low-pass shortfall, identified** (one experiment,
`reference-2026-11-23-realtime-evidence/vca-shunt-probe.txt`). The low-pass block takes the VCA's input divider
(R38 and R39 on the KLM-307's) as a linear load and leaves out the VCA transistor at the divider's lower node,
as the early VCA's model always has (that block is solved after the low-pass). With EG2's VCA control at 5 V,
Q3 conducts and shunts that node. Holding the control at 0 V, with Q3 off, the low-pass's self-oscillation
matches ngspice on both builds:

| Low-pass at PEAK 10, 4x | VCA control 5 V: 2026-11-06 | 2026-11-23 | VCA control 0 V: 2026-11-06 | 2026-11-23 |
|---|---|---|---|---|
| CUTOFF fraction 0.2 | −0.140 cent, +0.0087 dB | −0.642 cent, +0.0240 dB | −0.001 cent, −0.0000 dB | −0.001 cent, −0.0000 dB |
| CUTOFF fraction 0.6 | +0.301 cent, +0.0090 dB | +0.289 cent, +0.0268 dB | +0.304 cent, −0.0006 dB | +0.303 cent, −0.0003 dB |

The same omission costs 0.009 dB on 2026-11-06, inside its ceiling. The KLM-307's divider loads LP OUT
harder (3.52 kΩ against 6.42 kΩ), so on 2026-11-23 the same omission is about three times larger. The block's
structure can't carry it: the transistor belongs to the VCA, which has no HI model on this build. By the brief
the block stops here, with the shortfall bounded by the ceilings above (each in its test, with this reason).
Two fixes are possible, neither in this task's scope (question 2).

**The high-pass at mark 8 isn't a build effect.** The high-pass circuit is the same on both builds. The
measured law puts 2026-11-23's mark 8 at fraction 0.80769, against 0.8. Run at 2026-11-06's fractions, the new
build's high-pass gives 0.127 dB (4x) and 0.525 dB (HI) at that point, inside the old ceilings
(`first-ref23-res-oldfractions.log`). A slightly higher resonance shows more of the trapezoidal rule's warping
near 20 kHz.

**The rate change's figures belong to the node.** LP OUT keeps more of the high-pass's oscillation above the
band than SIGNAL OUT, whose VCA stage rolls it off. The 2026-11-06 build read at LP OUT gives the same −84.6 dB
and a worse 1.30 dB (`first-old-lp-probe.log`), so the 2026-11-23 build is as good as the old one at the same
node.

### 3.2 EG2 (`hi::eg2` with `hi::eg2_events`): pass, one bounded shortfall

The same electrical panels; on 2026-11-23 the parts are R181 39 kΩ, R169 4.12 kΩ and the seven tracks. The
drawing's EG2 is 2026-11-06's (`calibration::tests::eg2_of_2026_11_06_is_the_drawings`).

| Figure (ceiling) | Drawing (= 2026-11-06) | 2026-11-23 | Verdict |
|---|---|---|---|
| Edge bench: 12 events within one sample; largest offset (1.6 µs) | 1.403 µs | 1.404 µs | pass |
| Edge bench: between events, aligned (1 mV; recorded 0.45 and 0.42 mV) | 0.388, 0.362 mV | 0.310, **0.439** mV | within 1 mV; the reverse output's recorded ceiling 0.46 mV |
| Edge bench: unaligned, reported (1.5 and 1.8 mV) | 1.34, 1.59 mV | 1.34, **2.60** mV | ceiling 2.7 mV: the faster attack track and higher sustain top steepen the slopes the 1.4 µs offsets fall on |
| Control matrix, 16 cases: largest between events (1 mV; recorded 0.65 and 0.85 mV) | 0.593, 0.773 mV | 0.583, 0.756 mV | pass |
| Control matrix: event offsets, each case's ceiling (one sample; slow crossings 40 to 320 µs) | HOLD 10 0.291 ms | HOLD 10 **0.564 ms** at 15.68 s; every other case within its ceiling | shortfall, ceiling 0.6 ms (36 parts per million of the elapsed time, inside the brief's 0.1 % for envelope times) |
| Events a note, window steps, no capped solve | within | within | pass |

### 3.3 The Reference engine (`adapt`, plugin-kit's device-level engine): pass

Operating points node by node against ngspice, with 2026-11-06's ceilings (`tests/adapt.rs`,
`ref23_operating_points_match_ngspice`): REV 1's filters with the KLM-307 VCA, 60 nodes within 4.15e-7 V
(2026-11-06: 59 nodes, 4.07e-7 V; ceiling 5e-7); REV 2's, 110 nodes within 5.26e-6 V (5.26e-6; 6e-6); EG2, 37
nodes within 2.15e-10 V (2.13e-10; 3e-10).

### 3.4 The PWM IN normal (`hi::pw`): new, pass

VCO 1's PW reference from the build's parts. On 2026-11-23, VR9's top is the jack's normal, R10 402 kΩ and R11
100 kΩ through the switched contact `PwmIn.normal`; on the drawn builds, the 300 kΩ divider. The lab's netlist
of the same parts (with IC2.a, its saw input held at 0 V) is run through ngspice's operating point at PW
fractions 0, 0.5 and 0.9 on both builds (`tests/pw_reference.rs`). The largest relative difference is
1.3e-10, against the brief's four significant digits. VR9's top is 2.7667 V on 2026-11-23 (by hand 2.7667 V)
and 3.4886 V on 2026-11-06. Dropping the normal from the network, as the VCO branch's fixed list does
(question 1), the test fails (98.9 % off).

This is the normal only. The cable that opens it and drives VR9's top is outside stage 1. The real-time PW
path that would read the reference is on `w/rt-vco-hi-2`, not here.

### 3.5 Not on this branch: the VCO cores, the pitch path and the shapers

They're on `w/rt-vco-hi-2` (section 1), so they aren't re-verified here. What the 2026-11-23 build changes
there is read from that branch, not run:
- R55 36 kΩ (VCO 2 PITCH) and C6 270 nF (portamento and the keyboard's hold) are parts its offline solves
  would read, if it reads them through `circuit::parts_with`.
- VCO 2's pulse R69 19.8 kΩ is in that branch's `["R70", "R69"]` list.
- Its VCO 1 PW reference list `["R10", "R11", "VR9", "R12"]` lacks `PwmIn.normal`. On 2026-11-23 that leaves
  R10 and R11 at `pw_normal` unconnected to VR9, so the reference would sit near 0 V. `hi::pw::PARTS` is the
  build-aware list.

## 4. Cost

Paced at 256 frames and 48 kHz, one thread, release with `debug = 1`, nice 19 under `ionice -c3`, the exclusive
timing lock (`scripts/realtime/bench_filter_hi2.sh PERIOD 2 hi` and `bench_eg2_timing.sh` with
`MS20_EG2_EXAMPLE=eg2_events_cost`), Linux workstation 05:22 to 05:26 at load 2.0 to 3.8. Raw files are in
`reference-2026-11-23-realtime-evidence/cost/`.

**HI's filter path** (`Path` at `Rate::Hi`, five 2 s runs a case; on-CPU µs a sample, the median, and the worst
block's wall time against the 1.81 ms limit). 2026-11-06 reads SIGNAL OUT through the VCA; 2026-11-23 reads LP
OUT with no VCA block:

| Case | 2026-11-06 | Worst block | 2026-11-23 | Worst block |
|---|---:|---:|---:|---:|
| Default panel | 2.40 µs | 0.67 to 0.90 ms | 2.16 µs | 0.74 to 0.83 ms |
| LP 7 PEAK 7 | 2.92 µs | 0.89 to 1.10 ms | 2.75 µs | 0.77 to 0.98 ms |
| Both CUTOFFs and PEAKs 10, drive 2 | 5.57 µs | **1.79 to 1.94 ms** | 4.40 µs | 1.41 to 1.57 ms |
| Switch sweep, PEAK 7 | 3.58 µs | 1.56 to 1.69 ms | 3.38 µs | 1.35 to 2.64 ms (wall; thread CPU at most 1.41 ms) |
| Switch sweep, PEAK 10 | 7.03 µs | **4.44 to 5.60 ms** | 6.65 µs | **4.37 to 5.38 ms** |

- **This task's changes leave the cost where it was.** 2026-11-06's default, LP 7 PEAK 7 and top settings agree
  with cost.md's 2.34, 2.94 and 5.32 µs within the run's spread.
- **2026-11-23 costs less** because it steps two blocks, not three: 384,000 solves in 2 s against 576,000.
- **The two switch sweeps are the paced bench of HI's switching path that cost.md recorded as never run.**
  PEAK 10 misses the block limit by 2.5 to 3.8 ms on both builds. That is D117's recorded band (PEAK 10, CUTOFF
  9.6 to 9.9), carried to the whole voice's bench.
- **2026-11-06's top setting reaches 1.79 to 1.94 ms**, against 1.81 ms, where cost.md gave four times 1.44 to
  1.65 ms at load 1 to 2. On 2026-11-23 the same setting stays within the limit.

**EG2** (`Envelope`, three 2.1 s runs a case; µs a sample, the median, and the worst block):

| Case | Drawing (2026-11-06) | 2026-11-23 |
|---|---|---|
| Diagnostic B | 0.205 µs; 1.43 to 1.62 ms | 0.210 µs; 1.42 to **1.91** ms |
| Minimum, middle, maximum | 0.200, 0.169, 0.168 µs; within 1.01 ms | 0.192, 0.170, 0.168 µs; within 0.94 ms |
| Fast retriggers | 0.252 µs; 0.16 ms | 0.250 µs; 0.18 ms |
| Idle | 0.091 µs | 0.091 µs |

Diagnostic B's worst block is the attack's start (D111: 83 % of the limit). Seven more runs each:
- the drawing gives 1.30 to 1.56 ms;
- 2026-11-23 gives 1.42 to 1.76 ms.

Over ten runs, one 2026-11-23 block (1.91 ms) passed the 1.81 ms whole-voice limit. Its thread CPU was 1.91 ms,
so it was work, not scheduling. 2026-11-23 takes fewer window steps (3,745 against 3,883; at most 745 in one
window against 783), so the cause isn't more steps. The spread between runs (1.42 to 1.91 ms at load 2 to 3.5)
is larger than the difference between the builds. No timed block allocated, and no solve capped.

## 5. Missing models

- **The KLM-307's VCA (`Vca::Klm307`): no HI model.** On 2026-11-23 the real-time path ends at LP OUT, and
  SIGNAL OUT is refused. Its absence also causes the low-pass shortfall in 3.1. The Reference engine models it
  (3.3).
- **FILTER TYPE REV 2 (the KLM-307's filters): no HI model,** on either reference build. `Rev1::on` refuses it.
  The Reference engine and the LM13600 section fit (D107) exist.
- **On this branch, no VCO, keyboard, PW, mixer, ring, MG, EG1 or noise HI model.** The VCO cores, pitch path and
  shapers are on `w/rt-vco-hi-2`. PINK's C2 18.7 nF has no real-time model to reach.

## 6. The proposed default

The switch is `crates/ms20/src/calibration.rs`'s one line:

```rust
pub const DEFAULT: Calibration = Calibration::REFERENCE_2026_11_06;  // -> REFERENCE_2026_11_23
```

**Both builds render.** `hi::rev1::tests::both_calibrations_render` covers it, along with every `ref23_*` test
above. The 2026-11-06 tests name their calibration, so they don't move with the default. With the line flipped
(tried, then reverted), all 29 of `ms20`'s unit tests pass.

**What the flip would do today.** The default constructors (`Path::new`, `with_quality`, `switching`,
`with_options`, and the cost benches without `MS20_CALIBRATION`) read SIGNAL OUT, and on 2026-11-23 they refuse,
because the KLM-307's VCA has no HI model. So the flip is one line, but the default voice would have no VCA.

**Proposal:** switch the default to `REFERENCE_2026_11_23` together with an HI model of the KLM-307's VCA, which
also removes 3.1's shortfall (question 2). Until then keep 2026-11-06, which is complete through SIGNAL OUT.
Option (b) is to switch now with the default path reading LP OUT, which plays the filters without the VCA's gain,
law or compression. I don't recommend it. Either way it's the owner's and the lead's decision (D100, D122).

## 7. Listening preview

Skipped: it isn't quick. This branch has no VCO, so the new build can only be rendered as the filters under the
calibration's period drive at LP OUT. The hardware takes are whole voices at the main output, through the VCA.
Setting these beside each other honestly needs the VCA model or the VCO branch, plus the page's publishing and
its check from another local-network machine. There is no new listening-page link.

## 8. Questions for the owner or the lead

1. **The VCO branch.** `w/rt-vco-hi-2` (7a6171f, paused for the owner's choice of track) isn't in `w/realtime`, so
   its cores, pitch path and shapers weren't re-verified on 2026-11-23. When it merges, its PW reference list
   must take `PwmIn.normal`, or call `hi::pw::reference` (3.4, 3.5); its R55, C6 and R69 reads need checking
   too. Options: (a) merge it into this line and re-verify it as a follow-up task; (b) leave it paused.
   Recommendation: (a), when the owner picks its track.
2. **The KLM-307's VCA at HI.** It is the default build's VCA, and its transistor's shunt on LP OUT is 3.1's
   shortfall. Options:
   - (a) an HI model of the KLM-307's VCA (Q3 and Q4, C8 into IC-5's virtual ground), with the low-pass and the
     VCA solved together at the divider's node;
   - (b) a linear stand-in for the transistor's small-signal conductance at that node, at its operating point,
     in the low-pass block: it would recover most of the level error, not the VCA's output;
   - (c) record the shortfall and wait.

   Recommendation: (a), which is also the condition of the default switch (section 6).
3. **The default.** Switch with the KLM-307's VCA at HI (recommended), or now with LP OUT (section 6).
4. **The lab tests' run caches.** `ms20-lab`'s tests cache ngspice results under the worktree's own `target/`
   (`aux-runs`, `filter-runs`, `pitch-runs`, `power-runs`, `patch-runs`) unless `MS20_*_CACHE` is set. Every
   cache hit rewrites that entry's `complete` marker. My full run rewrote 61 markers there, with identical
   content (no new entries or directories), in a `target/` that isn't this task's. Options: (a) a worker sets
   every `MS20_*_CACHE` to its own directory, at the price of a cold run; (b) `power::run_cached` writes
   `complete` only after a fresh simulation. Recommendation: (b); it also narrows the race in item 5.
5. **`power::run_cached` isn't safe for two simulations of one deck at once.** Both write the same entry, and one
   reads a half-written plot. The four-times and HI resonance tests hit it twice from a cold cache. I serialised
   that test's AC runs (536e02a). A per-entry lock in `run_cached` would fix it for every caller. Recommendation:
   do that, in the lab.

## 9. Checks, commits, machines and scratch

All in debug on the Linux workstation, at nice 19 under `ionice -c3`, with `CARGO_BUILD_JOBS=4`, offline, in the task's own
`CARGO_TARGET_DIR` (`~/.cache/ms20-rt23/target`), on the code of 536e02a (the report commit after it changes
only documents):

- `cargo fmt --all -- --check`: passes.
- `cargo clippy --workspace --all-targets -- -D warnings`: passes.
- `REQUIRE_NGSPICE=1 cargo test -p ms20 --no-fail-fast` (06:01 to 06:06, load 1.9 to 8.6): 79 passed, 0 failed,
  0 ignored (`final-ms20.log`).
- `REQUIRE_NGSPICE=1 cargo test -p ms20 -p ms20-circuit -p ms20-lab --no-fail-fast`, on 7c0bec8 (05:28 to 05:46,
  load 2 to 4.5; `final-full-tests.log`): 294 passed, 1 failed, 1 ignored.
  - `ms20-lab` and `ms20-circuit` (whose code didn't change after 7c0bec8): 216 passed, 1 ignored (the existing
    slow `factory_adjustments_are_rederived_and_match_stored_trims`). `ms20-circuit` has no tests of its own; its
    new `controls` module is exercised through the lab's tests and `ms20`'s.
  - The one failure was `ms20`'s `resonance_at_every_cutoff_and_peak_mark_matches_ngspice`, the cache race of
    question 5. It is fixed in 536e02a; `hi_rev1_ac` then passed 10 of 10 from a cold cache
    (`final-hi-rev1-ac-cold.log`), and the whole `ms20` run above passed.
- **The load guard:** no test failed on it in any run.
- **Every new check was seen failing with its feature broken:**
  - with LP OUT's VCA load removed, `the_low_pass_is_loaded_by_the_builds_vca` fails (−0.00 cents);
  - with `Rev1::on` ignoring its calibration, `both_calibrations_render` fails;
  - with `Calibration::panel` reading the drawing's tapers, `marks_reach_each_builds_tapers` fails;
  - with `PwmIn.normal` dropped from the PW network, `pw_reference_matches_ngspice_on_both_calibrations` fails
    (98.9 % off);
  - the `ref23_*` ngspice tests first ran against 2026-11-06's ceilings and failed where section 3 records a
    shortfall (`first-*.log`);
  - the cache race fix: two failures from a cold cache before it, none after.

Commits on `w/reference-2026-11-23-build`:
- de14bd1: the survey;
- f16556d: the calibration as a parameter, LP OUT's load, the optional VCA block, `Control` moved, the tests
  parameterised;
- 5f6254e: `hi::pw`, the lab's EG2 bench on any build, the 2026-11-23 ceilings, the cost benches'
  `MS20_CALIBRATION`, the first-run evidence;
- 7c0bec8: the Reference engine on 2026-11-23, the unit tests pinned to 2026-11-06, the cost evidence;
- 536e02a: the AC runs serialised;
- the report commit, with the final logs in `docs/work/reference-2026-11-23-realtime-evidence/` (its README
  lists the files).

Machines: Linux workstation only (ngspice 47 through plugin-kit-spice's slots; the timing runs under the exclusive
`~/.cache/daw-timing.lock`). The Mac only edited files and drove ssh. No process was killed. No audio device was
opened. Nothing was downloaded, pushed or merged.

Scratch, deleted at the end after the evidence was copied:
- the task's target and logs, `~/.cache/ms20-rt23` (5.7 GB);
- the EG2 tests' work directories `/tmp/eg2-events-<pid>` of this task's five runs.

/home had 48 GB free at the start and 43 GB before the deletion. The worktree's own `target/` was only read as
the lab's run cache, apart from the 61 `complete` markers rewritten with identical content (question 4).
