# Task: the high-pass PEAK reading and refit on `REFERENCE_2026_11_23` (worker brief)

Branch `w/reference-2026-11-23-build`, worktree `~/Code/ms20-circuit-w-reference-2026-11-23-build` on the Linux workstation. This
continues from dca3a0b. Read `docs/work/reference-2026-11-23-build-report.md` first, all three parts, especially
the "Owner's answers" part's finding about the high-pass reading (question 1). The lead merges; you never push or
merge.

## The problem

The fit bench reads the drawn high-pass's PEAK by dividing its output by an open take read after the low-pass. The
hardware's takes were each divided by their own open take at the main output, so the hardware's low-pass cancels.
Read consistently, the drawn high-pass peaks 5.71 dB above round 1's reading at PEAK 2, 6 and 8. So both
high-pass PEAK laws, REV 1 (round 1) and REV 2 (`peak_rev2`, round 2), may set the high-pass about 5.7 dB more
resonant than the clone.

## In scope (the lead's decision, under the owner's decision 1: measured laws that match the hardware)

1. Make the bench read the high-pass as the hardware's analysis did, normalised the same way. Show why the new
   reading is the consistent one, using the hardware analysis's method in
   `docs/calibration/reference-2026-11-23/filters.md` and `round2-filters.md`. If the evidence says the old reading
   was right after all, stop and report.
2. Measure the REV 2 high-pass offset, which was not measured.
3. Refit the REV 1 and REV 2 high-pass PEAK laws on the corrected reading, at the build's current state (KLM-307
   VCA, loaded bench).
4. Re-run round 1's cross-check of the drawn high-pass against the clone at CUTOFF 2 and 4 (it was 3.6–4.4 dB
   high), and say whether this explains it.
5. Re-check the large-signal limiter comparison for the high-passes (round 2's item 7), since it used the same
   reading.

Update the tests that pin these laws. Show one failing on a deliberately broken fit. The drawing and 2026-11-06
netlists stay byte-identical.

## Out of scope

The low-pass (read at `lp_out` over `lp_out`, not affected), PWM IN, the FM switch, the real-time models,
`docs/decisions.md`, `docs/work/STATUS.md` and previews.

## Limits, checks, stopping, delivery

As in `docs/work/reference-2026-11-23-parts.md`. the shared-machine rules is binding.

- Work at nice 19 under ionice with CARGO_BUILD_JOBS=4 and your own small CARGO_TARGET_DIR, deleted at the end.
- ngspice only through the slots. Kill only your own PIDs. Never push or merge.
- The worktree's existing `target/` isn't yours.
- Stuck rule: three experiments in a row with no identified cause, or two hours on one failure, means stop that
  part and write it up.

Append a part "High-pass PEAK reading" to the build report: the reading change and its justification, the
offsets, the refitted tables with residuals, the cross-check result, the tests, and the questions. Finish with the
commit hash, the exact check commands and their results (fmt, clippy -D warnings, REQUIRE_NGSPICE=1 cargo test for
the crates touched, and which tests failed only on the load guard), and the machines used.
