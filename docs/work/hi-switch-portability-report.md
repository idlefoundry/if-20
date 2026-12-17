# HI rate-switch portability investigation

The unmodified sweep at 951bf724a1cea7ce3c35cb784316dc7bbce976ba reproduces the Mac CI
failure on an M4 Pro. A single arithmetic path makes the waveform repeatable across the x86-64 laptop
(x86-64 Linux) and Mac (ARM64), but it fails the existing PEAK 10 guards on both. The
`1e-12` V Newton run still exceeds the second-difference ceiling. Production and test
code were restored under the stop rule.

## First differences

Both hosts ran Rust 1.97.1 and LLVM 22.1.6. The PEAK 10 input fixture and the DC operating
point matched bit for bit.

1. During prewarp, the first recorded difference was the frequency grid's
   `1000.0.powf(f64::from_bits(0x3fe0bf258bf258bf))`. Linux returned
   `0x404293a6a3823610`, Mac returned `0x404293a6a382360f`, and Rust `libm::pow`
   returned `0x404293a6a3823610` on both. Platform `hypot`, `log10`, trigonometric
   functions and the device anchor refill's `exp` also differed for identical inputs.
   At model rest, the low-pass prewarp companion factor differed by two ULPs.
2. Inside the first high-pass solve at rest, the fourth call to the target-gated
   multiply-add, in `dot8`, used identical operands
   `0xc0a4d776ef18259a`, `0x3eea7ace5249e66d`, and `0xbf78a68ee1170cc7`.
   Linux's separate multiply and add gave `0xbfa453de547bf1c1`. Mac's fused multiply-add
   gave `0xbfa453de547bf1c0`. The Mac release executable contains `fmadd` in
   `step_hp_korg35`. Compiling a two-function probe with
   `rustc -O --crate-type=lib --emit=asm -C llvm-args=-fp-contract=off` still emits
   `fmadd` for `mul_add` on Mac and emits separate instructions for `a * b + c`.
3. With the original math, host sample 0 of the switching path (before the harness trims
   latency) already differs. Identical drive `0x3fdef13ff4c8d07a` yielded
   `0x3ec1a2d32b2d8002` on Linux and `0x3ec1a2d32e590002` on Mac, with 11 accumulated
   Newton iterations on both. With separate multiply and add on both hosts and their
   platform transcendentals, the first differing sample is 11. The two output words are
   `0x3ec1a2e41d892ca0` and `0x3ec1a2e41d89287b`, respectively, on identical input
   `0xbfdb09eb29e3c80d`. Iteration counts still agree at 171. They first differ at host
   sample 166, at 3321 on Linux and 3320 on Mac.

The rate switches occur at the same sample indices on both hosts. The rounding
differences precede changes in iteration count and are amplified by the PEAK 10
self-oscillation.

## Guard results

The second-difference ratio is the peak in the 1 ms after the return to 2x divided by
the peak in the preceding 10 ms. It must be below 11.0. The amplitude guard is 0.19 V.

| Arithmetic | Host | Return-to-2x ratio | Peak amplitude | Sweep |
|---|---|---:|---:|---|
| Baseline | x86-64 | 10.053622 | 0.1825 V | Pass |
| Baseline | Mac | 16.675402 | 0.1797 V | Fail |
| Separate multiply and add, platform transcendentals | Mac | 12.802058 | 0.1834 V | Fail |
| Separate multiply and add, Rust libm throughout Rev1 | Both | 16.620099 | 0.1995 V | Fail |

With the last variant, all 144,000 PEAK 10 records (48,000 samples per path, across
switching HI and HI held at 2x and 4x) matched. Each record includes the input bits,
output bits and cumulative Newton iterations. The SHA-256 of the newline-delimited
records on both hosts was
`991dbe06e4709b3bc21e6749b26704488e1d3b4e442e642353e80b7cad82d372`.

