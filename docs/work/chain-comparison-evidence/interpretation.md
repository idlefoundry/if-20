# The bounded comparison's result

The audit and causal protocol were committed in `11aa42a` before any diagnostic
transient. Exactly four cases completed on the Linux workstation with ngspice 47, at nice 19
under idle I/O priority and the shared wrapper's slots and timing lock. Their
total wait4 child CPU is 238.883114 s. No diagnostic case was repeated, and no
new control or whole-voice simulation was made. The executable decks, native
plots and complete input-history CSV files remain outside git under
`~/.cache/ms20-chain-comparison-630a20b`.

`retained-audit.json` retains the complete source fixtures and run records,
including full native durations and hashes. It validates every raw column,
reproduces the old Rust periods, and records every crossing and cycle period.
The three complete native CSV histories cover 0 to 1.570014 s, not just the
steady window. Their paths and hashes are in the audit. The original cache was
only read; its intentionally stopped filter is unused.

## Startup is a computed-state difference, with no demonstrated replay defect

The isolated control and whole voice have the identical written D28 key source.
The isolated control completes dynamic gmin stepping, starting its hold gate at
4.1944 V and C6 at 4.194540853 V. The whole voice requires the transient
operating-point fallback, starting the hold gate at -5.64208 V and C6 at
-0.382741578 V. Their initial vco1_cv values are 4.191581144 V and -0.382198174 V.
At 20 ms C6 is 4.194540853 V and 4.194540667 V: the held key has done what D28
requires. D28 does not prescribe a common initial voltage or oscillator phase.
These are different computed operating-point states; exact stable DC equilibria
are not independently proved by the retained initialization logs.

The oscillator replay begins at a 0.25 us knot and holds that knot's value
back to zero. Its value is the native mean over 0 to 5.25 us, not an invented
held-capacitor voltage. Both sources' 29,999 nonterminal diagnostic cells match
the retained Rust construction exactly. The isolated-control first CV mean is
4.191581144 V; the whole-control first mean is -0.382198412 V. Smoothing that
first cell does not explain the 4.57 V difference between the source histories.
No physical part, lab library, source construction, trim or solver rung changed.
The existing homotopy, D28 readiness and replay tests remain applicable; new
Python tests check the first-cell mean, full raw validation and source provenance.

## The same cores distinguish the period floor, but the residual still fails

All measurements retain 0.130014 to 0.185014 s. Each new case has 28 complete
native periods for each VCO. `results.json` retains their complete sequences,
crossing times, initial states, logs and unchanged start-guard results.

| Case | VCO1 period, ms | VCO2 period, ms | VCO1 RMS variation, ppm | VCO2 RMS variation, ppm | Start guard |
| --- | --- | --- | --- | --- | --- |
| Isolated controls, L1 | 1.909832213 | 1.910335588 | 429.734 | 646.346 | Fail |
| Whole controls, L1 | 1.909776993 | 1.911638933 | 413.091 | 833.311 | Fail |
| Isolated controls, L3 | 1.909117779 | 1.909248765 | 6.599 | 13.977 | Pass |
| Whole controls, L3 | 1.909118778 | 1.909262977 | 6.017 | 10.187 | Pass |

The largest adjacent-cycle change is 2545.873 ppm at L1 and 47.584 ppm at L3.
The control-L1 case exactly reproduces the old isolated oscillator cycle
sequence in the fixed window. `prepared-deck-audit.json` proves that only the
two replay sources differ within a pair and that each history is identical
across solver rungs. Source provenance still says whole_voice true and group
Output for controls selected from the whole voice; nothing was relabeled.

| Pair, same cores and load | VCO1 error, ppm | VCO2 error, ppm | Largest harmonic error, dB | Mixer residual, dB | Overall |
| --- | --- | --- | --- | --- | --- |
| L1 histories | 28.914 | 681.795 | 0.026818 | -26.497035 | Fail |
| L3 histories | 0.523 | 7.444 | 0.030430 | -32.139849 | Fail |
| Unchanged targets | 58 | 58 | 0.1 | -55 | All required |

The existing Rust comparator supplies the period, ten-harmonic and aligned
residual results. It applies its normal period and constant-phase alignment
only in measurement; no source or native oscillator phase was changed.
The much smaller L3 period effect and cycle variability support D41's numerical
timing floor as a material confound at L1. A period miss can occur between
identical electrical cores without changing a cut. The history factor includes
both startup and steady input differences, so it is not a pure startup test.
One deterministic pair per rung does not establish a jitter distribution.

The L3 residual failure remains unexplained by this bounded task. Period and
harmonic agreement do not prove waveform equivalence, and neither pair validates
the chain. No claim is made that the residual is an electrical error, a converter
error, ring-modulator loading, or startup alone. There is no fifth diagnostic.
The old whole-L1 comparison remains failed; no full filter/output note or WAV
was made. D40, D47 and CUTS_VALIDATED are unchanged.

## Proposed next acceptance check, for the lead's review

First validate the existing conversion and alignment offline against a known
identical periodic waveform at different sampling phases, using the measured
period and the same window. Require at most -55 dB residual without changing
the converter, grid, alignment, target or native sources. This tests a possible
measurement confound; it does not replace the recorded native comparisons.
Retain any failure before authorizing further native work.

If that measurement gate passes, propose one bounded 0.3 s L3 comparison of a
joined control-plus-oscillator fixture against its split equivalent at L3,
with the full drawn downstream input loads and identical panel, trims and D28
key source. Reuse a complete identical control L3 source if one exists; otherwise
the source itself needs explicit authorization. Require both start guards,
both native periods within 58 ppm, all ten harmonics within 0.1 dB and residual
at most -55 dB in the unchanged window. This is a concrete acceptance check
for the control-to-oscillator cuts, not a replacement pass for the all-L1 whole
voice or an acceptance of the remaining filter/output cuts. The lead reviews
this proposal before any additional native run or full-note continuation.
