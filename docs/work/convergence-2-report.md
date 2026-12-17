# Convergence study 2 report

The outcome is **no-choice**. No reference or preview setting qualifies in all four cases.
All 28 prescribed runs are recorded: 17 complete and 11 collapse, with no CPU-limit outcome.
They cost 5896.836 child CPU seconds on the Linux workstation, using ngspice 47, nice 19, idle I/O priority,
the kit's slots and timing lock, and a 1200 CPU-second bound per 300 ms run.
Rejected fractions range from 6.399480 to 25.967111 percent; every fraction has retained counters.

L0 and L1 complete every case but fail the oscillator start guard in every case.
L3 collapses in bright; its self-oscillating VCO errors are 90.823 and 91.067 ppm against 58 ppm.
L3h collapses in plain and self-oscillating. L3q collapses in plain and single-VCO.
L3e, the 0.25 us baseline, collapses in plain at 55.5037 ms, single-VCO at 0.578105 ms,
and bright at 205.403 ms. Those period, generator, harmonic and residual comparisons are unavailable.
Informational L5 collapses in plain, bright and self-oscillating; single-VCO completes at 688.083 CPU s.

L3q self-oscillating alone passes against L3e: VCO errors 19.454 and 20.263 ppm, filter error
6.409 ppm, largest harmonic error 0.074950 dB, residual -65.186 dB, and all start guards.
This cannot select a whole-voice setting. There is no eligible candidate, half-step proof or preview speed-up.
The complete factory 7-4 fixture gives 633.707170 to 633.738727 Hz in the D28 window; the brief expects about 500 Hz.
Single-VCO first harmonics are near -94 dB re 1 V in the completed candidates and -32.267447 dB re 1 V at L5.
Both findings are retained for the lead without further diagnosis or changed tolerance targets.

The harness measures generator crossings at their own nodes, including EG2 overshoot, and requires
at least twenty steady native low-pass cycles. `REFERENCE_OPTIONS` and `PREVIEW_OPTIONS` are unset;
`note` and `note-preview` refuse an unproved default before creating output. Explicit solver APIs remain available.
Six incorrect earlier self-oscillating fixtures are excluded and retained separately; they cost 567.349 CPU s.
Their false spectral period on a drifting trace prompted the native-cycle regression. Parts, device cards,
factory trims and the lead-owned records are unchanged. The final checked source is commit `4383121`.

Fmt, workspace Clippy with all targets and warnings denied, and `REQUIRE_NGSPICE=1 cargo test --offline --workspace`
pass in debug: 120 tests pass, zero fail, and the existing slow factory re-derivation is ignored.
See [the checks](convergence-2-study/checks.md), [all records and reproduction](convergence-2-study/README.md),
and [the rewritten tables with the first study preserved as history](../circuit/convergence.md).
Everything is committed on `w/convergence-2`; no push or merge was performed. The requested study stops at these gaps.

For the circuit-plugin skill: Require native cycles before treating a spectral peak as self-oscillation.
