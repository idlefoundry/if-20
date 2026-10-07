# Convergence study: stopped at the low-pass stress case

Main's D31 decision is merged. The gate accepts only an exact ordered,
completed operating-point homotopy stage, including transient fallback.
Named tests reject an added singular-matrix warning and a missing fallback
completion. All finite-data and D28 physical-start checks remain.

The thirteen-section note passes: C6 is 4.193254367616 V at 20 ms, both
VCOs are steady by 39.965065 ms, and both envelopes finish their release
confirmations by 62.022598 ms, before the key at 70.014 ms. Output pitch
is 551.091954 Hz. The full 1.570014 s costs 502.906 CPU s, or 320.319437
CPU seconds per simulated second, 6.773146 percent above the prior rounded
300. The [D31 note report](../work/convergence-d31-note/README.md) retains
all settling, pitch, cost, decks, logs and audio.

## Cases and bounded results

Each case requests 0.3 s, including a 120 ms new-key hold and release.
The plain case keeps the note's default panel. The low-pass case sets peak
1, cutoff 0.5 and both VCO levels zero. The bright case specifies the
highest ranges, sawtooth and open filters. All keep D28's 20 ms start,
D29's thirteen connected sections, the existing cards and provisional trims.
Each run has a 600 CPU s limit on omarchy through the shared kit.

| Case at L0 | Result | CPU s | Accepted / rejected | Smallest saved step | C6 at 20 ms |
|---|---|---|---|---|---|
| plain | Completes and produces preliminary measures. | 85.909500 | 136911 / 27575 | 41.457587 ps | 4.193254367621 V |
| lp-oscillation | Transient completes; filter period measurement fails. | 85.746600 | 137101 / 27585 | 42.204740 ps | 4.193254367629 V |

Both completed transients use the accepted D31 fallback, with no other
warning, error, timestep collapse, NaN or short trace. The low-pass case
fails its period measurement: `fewer than five pitch periods` at `lp_out`.
Its VCOs have 30 and 29 measured periods in the 130.014 to 185.014 ms
window. The filter has zero rising midrange crossings and falls from
0.323121852213 to 0.200983444162 V. The complete 0.3 s trace also has no
rising midrange crossing of its filter output. It supplies no measurable
self-oscillation period. The cause is not identified by this bounded run.
The worker stops here, as instructed; no remedy or further run was tried.

## Ladder, measures and choice

The lab's common measures and five tests are implemented. Period targets
are 10 ppm; output timing targets are 0.1 percent; the first ten harmonic
levels must differ by at most 0.1 dB; the period-aligned steady residual
must be at most -70 dB, or -40 dB for preview. The
[study report](../work/convergence-study/README.md) defines each method and
tabulates the plain case's preliminary periods, timings and harmonics.
No comparison against a tight reference has been reached.

| Rung | reltol | trtol | Maximum step | Result |
|---|---|---|---|---|
| L0 | 0.001 | 7 | 4 us | Plain measured; low-pass period failure; bright not run. |
| L1 | 0.001 | 7 | 2 us | Not run after the measurement failure. |
| L2 | 0.0001 | 7 | 2 us | Not run after the measurement failure. |
| L3 | 0.0001 | 1 | 2 us | Not run after the measurement failure. |
| L4 | 1e-05 | 1 | 2 us | Not run after the measurement failure. |
| L5 | 1e-05 | 1 | 1 us | Not run after the measurement failure. |
| L6 | 1e-06 | 1 | 1 us | Not run after the measurement failure. |
| L7 | 1e-06 | 1 | 0.5 us | Not run after the measurement failure. |

Bright and L1 through L7 were not run after the low-pass period failure.
No setting, half-step proof, trapezoidal cross-check, preview speed-up or
ReferenceOptions/PreviewOptions constant is produced or claimed. The
note's existing default options remain provisional. All 93 required debug
workspace tests pass, including the D31 mutations and measurement guards;
formatting and workspace Clippy pass. Exact decks, logs, settings, costs,
native trace summaries and check outputs are retained in the study report.

## Earlier Norton gate, before D31

The authorised D30 Norton follow-up is implemented in 63b054b. HTV_PHOTO
now has a physical 0.02 ohm light-state resistor beside its 1 F capacitor
and a target / tau current source. The unchanged device test passes; its
dark and lit conductances are unchanged, and its 20 ms light state changes
by -9.992007221626409e-16, at numerical roundoff. No other card, part, trim
or solver option changed.

B and C each reach 25.010 ms, but both gates fail. Neither operating point
converges directly, by gmin or by source stepping; a transient operating-point
fallback succeeds. The singular-matrix warning at x_mvca_photo.light is
removed, but three warnings remain exactly:

```text
Warning: Dynamic gmin stepping failed
Warning: True gmin stepping failed
Warning: source stepping failed
```