The tolerance study used that same arithmetic and `Rev1::set_tolerance` on each path.
All runs converged within the 40-iteration cap.

| Newton tolerance | Return-to-2x ratio on both hosts | Peak amplitude | Most iterations in any solve | Sweep |
|---|---:|---:|---:|---|
| 1e-5 V | 16.620099 | 0.1995 V | 16 | Fail |
| 1e-8 V | 16.619867 | 0.1995 V | 17 | Fail |
| 1e-10 V | 9.054395 | 0.1838 V | 17 | Pass |
| 1e-12 V | 16.620116 | 0.1797 V | 18 | Fail |

At the tightest tolerance, the peak second difference after the return to 2x still exceeds
the guard. The 1e-10 V run selects a different trajectory. These results rule out a
Newton iteration cap and show that tighter convergence alone does not resolve the guard
failure.

## Reproduction

Run `cargo test --release -p ms20 --test hi_switch` with Rust 1.97.1. On Mac the baseline
used `NGSPICE=/opt/homebrew/bin/ngspice REQUIRE_NGSPICE=1` and failed one of six tests.
On the x86-64 laptop the sweep was also recorded separately, with
`cargo test --release -p ms20 --test hi_switch hi_rate_follows_the_high_pass_pair_through_a_sweep -- --exact --nocapture`
(equivalently, invoking the compiled baseline test binary with those harness arguments).
It passed.

The temporary probes selected fused or separate arithmetic inside the existing helper, and
the platform or Rust libm implementation at each Rev1 transcendental. Both hosts used
the same probes and test fixture. The sweep ran on its original three paths. The probe
selected PEAK 10 for tracing and emitted the hexadecimal input and output words and the
iteration totals. The tolerance study kept the convergence and waveform assertions in
place. The local scripts and raw logs are in the x86-64 scratch directory
`~/scratch/if20-lane-hiswitch-artifacts`.

On the x86-64 laptop, `cargo fmt --all -- --check` and
`cargo clippy --workspace --all-targets -- -D warnings` passed on the restored tree.
The baseline package run
`cargo test --offline --release -p ms20 --no-fail-fast -- --nocapture`
was stopped during `eg2_events` after the PEAK 10 experiment met the stop rule.
The 73 library tests and the `adapt`, `eg1`, and `eg2_boundary` binaries had passed.

## Phase sweep and output handoff

The follow-up used the original platform arithmetic and solver tolerances on each host.
The automatic switches occurred at host input samples 6880 and 41408 at 48 kHz. In
each forced sweep one switch moved 0 to 23 host samples later while the other stayed
at its automatic sample. The drive, controls, two held paths, and latency compensation
were identical. The upswitch showed a repeating three-sample pattern, with slow
variation from the changing control and drive. The 4× oscillation near the downswitch
had a four-solver-step period on Mac, about one host sample. The host-grid offsets
thus probe changes in its trajectory as well as phase. A separate finer sweep used
both legal 2× grid positions within each host sample.

In the x86-64 host-grid sweep the old downswitch ratio reached 11.018 at offset 3.
The tested offsets did not produce a ratio of 16 on the x86-64 laptop with native math. The
earlier single-arithmetic experiment did reach 16.620 on the x86-64 laptop. On Mac the host-grid
downswitch ranged from 11.082 to 16.675. Phase and rounding affect the size, and the
original x86-64 pass was specific to its trajectory and switch instant.

The old downswitch changed directly from the inner 4× decimator to the delayed ring.
That ring still held the on-grid half of the 4× waveform. It bypassed the inner
anti-alias filter for the history it owed and then exposed the first new 2× steps.
Continuing the inner decimator with midpoint-interpolated 2× samples removed the
splice, but the first 2× steps still carried a broadband transient as the high-pass
re-locked. On Mac the history-only prototype reached 16.060. Its largest second
difference was 117.8 mV at host sample 34 after the switch, while samples 0 through 15
stayed below 0.05 mV. Smoothing the first incoming samples, before decimation,
reduced that late peak. Applying the extra smoothing to all returns caused both
low-pass PEAK 7 no-step checks to fail, so it is applied only when the outgoing
high-pass is strongly limiting above the host's Nyquist frequency.

