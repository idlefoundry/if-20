# Brief: a discretisation that keeps the REV 1 filters faithful at twice the rate

Written 2026-11-08 by the lead, for the worker who built `ms20::hi::rev1` (rt-filter-hi-2). Read
D109 to D112 in `docs/decisions.md` first; everything else you know.

## The question

At four times (192 kHz) the model keeps every guarded figure and costs 5.2 to 6.1 us a 48 kHz
sample. At twice (96 kHz) it costs 1.9 to 2.6 us, but the trapezoidal rule's frequency warping
breaks the harmonics (0.15 to 0.20 dB), mark 8's self-oscillation (25 cents) and the sweep, and
a single prewarping frequency cannot correct it. **Find a discretisation that keeps every guarded
figure at twice the rate, at 2 us a sample or less at the ordinary settings.** The owner chose
this before accepting measured distances (D112).

## Candidates, each measured on its own (cost paced under the lock; every guarded figure)

1. **The linear network discretised exactly** (its matrix exponential, or an exponential
   integrator with the nonlinear junctions as ports held over the step, at first or second
   order), so the linear poles are exact at any rate and only the junctions' coupling is
   approximated.
2. **A higher-order implicit rule** of the same structure (for example TR-BDF2, or a two-stage
   Radau IIA), weighed against its extra solves.
3. **Prewarping per pole or per section** rather than at one frequency, where the reduced network
   allows it.
4. **Three times the rate** (144 kHz) with the trapezoidal rule, as the plain middle ground, for
   comparison.
5. Anything else you judge more promising from the literature you know, measured the same way.

Keep the period-back start, the cap counting (zero in every test), the analytic Jacobians checked
against central differences, and the worst block under 34 % at the costliest settings. A candidate
that breaks a guarded figure is out; never the figure.

## Stop

When a candidate keeps every figure at 2 us or less at the default panel and LP 7 PEAK 7, finish
it (tests, tables, the listening comparison on the local-network listening page, verified from another local network
machine) and report. Or, when every listed candidate is measured without success, stop and
report the best figures: HI then runs at twice the rate with the trapezoidal rule and its measured
distances (D112). Three experiments in a row without an identified cause, or two hours on one
failure, also stop. Write the comparison table in `docs/realtime/cost.md` and the derivations in
`docs/realtime/filter-hi.md`.

## Branch and rules

A new branch from the merged real-time stage: `git fetch origin && git switch -c w/rt-filter-disc
origin/w/realtime`, in your existing checkout (your earlier branch is merged there). Your own
`CARGO_TARGET_DIR`. Everything else as rt-filter-hi-2's brief: nice 19, `ionice -c3`,
`CARGO_BUILD_JOBS=4`, the exclusive lock for timing with the load recorded, no push or merge, the
lead's files untouched, no audio device. Load-gated tests may refuse when the Linux workstation's load is 24 or
more; say so. Report in `docs/work/rt-filter-disc-report.md`, at most 40 lines.
