Calibration resumed on w/calibration after the lead merged D28 to D32.
The two lab conflicts were resolved preserving calibration and convergence.
The benches use voice::deck_for_duration and voice::run_cached directly,
including D28's 20 ms previous key, D29's connected sections and D31's gate.
Cached notes repeat the complete log and transient gates under a per-deck lock.
The former -95 microvolt fallback state acquired 4.19454 V by 20 ms.
Both VCOs and both released envelopes pass the shared readiness check.
The main output was still growing through 600 ms, causing only 17 crossings.
The bench now waits 750 ms and ten nominal periods before the unchanged
20-cycle and 0.1 percent steadiness checks. No solver tolerance was changed.

All eight previous candidate notes at 8 feet still meet 2 cents.
VCO1 C-1 to C-4 errors are +0.517548, +0.990422, +1.218074 and -0.038620 cents.
VCO2 errors are +0.310381, +0.629491, +0.978755 and +0.008488 cents.
The largest change from the earlier measurements is +0.559397 cents.
All three keyboard halves still pass, with worst error 0.0960894 percent.
High-pass is 500.034976 Hz, a change of -0.022993 Hz, and passes.
Low-pass is 501.372642 Hz, a change of +1.317196 Hz, and needs retuning.
The earlier candidate's lowest 32-foot C still misses at +12.016219 cents.

The first joint high/low proposal predicted success but measured -6.791970
cents at 8-foot C-1. The low screw's response changes across its travel.
The requested low/null solver now pairs VR2 with keyboard null VR3,
holding VR1 fixed and including all three keyboard halving constraints.
At VR1 0.1693754983766945, VR2 0.19142939756643734 and
VR3 0.432755978340706, all four 8-foot Cs and keyboard halves pass.
The lowest 32-foot C is 32.900420 Hz, +10.409259 cents, and fails ten cents.
The two-hour-on-one-failure rule stopped the search at 12:37 UTC.
Travel infeasibility is unproved; other Cs and scales remain unqualified.
No factory constants or archive override replacement has been adopted.
The ignored re-derivation awaits a complete valid calibration.

REQUIRE_NGSPICE=1 debug workspace tests passed 109, with one ignored.
Formatting and Clippy pass. The ignored re-derivation was not rerun.
All simulations use omarchy, nice 19, idle I/O and the kit's shared slots.
Source notes and measurements remain under target/calibration-d32-confirm
and target/calibration-d32-joint. The circuit calibration document has details.
No device card, section part or lead-owned document was edited by this worker.
For the circuit-plugin skill: a local linear prediction needs direct circuit
verification; joint pitch solving must include the shared keyboard constraints.
