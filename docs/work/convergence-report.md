All thirteen plain-voice sections complete 50 ms alone at both L6 and L3q, and the keyboard, VCO pair and total-modulation chain completes at L6.
There are no native collapses in these twenty-seven runs. Each has a 120 CPU-second limit, and the native grid uses 56.358 CPU seconds in total.
The fixtures use ideal rails, held-key CV, finite gate ramps and rounded VCO-like signals, with the native plain panel and trims.
The complete fixtures, logs, counters, smallest steps, costs, activity and card audit are in docs/work/smoothness/README.md and its linked records.

Only the ring exceeds five percent rejected at L6: 21,864 rejected against 343,598 accepted, or 5.9826 percent; L3q rejects 6.5894 percent.
The joined pitch chain rejects 4.3808 percent. The isolated VCOs reject 2.9281 and 2.2895 percent at L6.
Their smallest accepted steps are 0.2505 and 0.9164 ps at resets; keyboard and joined-chain minima are 0.02535 ps at the 35.005 ms contact threshold.
Those successful short runs do not prove smoothness or certify the longer full-voice, bright and driven-filter cases.

The ring's only native card families are its D1S1555 and protection diodes and its level-1 CD4011 MOS stages; its two behavioural input fixtures are analytic.
The audit lists every reachable card and expression, MOS regions and Meyer capacitances, and junction charge continuation points.
The op-amp max/abs representation is an algebraically smooth softplus; it is absent from the ring, as are JFETs, BJTs and the photocoupler.

Three diagnostic substitutions keep the same L6 options and fixture and leave every production card unchanged.
The primitive smooth MOS substitute hits 120.028 CPU seconds and exits 137 before writing a transient plot or final counters; it is inconclusive.
The diode-only substitute completes with 5.8824 percent rejected and preserves the ring's 44 crossings and 1.302565 V swing.
The final smooth NAND substitute retains input loading and native protection, and completes with 44 crossings and a 1.302555 V swing.
It rejects 21.0224 percent, so it does not remove the problem. Its different propagation and charge dynamics limit causal inference.
No uniquely necessary faulty family is proved. The three family diagnostics have not identified a cause, so the brief's stop rule ends the experiments here.

Ring D1 loads VCO1 pulse_drive and D8 loads VCO2's comparator, even when the mixer selects saws.
The ring's ideal input sources omit that reciprocal loading, and the prescribed joined pitch chain omits the ring.
Consequently these isolated tests do not settle the loaded VCO/ring interaction; no additional coupled experiment or remedy was attempted.

For future study measures, take attack, decay and release crossings at EG2's VCA and VCF outputs and the relevant EG1 distribution nodes, preserving D28's start guards.
Use VCO1 saw alone for output harmonics and aligned residual by setting VCO2's mixer level to zero while keeping its oscillator connected and running.
Measure both VCO periods independently. Keep the beating two-VCO note as a musical case, not a single-period waveform or EG timing reference.
These are proposals only. The main study, production settings, parts, cards, trims and lead-owned records are unchanged.

Workspace formatting, Clippy and all 107 tests pass with REQUIRE_NGSPICE=1. Four standalone Rust tests and five Python tests pass; all twenty-nine complete saved plots verify. Production-source hashes are unchanged.
