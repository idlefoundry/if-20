# HI rate-switch portability investigation

The unmodified sweep at 951bf724a1cea7ce3c35cb784316dc7bbce976ba reproduces the Mac CI
failure on an M4 Pro. A single arithmetic path makes the waveform repeatable across Legion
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
| Baseline | Legion | 10.053622 | 0.1825 V | Pass |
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
On Legion the sweep was also recorded separately, with
`cargo test --release -p ms20 --test hi_switch hi_rate_follows_the_high_pass_pair_through_a_sweep -- --exact --nocapture`
(equivalently, invoking the compiled baseline test binary with those harness arguments).
It passed.

The temporary probes selected fused or separate arithmetic inside the existing helper, and
the platform or Rust libm implementation at each Rev1 transcendental. Both hosts used
the same probes and test fixture. The sweep ran on its original three paths. The probe
selected PEAK 10 for tracing and emitted the hexadecimal input and output words and the
iteration totals. The tolerance study kept the convergence and waveform assertions in
place. The local scripts and raw logs are in the Legion scratch directory
`~/.t3/scratch/if20-lane-hiswitch-artifacts`.

On Legion, `cargo fmt --all -- --check` and
`cargo clippy --workspace --all-targets -- -D warnings` passed on the restored tree.
The baseline package run
`cargo test --offline --release -p ms20 --no-fail-fast -- --nocapture`
was stopped during `eg2_events` after the PEAK 10 experiment met the stop rule.
The 73 library tests and the `adapt`, `eg1`, and `eg2_boundary` binaries had passed.