The final change keeps the working inner FIR history and feeds it interpolated
half-steps from the new 2× solve. When the outgoing high-pass diode voltage was
swinging at least 0.5 V peak to peak with a recent oscillation at or above the host's
Nyquist frequency, a nine-tap binomial FIR smooths the incoming samples during the
handoff. Observed diode spans on Mac were about 0.64 V at PEAK 10 and 0.002 V at
PEAK 7 in the sweep. After 43 twice-rate samples have replaced the inner decimator
history, the output fades to the normally delayed ring over the next 21. At 48 kHz
the whole inner handoff lasts about 0.67 ms. There are no additional solves or
allocations. The mean shift and its longer thump remain measurable. The original
0.19 V ceiling for the automatic sweep and 11.0 ratio ceiling are still enforced,
and the latter also covers all 48 scheduled offsets. The forced upswitch sometimes
selects a different eventual 2× re-lock and raises the full-sweep peak above 0.19 V
on both versions, as shown below. The forced check measures each moved edge.

The x86-64 tables give the maximum absolute second difference Δ² in the preceding
10 ms and following 1 ms for each held path, in that order. HI's ratio divides its
post-switch Δ² peak by its pre-switch peak. HI peak voltage is from the first
switch through 50 ms after the second. Arrows compare the original and final
implementations. The held-path values are the same with both implementations.

### 2× → 4× at PEAK 10

| Offset (host samples) | HI ratio before → after | HI peak before → after (V) | Held 2× Δ² before / after (mV) | Held 4× Δ² before / after (mV) |
|---:|---:|---:|---:|---:|
| 0 | 4.070 → 4.070 | 0.1825 → 0.1795 | 18.223 / 7.758 | 57.870 / 5.393 |
| 1 | 2.387 → 2.387 | 0.1838 → 0.1793 | 18.223 / 7.758 | 57.870 / 5.393 |
| 2 | 3.656 → 3.656 | 0.2010 → 0.2010 | 18.223 / 7.758 | 57.870 / 5.393 |
| 3 | 4.076 → 4.076 | 0.1838 → 0.1790 | 18.223 / 7.758 | 57.870 / 5.393 |
| 4 | 2.388 → 2.388 | 0.1825 → 0.1795 | 18.223 / 7.758 | 57.870 / 5.393 |
| 5 | 3.664 → 3.664 | 0.2013 → 0.2013 | 18.223 / 7.758 | 57.870 / 5.393 |
| 6 | 4.077 → 4.077 | 0.1825 → 0.1795 | 18.223 / 7.758 | 57.870 / 5.393 |
| 7 | 2.388 → 2.388 | 0.1834 → 0.1795 | 18.223 / 7.758 | 57.870 / 5.393 |
| 8 | 3.669 → 3.669 | 0.2014 → 0.2014 | 18.223 / 7.758 | 57.870 / 5.393 |
| 9 | 4.077 → 4.077 | 0.1834 → 0.1795 | 18.223 / 7.758 | 57.870 / 5.393 |
| 10 | 2.389 → 2.389 | 0.1834 → 0.1795 | 18.223 / 7.758 | 57.870 / 5.393 |
| 11 | 3.673 → 3.673 | 0.2015 → 0.2015 | 18.223 / 7.758 | 57.870 / 5.393 |
| 12 | 4.078 → 4.078 | 0.1834 → 0.1795 | 18.223 / 7.758 | 57.870 / 5.393 |
| 13 | 2.389 → 2.389 | 0.1834 → 0.1795 | 18.223 / 7.758 | 57.870 / 5.393 |
| 14 | 3.679 → 3.679 | 0.2015 → 0.2015 | 18.223 / 7.758 | 57.870 / 5.393 |
| 15 | 4.079 → 4.079 | 0.1834 → 0.1795 | 18.223 / 7.758 | 57.870 / 5.393 |
| 16 | 2.390 → 2.390 | 0.1797 → 0.1795 | 18.223 / 7.758 | 57.870 / 5.393 |
| 17 | 3.769 → 3.769 | 0.2021 → 0.2021 | 18.223 / 7.758 | 57.870 / 5.393 |
| 18 | 4.088 → 4.088 | 0.1825 → 0.1795 | 18.223 / 7.758 | 57.870 / 5.393 |
| 19 | 2.397 → 2.397 | 0.1838 → 0.1796 | 18.223 / 7.758 | 57.870 / 2.467 |
| 20 | 3.824 → 3.824 | 0.1954 → 0.1954 | 18.223 / 3.638 | 57.870 / 1.673 |
| 21 | 4.082 → 4.082 | 0.1834 → 0.1795 | 18.223 / 3.638 | 57.870 / 0.610 |
| 22 | 2.396 → 2.396 | 0.1834 → 0.1797 | 18.223 / 3.638 | 57.870 / 0.610 |
| 23 | 3.728 → 3.728 | 0.1962 → 0.1962 | 18.223 / 0.886 | 57.870 / 0.297 |

