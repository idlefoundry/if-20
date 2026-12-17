# The calibrated voice's convergence study

Every run is made on the Linux workstation, at nice 19 under idle I/O priority, through the pinned
plugin-kit-spice runner and its four shared slots and shared timing lock. The runner's
own log is `runner.log`, the final study record is `study.json`, and each case and rung
has its own directory. Each run requests 300 ms under a 1,200 CPU-second limit.
Native rawfiles remain local and ignored; all text evidence is committed.

The corrected factory fixture and measured-node tests are in commit `4383121`. The source parts,
device cards, factory trims, ideal rails and D28 timing are unchanged. `settings.json`
records the exact machine, simulator, setup, solver and source commit, the child CPU
and exit status, ngspice's statistics, rejected fraction and operating-point outcome.
`evaluation.json` records the D28 guards, the hold capacitor at 20 ms and the measures.
A collapse retains its exact diagnostic and available partial coverage separately.

Build with `CARGO_TARGET_DIR="$PWD/target/convergence-2" CARGO_BUILD_JOBS=4 ionice -c3
cargo build --offline -p ms20-lab --bin ms20-lab`, then run `ionice -c3
target/convergence-2/debug/ms20-lab convergence <absolute-output-directory>`.
Existing outputs are reused only if their complete deck and provenance match.
The same command reanalyses the retained plots without rerunning matching simulations.
`python3 docs/work/convergence-2-study/summarise.py` regenerates the current tables
and preserves the first study from commit `1db0644` as their history section.

The seven rungs cover the four requested cases. L3e (reltol 1e-4, trtol 1, maximum
step 0.25 us) is the baseline, never a selectable self-comparison. L5 (reltol 1e-5,
maximum step 0.5 us) is informational. A collapse is a result, and the planned grid
continues. No unplanned remedy or extra diagnostic follows a miss.

The complete factory 7-4 panel comes from `calibrate::panel(Procedure::LowPass)`.
Its filter period requires the calibration detector's twenty steady native cycles
at `lp_out`. A spectral peak in a drifting DC trace is not accepted as oscillation.
Both solver selections are unset because every selectable rung has a known guard
or collapse failure; `note` and `note-preview` refuse an unproved default.

Six earlier fixture attempts are retained separately in `excluded-open-high-pass/`
and `excluded-default-panel/`. Four completed or collapsed and two were deliberately
cancelled by verified exact PID. Their cost is excluded from the requested grid.
No excluded measure is used in selection. The other three cases' identical decks
are reused, with original evaluations retained separately from final reanalysis.

`workspace-tests-initial.log` is the interrupted initial check, which passed all
31 device tests. `workspace-tests-before-native-guard.log` is the complete check
before the final cycle guard and note defaults. `workspace-tests.log` is the final
required check on commit `4383121`: 120 pass, zero fail, and the existing slow factory
re-derivation is ignored. No test skips for a missing ngspice tool. `fmt.log` and
`clippy.log` retain the final formatting and Clippy results. See `checks.md`.

On 2026-10-07, the launcher alone waited from about 18:26 to 18:30 UTC while
the Linux workstation's one-minute load exceeded 24. The active simulator continued without a
pause. The launcher resumed at load 18.38; every comparison stays on the Linux workstation.

The final study is `no-choice`: 28 runs, 17 complete and 11 collapse, with
5896.836 child CPU seconds. Every run finishes below its 1200 CPU-second bound.
Rejected fractions span 6.399480 to 25.967111 percent and match the retained counters.
The L3e baseline collapses in plain, single-VCO and bright, so their comparisons
are unavailable. L3q self-oscillating passes alone; no setting qualifies across
all four cases and no half-step proof or preview speed-up is claimed.