B costs 3.661580 analysis CPU s and accepts 12631 points; C costs 5.448840
CPU s and accepts 13947 points. C6 in C is 4.193254367616 V at 20 ms. The
[Norton follow-up report](../work/convergence-d30-norton/README.md) retains
every device delta, exact deck, log, bounded result and required check.
The worker stopped at the remaining warnings, as instructed. No note, ladder,
half-step proof or preview was run; no setting is proved. Formatting and
workspace Clippy pass. Required debug workspace tests have 84 passes and
the same warning-rejected voice gate; all 25 device tests pass.

## Earlier D30 smoothing gate

D30's authorised HTV_PHOTO smoothing is implemented in f84ab6b. Its
unchanged device test passes: dark conductance is exactly 1e-8 S, lit
conductance changes by -0.152040 percent, and the 20 ms conductance by
-0.208176 percent. No other card, part, trim or option changed.

Both thirteen-section B and C runs now reach 25.010 ms without a timestep
collapse, but fail the voice's startup gate. Dynamic gmin, true gmin and
source stepping fail with a singular-matrix warning at x_mvca_photo.light;
a transient operating-point fallback finishes. C costs 5.768980 analysis
CPU seconds and accepts 13948 points; C6 recovers to 4.193254367615 V at
20 ms under D28. B costs 3.652650 CPU seconds, accepts 12628 points and
leaves C6 near zero at 20 ms. The [D30 report](../work/convergence-d30/README.md)
holds every device change, exact deck, log, cost and bounded measurement.

The worker stopped at C's warning-rejected gate. No note, ladder, half-step
proof or preview was started, and no setting is proved. The earlier records
below describe the preceding attempts. Formatting and workspace Clippy pass.
All 25 device tests pass; required debug workspace tests finish with 84
passes and the same startup-warning voice failure.

## Earlier D29 connected-voice gate

The authorised three-run follow-up separates the release schedule and
modulation-VCA addition. Twelve sections with D28's start pass 25.010 ms
(A); thirteen with D23's start fail at VCO2 Q8 at 15.003473 us (B);
thirteen with D28's start repeat the VCO1 Q5 failure at 5.320113 ms (C).
The modulation-VCA addition brings failure in these gates; D28 alone does
not. The device-level cause remains unidentified. All three and the old
passing D23 note use dynamic gmin stepping. Their measured VCO1 operating
points agree, so no different initial VCO1 state is demonstrated. The
[comparison report](../work/convergence-start-comparison/README.md) holds
all costs, solve-path notes and terminal states. Exactly three runs were
made, with no remedy, altered option or extra transient. The worker stopped.
The named diagnostic tests, formatting and workspace Clippy pass.

Main's D29 decision was merged in 4e357b6 and implemented in be789cb.
The plain voice now uses `voice::sections` with no cables, returning exactly
the twelve voice sections and modulation VCA. Cable reachability adds
connected modules for later documented patches. The EG1 distribution-branch
load through R22 remains, with no J15 normal contact; noise, sample-and-hold,
wheel and the noise fixture are excluded. D28's 20 ms held-key start remains.

The 25.010 ms gate fails at 5.320112691679 ms, before the previous key's
release, with `Timestep too small` at VCO1 reset JFET Q5. It reports
1.676180 analysis CPU seconds, 2710 accepted points and 40 rejected points
under a 120 CPU s limit on omarchy. The smallest saved step is
22.840417057690 ps. C6 remains near 4.193254589348 V through the partial
trace. Its voltage at 20 ms, post-release settling, note pitch and full-note
cost are unavailable. The [D29 report](../work/convergence-d29/README.md)
preserves the exact deck, log, costs and bounded diagnostics.

The worker stopped at this failed prerequisite, as requested. No full note,
ladder, half-step proof or preview was started. No reference setting is
proved. Parts, cards, trims and solver options were unchanged by the worker.
Formatting and Clippy pass; required debug workspace tests have 84 passes
and the same Q5 gate failure. The records below describe earlier attempts.

## Earlier D28 whole-voice gate

Main's D28 amendment was merged in e2ca49a and implemented in 1646b76.
The previous note now stays held for 20 ms, releases over the same 10 us
edge, and both envelopes' settling and both VCOs' steady cycles are measured
after 20.010 ms. The following note is scheduled only after both conditions.
The five-millisecond gate now requests 25.010 ms of transient.

That gate fails at 22.309937626152 us, while the previous key is still held,
with `Timestep too small` at sample-and-hold JFET F1. It reports 0.637594
analysis CPU seconds, 111 accepted points and 42 rejected points under a
120 CPU s limit on omarchy. The smallest saved step is 0.206179444042 ps.
C6 starts and ends at 4.193254589348 V in the partial trace. Its voltage at
20 ms, post-release settling times, note pitch and full-note cost are
unavailable because the run stops before release. The
[D28 report](../work/convergence-d28/README.md) preserves the exact deck,
log, settings, costs, native-point diagnostics and required check output.

The worker stopped at this failed prerequisite, as requested. No new note,
ladder case, solver setting, proof or preview was run. No reference setting
is proved. Section parts, device cards, trims and options were unchanged
by the worker. The records below describe the earlier attempts.
Formatting and Clippy pass. The required debug workspace check has 82
passing tests and the same F1 gate failure; no other test fails.

## Earlier D26 isolation