### 4× → 2× at PEAK 10

| Offset (host samples) | HI ratio before → after | HI peak before → after (V) | Held 2× Δ² before / after (mV) | Held 4× Δ² before / after (mV) |
|---:|---:|---:|---:|---:|
| 0 | 10.054 → 5.182 | 0.1825 → 0.1795 | 11.218 / 13.762 | 7.130 / 7.355 |
| 1 | 10.200 → 5.274 | 0.1818 → 0.1779 | 11.218 / 13.762 | 7.130 / 7.355 |
| 2 | 9.812 → 5.316 | 0.1793 → 0.1779 | 11.218 / 13.762 | 7.130 / 7.355 |
| 3 | 11.018 → 5.501 | 0.1807 → 0.1779 | 11.218 / 13.762 | 7.130 / 7.355 |
| 4 | 9.202 → 4.733 | 0.1800 → 0.1779 | 11.218 / 13.762 | 7.130 / 7.355 |
| 5 | 9.793 → 4.853 | 0.1800 → 0.1779 | 11.218 / 13.762 | 7.130 / 7.355 |
| 6 | 10.292 → 5.367 | 0.1797 → 0.1779 | 11.218 / 13.762 | 7.130 / 7.355 |
| 7 | 10.031 → 5.332 | 0.1798 → 0.1779 | 11.218 / 13.762 | 7.130 / 7.355 |
| 8 | 10.138 → 5.314 | 0.1797 → 0.1779 | 11.218 / 13.762 | 7.130 / 7.355 |
| 9 | 10.002 → 5.212 | 0.1797 → 0.1779 | 11.218 / 13.762 | 7.130 / 7.355 |
| 10 | 10.108 → 5.245 | 0.1797 → 0.1779 | 11.218 / 13.762 | 7.130 / 7.355 |
| 11 | 10.021 → 5.196 | 0.1797 → 0.1779 | 11.218 / 13.762 | 7.130 / 7.355 |
| 12 | 10.096 → 5.229 | 0.1796 → 0.1779 | 11.218 / 13.762 | 7.130 / 7.355 |
| 13 | 10.037 → 5.197 | 0.1796 → 0.1779 | 11.218 / 13.762 | 7.130 / 7.355 |
| 14 | 10.086 → 5.221 | 0.1795 → 0.1779 | 11.218 / 13.762 | 7.130 / 7.355 |
| 15 | 10.048 → 5.200 | 0.1796 → 0.1779 | 11.218 / 13.762 | 7.130 / 7.355 |
| 16 | 10.084 → 5.215 | 0.1795 → 0.1779 | 11.218 / 13.762 | 7.130 / 7.355 |
| 17 | 10.039 → 5.198 | 0.1795 → 0.1779 | 11.218 / 13.762 | 7.130 / 7.355 |
| 18 | 10.061 → 5.208 | 0.1795 → 0.1779 | 11.218 / 13.762 | 7.130 / 7.355 |
| 19 | 10.044 → 5.202 | 0.1795 → 0.1779 | 11.218 / 13.762 | 7.130 / 7.355 |
| 20 | 10.052 → 5.205 | 0.1795 → 0.1779 | 11.218 / 13.762 | 7.130 / 7.355 |
| 21 | 10.044 → 5.201 | 0.1795 → 0.1779 | 11.218 / 13.762 | 7.130 / 7.355 |
| 22 | 10.048 → 5.203 | 0.1795 → 0.1779 | 11.218 / 13.762 | 7.130 / 7.355 |
| 23 | 10.044 → 5.201 | 0.1795 → 0.1779 | 11.218 / 13.762 | 7.130 / 7.355 |

