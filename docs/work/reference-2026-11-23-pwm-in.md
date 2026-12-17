# Task: the open take's dials, then PWM IN on `REFERENCE_2026_11_23` (worker brief)

Branch `w/reference-2026-11-23-build`, worktree `~/Code/ms20-circuit-w-reference-2026-11-23-build` on the Linux workstation. This
continues from 77198bd. Read `docs/work/reference-2026-11-23-build-report.md` first, all four parts. The lead
merges; you never push or merge.

## Part A: the open take through the laws (the lead's decision on the high-pass task's question 2)

The clone's open take had HP CUTOFF at dial 0 and LP CUTOFF at dial 10. The benches set fractions 0 and 1 instead.
On the reference build those dials are the laws' fractions: 0.076 (REV 1 HP), 0.17 (REV 2 HP) and 0.931 (REV 2 LP).

- Set the open take through the laws on both filters' benches.
- Re-verify every law read against an open take, and refit those that move past their tests. REV 2's high-pass
  PEAK is expected to: mark 7 would read −0.056 dB.
- Report how CUTOFF 2's −1.40 dB and CUTOFF 8's −0.61 dB high-pass cross-checks move.
- Targets stay relative to the open take (the lead's decision on its question 1).

## Part B: PWM IN (the owner approved it as its own task)

The K-2 MK II has a PWM IN jack the drawn MS-20 lacks. With a cable in it, the PW knob becomes PWM IN's depth.
Measured in round 2 (`docs/calibration/reference-2026-11-23/round2-oscillators.md`, PWM IN):

- 0 V gives a square (50.4–50.6 % high).
- The depth is 3.19, 7.79, 11.88, 16.31 and 19.87 duty points per volt at PW 2, 4, 6, 8 and 10.
- The duty stays linear until the pulse closes, at ±4.15 V (PW 6) and about ±2.5 V (PW 10).
- The static PW law equals the same path with PWM IN normalled to about +2.75 V.

The round-2 task's proposal is in the report: a jack at VR9's top, its normal at about 2.75 V instead of 3.49 V
(R10 to 402 kΩ, by hand), with the PW law refitted. Its bench simulated that the drawn normal gives 1.26 times too
little depth.

1. Add PWM IN as a panel input that exists only on the reference build. With no cable in, the normal reproduces
   today's static PW law, so refit `MeasuredLaw::PulseWidth` if the normal changes it. With a cable in, the input
   drives the PW path.
   - Follow how the project already models a jack with a switched normal (the patch-panel inputs in `panel.rs` and
     the circuit), rather than inventing a new mechanism.
   - The drawing build and every other build must be unaffected: their netlists stay byte-identical.
2. Fit the depth law: duty points per volt at PW 2–10 within a stated tolerance, the 0 V square, and the closing
   volts.
3. If the input has to reach the real-time crate `ms20` or the plug-in's parameter list to compile, make the
   smallest change that keeps them building. Leave their behaviour alone, write down what the real-time task will
   need, and don't wire any user-facing control.

If Part B needs a decision (for instance, the jack can't sit in the existing patch-panel model without touching
every build), stop Part B, write the question with its evidence, and finish Part A.

## Out of scope

The FM switch, the real-time models' behaviour, the plug-in UI, `docs/decisions.md`, `docs/work/STATUS.md` and
previews.

## Limits, checks, stopping, delivery

As in `docs/work/reference-2026-11-23-hp-peak.md`. the shared-machine rules is binding.

- Work at nice 19 under ionice with CARGO_BUILD_JOBS=4 and your own small CARGO_TARGET_DIR, deleted at the end.
  /home is near full (17–50 GB free, varying), so check `df` before big builds.
- ngspice only through the slots. Kill only your own PIDs. Never push or merge.
- The worktree's existing `target/` isn't yours.
- **Off-limits folders:** never search `~/Code` broadly. Search only this worktree and folders you know are
  allowed. A `find` with `-not -path` still walks into excluded folders, so use `-prune` if you must.
- Stuck rule: three experiments in a row with no identified cause, or two hours on one failure, means stop that
  part and write it up.

Append two parts to the build report: "Open take through the laws" and "PWM IN". Finish with the commit hash, the
exact check commands and their results (fmt, clippy -D warnings, REQUIRE_NGSPICE=1 cargo test for the crates
touched, which tests failed only on the load guard), and the machines used.