The lead's D26 photocoupler fix was merged in commit 6013890. The power-domain
errors are gone, but the required 5 ms test still stops at 21.914 us at J23.
The authorised follow-up ran the twelve-section control, four single additions,
all six pairs, and the whole voice, each for 50 us under a 30 CPU s limit.
No case reproduced the original J23 failure. Some used rejected fallback
operating points, and three stopped earlier at other JFETs. The
[isolation report](../work/convergence-isolation/README.md) holds all costs,
smallest steps, fastest nodes, shared nets, noise knots and limits of the result.
No reference setting or electrical cause is proved. Current required checks
have 80 passes and the one 5 ms voice failure; formatting and Clippy pass.

## Initial integration, before D26

The study stopped on 2026-10-07 before the tolerance ladder. All sixteen typed
voice sections are joined, including KLM-128's noise, sample-and-hold,
modulation VCA and wheel. J15 has no normal contact; the modulation VCA's
control input loads EG1's distribution branch as drawn. The noise uses the
existing seed 19800120 and 192 kHz piecewise-linear source. No section part,
device model, trim or solver tolerance was changed.

### The original prerequisite run

The voice uses the archive's default patch described in `timing.md`, rather
than the service manual's Fig. 1 setting. The operating point holds key 24;
its initial release begins at 10 us and ends at 20 us, under D23. The 5 ms
prefix schedules the next press at 10 s, outside the prefix.

| Run | Machine and simulator | Method | Maximum step | CPU limit | Analysis CPU time | Accepted points | Last saved time | Result |
|---|---|---|---|---|---|---|---|---|
| Whole voice, 5 ms prefix | omarchy, ngspice 47 | Gear order 2, default tolerances | 2 us | 120 s | 1.65539 s | 477 | 21.9139938098 us | Failed. |

The named test `typed_voice_joins_and_runs_five_ms`, the retained prefix,
and the final workspace test reproduce the same failure time. The retained
prefix ran through plugin-kit-spice's slots and shared timing lock, at nice 19
under `ionice -c3`. Its [settings](../work/convergence-start/5ms/settings.json),
[deck](../work/convergence-start/5ms/circuit.cir), and
[log](../work/convergence-start/5ms/ngspice.log) preserve the run and cost.
The other two executions are test reproductions, not ladder measurements;
their CPU statistics were not retained.

All three power-domain diagnostics name `b.x_mvca_photo.bphoto`:
`Error: 0, -0.3 out of range for pwr`. The optical law raises its smoothed
positive light state to 0.7, whose derivative needs a power of -0.3. Its
expression `(light + sqrt(light * light + 1e-18)) / 2` rounds to zero at
light = -1, so it does not protect that derivative at negative Newton
iterates. The operating point recovers through dynamic gmin stepping, but
the transient then stops with a 2.5e-18 s attempted step and names keyboard
JFET J23. The connection between those two failures has not been isolated.

The 50 ms prefix and full `ms20-lab note` were not started. Pitch, envelope
times and the cost of a complete note therefore cannot be compared with the
twelve-section note in `timing.md`. No partial result was accepted as audio.

## The unexecuted ladder and targets

The brief calls for a walk through reltol 1e-3, 1e-4, 1e-5 and 1e-6;
trtol 7 and 1; maximum steps 4, 2, 1 and 0.5 us; Gear order 2 throughout,
with trapezoidal integration at the chosen point as a cross-check.
No combination in that ladder was run. There is no tightest completed
setting for any of the three 0.3 s cases.

| Case | Patch | Measures against the tightest completed setting |
|---|---|---|
| Default note | The lab's default patch. | Both VCO periods, output envelope times, ten harmonics, and aligned residual. |
| Self-oscillating low-pass filter | PEAK at 10, CUTOFF at 5, both VCO levels at 0. | Filter period, output envelope times, ten harmonics, and aligned residual. |
| Brightest note | Both VCOs at their highest range, sawtooth, filters open. | Both VCO periods, output envelope times, ten harmonics, and aligned residual. |

The targets remain 10 ppm for periods, 0.1 percent for envelope times,
0.1 dB for harmonic levels, and a residual at most -70 dB against the
note's RMS after period alignment. None has been measured or proved here.
The measuring code and its required NaN and short-input tests are not written.

## Choice, proof and preview

No reference or preview setting is selected. No proof at half the chosen
maximum step or trapezoidal cross-check exists. The lab still carries its
provisional Gear order 2, 2 us options; they are not convergence-approved
constants. No preview speed-up or -40 dB residual is claimed.

The worker initially stopped under the brief's scope rule: section parts and device
cards are off limits. The lead should arrange review of the optical law's
value and derivative at negative and zero Newton iterates, and then rerun
the unchanged whole-voice gate before starting the convergence ladder.
Tighter tolerances were not used to address the failure.

Formatting and workspace Clippy pass. The required debug workspace tests
with `REQUIRE_NGSPICE=1` finish with 77 tests passing and the whole-voice
5 ms test failing. The [check record](../work/convergence-start/checks.md)
links the original test output. The current follow-up is linked at the start
of this document. This study is incomplete.