### Half-sample timing

The temporary probe used 24 offsets in consecutive twice-rate steps (0 to 11.5 host
samples). To select the second half of a host sample it requested the switch at the
start of that sample and set the existing rate hold to two twice-rate steps. The
switch remained on the twice-rate grid. The peak original x86-64 downswitch ratio
was 12.618 at offset 0.5, with 90.027 mV maximum second difference and a 0.1799 V
full-sweep peak. The held 2× peaks there were 11.218 / 13.762 mV and the held 4×
peaks were 7.130 / 7.355 mV. The fix lowered that ratio to 10.526. The fixed Mac
half-sample sweep peaked at 10.357 on the downswitch and 4.077 on the upswitch.
These timing probes did not change production scheduling.

## Verification of the handoff

Both builds used Rust 1.97.1 and ngspice 47. The standalone release
`cargo test --release -p ms20 --test hi_switch` passed all six tests on the x86-64 laptop
and on M4 Pro with `REQUIRE_NGSPICE=1`.

| Metric | Linux x86-64 | Mac ARM64 |
|---|---:|---:|
| Automatic PEAK 10 ratio at 2× → 4× | 4.070 | 4.069 |
| Automatic PEAK 10 ratio at 4× → 2× | 5.182 | 10.357 |
| Automatic PEAK 10 peak output | 0.179470 V | 0.177931 V |
| Largest forced PEAK 10 upswitch ratio on the host grid | 4.088 | 4.088 |
| Largest forced PEAK 10 downswitch ratio on the host grid | 5.501 | 10.357 |
| Automatic PEAK 7 difference from the held path, 10 to 30 ms after the switch | −74.9 dB | −74.9 dB |
| Automatic PEAK 7 downswitch ratio, HI / held 2× | 0.441 / 0.555 | 0.441 / 0.555 |
| Forced low-pass PEAK 7 difference, 2026-11-06 | −99.2 dB | −99.2 dB |
| Forced low-pass PEAK 7 difference, 2026-11-23 | −91.3 dB | −91.3 dB |
| ngspice window-level error at PEAK 7 / 10, 2026-11-06 | 0.95 / 34.40 dB | 0.95 / 34.40 dB |
| ngspice window-level error at PEAK 7 / 10, 2026-11-23 | 1.00 / 36.32 dB | 1.00 / 36.31 dB |

On the x86-64 laptop, the full release package run (`cargo test --release -p ms20` with
`--no-fail-fast -- --nocapture`) finished with 250 passed, 0 failed, and 0 ignored.
The debug `hi_switch` run passed all six tests. Formatting and workspace Clippy
also passed with `cargo fmt --all -- --check` and
`cargo clippy --workspace --all-targets -- -D warnings`.
