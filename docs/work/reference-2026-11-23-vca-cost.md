# Task: one optimisation pass on the joined low-pass and KLM-307 VCA (worker brief)

Branch `w/reference-2026-11-23-build`, worktree `~/Code/ms20-circuit-w-reference-2026-11-23-build` on the Linux workstation, from
the commit that adds this brief (after `2ba7b67`, the VCA task's report). The lead merges; you never push or merge.

## The owner's answer (2026-11-24)

The VCA task (`docs/work/reference-2026-11-23-vca.md`, report `docs/work/reference-2026-11-23-vca-report.md`) joined
the KLM-307 VCA to the REV 1 low-pass at full fidelity, but the joined path costs 2.87 µs a 48 kHz sample at the
default panel and 3.68 µs at LP 7 PEAK 7 (19 to 21 % above the old path; the filters-and-VCA slice of D113 is 1.85 to
2.37 µs), and the worst 256-frame block at LP 7 PEAK 7 is 2.10 to 2.19 ms against 1.81 ms. Asked between one
optimisation pass, raising the slice, or a cheaper VCA, the owner chose **(a) one bounded optimisation pass on the
joined solve, aiming at the old path's cost with every fidelity figure unchanged; (b), raising the slice, is the
fallback if the pass can't get there.**

## The lead's decisions on the VCA report's other questions

- Question 2: the four HI figures above the old ceilings (LP 5 PEAK 10 first harmonic 0.0161 dB, the sweep's first
  window 0.0816 dB, rate change at SIGNAL OUT −91.3 dB, switch sweep at PEAK 10 36.3 dB) are accepted as recorded,
  with their measured causes. Don't loosen them further.
- Question 3: fix the low-pass pole-pair prediction (`pairs_on`, `predicted_pairs`) so it includes Q3's load, in
  this pass, with a test that fails without the fix. HI's rate decision must render bit-identically if it only reads
  the high-pass pair, as the report says; prove that.

## In scope

1. **Profile first**: where the joined step's time goes (the reduction's size, the Newton's linear solves, the
   device evaluations, the per-capacitor companion factors), measured, before changing anything.
2. **Optimise** the joined step without changing what it computes beyond rounding: e.g. exploit the VCA's coupling
   structure (Q3 and Q4 couple to the low-pass only through LP OUT and the VCA's own nodes, so a bordered or
   Schur-complement solve may beat the full dense one), reuse factorisations while the devices stay near, hoist
   work out of the per-sample loop, avoid recomputing panel-dependent terms. Each change measured on its own.
3. **Fidelity unchanged**: every figure in the VCA report's tables and every ceiling in the tests must still pass,
   with no ceiling loosened; renders compared before and after (the largest sample difference reported; say whether
   bit-identical). `REFERENCE_2026_11_06` stays bit-identical (`examples/rev1_checksum.rs`, `1f0123f56fe052db`).
4. **Cost**, paced under the exclusive timing lock with `uptime` before and after, HI at 48 kHz, 256 and 128 frames,
   the default panel and LP 7 PEAK 7 and both PEAKs at 10, the old path timed in the same session: the target is the
   old path's cost (2.41 µs default, 3.04 µs LP 7 PEAK 7 in the VCA report's session) and the worst block within
   1.81 ms. If the pass ends above that, report the measured figures for the fallback (the slice the owner would
   accept) and stop; don't start a second pass.

## Out of scope

- A cheaper or approximate VCA, a lower rate, or anything that changes fidelity: not chosen.
- REV 2's HI filters, EG1, the MG, noise, mixer, ring modulator, the voice, the plug-in.
- `docs/decisions.md`, `docs/work/STATUS.md`, the listening page, pushing and merging.
- Other lanes run on the Linux workstation in their own worktrees (`w/rt-voice-eg1-mg`, `w/rt-voice-audio`); don't touch them.

## Limits, checks, stopping, delivery

the shared-machine rules and the real-time brief's rules are binding.

- nice 19 under `ionice -c3`, `CARGO_BUILD_JOBS=4`, your own small `CARGO_TARGET_DIR`, deleted at the end; the
  worktree's `target/` isn't yours.
- ngspice only through the slots. Timing under the timing lock (other lanes time too: wait for it, don't break it).
  Kill only your own PIDs, by exact PID after reading the command line. Open no audio device, never spin at
  real-time priority.
- Never search `~/Code` broadly; never read, list or search `~/Code/DAW-v2`, `~/Code/daw-scratch` or
  `~/Code/daw-corpus-*`.
- SSH can drop: run anything longer than a few minutes detached with `nohup` and a log. Commit early and often.
  Don't leave wait loops running when you finish.
- Checks: `cargo fmt --all -- --check`, clippy `-D warnings`, and `REQUIRE_NGSPICE=1 cargo test` in debug for `ms20`,
  `ms20-circuit` and `ms20-lab`. Report which tests failed only on the load guard or the known `run_cached` cache race
  (rerun warm to confirm).
- Every new check must be seen failing with its feature broken.
- Stuck rule: three experiments in a row with no identified cause, or two hours on one failure: stop and write it up.

Write `docs/work/reference-2026-11-23-vca-cost-report.md`: the profile; each change and its measured effect; the
fidelity comparison before and after; the final cost table against the target; the `pairs_on` fix and its proof;
the fallback figures if needed; questions. Finish with the commit hash, the exact check commands and their results,
and the machines used.
