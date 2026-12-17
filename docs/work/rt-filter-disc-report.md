No discretisation measured keeps every guarded figure at twice the rate at 2 us a sample, so HI's filters run at 2x with the trapezoidal rule and its measured distances (D112).
Branch w/rt-filter-disc from origin/w/realtime (9925e48), this worker's checkout on the Linux workstation; nothing pushed or merged.

The decisive figure: the trapezoidal rule at 2x already costs 2.37 us a sample at LP 7 PEAK 7 (2.17 before resampling), over the gate.
Every candidate does at least its work a step, and the default panel costs 1.85 us there.
Costs are on-CPU time under the exclusive lock, with the load recorded; the table and evidence are in docs/realtime/cost.md and docs/realtime/rt-filter-disc.

1. The exponential integrator (hi::exp, derived in filter-hi.md) is built and measured at 2x.
   The network, with the junctions' operating-point conductance and capacitance, is exact (e^(Ah) and phi-functions); the signal is a cubic with one sample of look-ahead; the junctions' remainder is a line over the step.
   Its small-signal response is 3 to 4 times closer than the trapezoid's (5 kHz 0.037 against 0.118 dB; 10 kHz 0.13 against 0.53).
   Harmonics at drive 1 are 0.009 dB at the default panel and 0.015 to 0.018 at LP 7 PEAK 7; the VCA's law is within 2e-6 dB.
   It fails the drive-2 harmonics at 0.108 dB.
   It diverges where the circuit leaves its linearisation point: the EG2 sweep (292 capped solves at fc 6.9 V), both PEAKs and CUTOFFs at 10, and two self-oscillating cases.
   Its high-pass corners at PEAK 0 are 0.2 to 95 cents off, not traced.
   It costs 3.09 and 3.28 us (14 states, 1.65 iterations a solve), 1.4 to 1.7 times the trapezoid at 2x. Out.
   An unstable first form (device charges left to the trapezoid, spectral radius 1.023 at LP 7 PEAK 7) was found and fixed on the way.
2. A higher-order implicit rule (TR-BDF2, two-stage Radau IIA) was weighed by cost, not built.
   It needs two solves a step, or one twice the size (eight times the elimination); at least 3.2 and 4.3 us. Out.
3. Prewarping per pole needs candidate 1's linearised state space (the resonance's poles form through the transistors' conductance).
   It would carry the same per-step cost and the same stale linearisation; not built apart.
4. The trapezoid at 3x: 2.38 and 3.14 us before resampling.
   It fails harmonics 0.071 and 0.084 dB (default), 0.060 and 0.079 (LP 7 PEAK 7), mark 8's self-oscillation 11.8 and 9.0 cents, the sweep (-21.3 against -22 dB) and the band near 20 kHz. Out.

What remains at 2x: the junctions' nonlinearity taken to second order over the step costs about 0.1 dB of harmonics at the hottest drive, whatever the linear part's treatment (the exponential integrator 0.108, the trapezoid 0.079 to 0.104).
Keeping that figure needs a higher order for the junctions, at two or more solves a step.
So, as D112 orders, HI runs at 2x with the trapezoid's distances (rt-filter-hi-2/study/rate2-tests.log, best-rate2-tests.log) and the 4x model stays as the higher quality.
No candidate succeeded, so there is no new listening comparison; the 4x model's pages are unchanged.

Checks: fmt and workspace clippy -D warnings pass. Every ms20 test passes in debug with REQUIRE_NGSPICE=1 at the default (4x trapezoid, period start).
REQUIRE_NGSPICE=1 cargo test --workspace --no-fail-fast in debug: 224 passed, 0 failed, 1 ignored (21:10 to 21:15, load 11.5 to 14.7; the load-gated tests ran).
A first run lost two EG2 tests to /tmp's disk quota, which others had nearly filled. I moved my own 66 MB scratch folder to ~/.cache/rtf2-scratch and reran with TMPDIR there.
The exponential integrator stays as Options { disc: Exponential } with its derivation, off by default.
Commits: a10536d and this report's.
For the circuit-plugin skill: measure the plain baseline's cost at the target rate before building a better discretisation for it; here it already missed the gate.
