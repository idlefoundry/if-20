# Rejected reset precursor, 2026-11-08

The implementation is commit `222a82b` on `w/rt-vco-hi`, based on `23c1133` of
`origin/w/realtime`. This is stop-rule evidence, not a completed keyboard/VCO model.
All files and measurements here were made on the Linux workstation. No other machine simulated.

`rejection-check.txt` is the named debug rejection test with ngspice required. It
contains the reference's frequency statistic and the final source's three failed
stepping cases. `coarse-first-failure.txt`, `fixed-fine-before-limiting.txt`,
`fixed-fine-with-limiting.txt` and `windowed-first-failure.txt` retain the four
development attempts. The fourth exceeded the three-experiment stop limit. Their
source was in progress towards `222a82b`; they are not claimed to be builds of
another committed revision.

The raw ngspice subtotal is cached on the Linux workstation at
`~/.cache/ms20-rt-vco-hi/reset/`. `supplied_current_reset_is_rejected_at_its_cap`
regenerates it from the transcription through the lab's normal runner. It uses
`MS20_RESET_CACHE` when set. The cache is keyed by deck, analyses, simulator and
machine as `power::run_cached` defines it. No reference netlist was changed.

Reproduce the rejection with `REQUIRE_NGSPICE=1 cargo test --offline -p ms20
--test vco_reset -- --nocapture`. Run `scripts/realtime/bench_vco_reset.sh` for
the release harness; failure during warm-up does not produce a cost result. The
exclusive lock, shared machine priorities and own target directory remain required.

`release-build.txt` retains the successful release compilation only. The worker
terminated its own queued `flock` process, PID 2421035, after reading its command line
separately. It had not acquired the lock or launched the binary. The script exited
143; no timing or release rejection result is claimed.

`workspace-check.txt` is the required debug workspace run (exit 101): 225 passed,
two refusals at the load-24 gates, one existing ignored test. `load-gate-recheck.txt`
is the subsequent exact rerun of those two tests after load fell, both passing
(exit 0). `clippy.txt` is the passing workspace/all-targets `-D warnings` check.
The fmt check passed before the workspace tests started. These were at nice 19,
idle I/O priority and four build jobs, with ngspice required and the worker's own
target and scratch directories. The two tests' gates were not bypassed.

No new audio or listening comparison was produced or verified. The project's
configured private listening URL is https://[local-host]:8443/.
