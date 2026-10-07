# Bounded generic BJT ohmic-resistance experiment

The lead authorised one change to the generic Q2SC1623 family: RB 200 ohm,
RE 0.3 ohm, RC 1 ohm and IKF 0.4 A, borrowed from Q2SC945 and labelled GS.
Retention is pending the lead's decision. This is a localisation experiment,
not a solver selection or a new calibration.

The full thirteen-section plain voice runs for 300 ms with D28's held-key start.
Before and after L3q use Gear order 2, reltol 1e-4, trtol 1 and a 0.5 us maximum
step. The after checks are L3h (the same options with 1 us) and L4 (reltol 1e-5,
trtol 1 and 2 us). Each run has a 1,200 user CPU-second Windows job limit.
Total user plus system CPU time is recorded separately. The lab's kit owns each
launch; the transport also holds Windows' four shared slots and timing lock.
The machine is DESKTOP-KHN6H8K, ngspice 47. Omarchy's load exceeded 150 at
preflight; Windows reported three percent CPU load, no ngspice and 329 GB free.
All new before and after comparisons use Windows; the historical collapsed
L4 and L3h runs were made on omarchy and are identified as such.

Native `@q_vco1_q3[ic]` and `@q_vco2_q10[ic]` saves measure collector current,
adding no circuit elements. The timing capacitor's bottom terminal is saved
separately from the emitter ramp, across assumption A15's unchanged 10 ohms.
The capacitor voltage is `15 - v(timing_terminal)`; discharge time is its
90 to 10 percent excursion, linearly interpolated on accepted native steps.
Each reset is detected by the bottom terminal's rising 11 V crossing, and its
local endpoints and peak current use a 2 us neighbourhood on each side.
Every complete reset is retained, with a separate 80 to 120 ms held-note summary.
Both the minimum step within the discharge and within that neighbourhood are
reported; a nearby other event can contribute to the latter.

`measure.py test` enforces a known synthetic capacitor discharge and native
collector current, and rejects NaN, short input, missing probes and nonmonotonic
time. A classified collapse can yield partial reset evidence and is explicitly
marked as a failed full run; an unclassified short run cannot yield measures.

The initial Windows launcher did not retain assignments to a nested value-type
limit structure. It was corrected and a bounded job attached to the same owned
baseline process, without restarting its simulation. The attached job also set
below-normal priority, verified on the live process. Both accounting records and
the corrected attachment script are retained; no CPU bound was approached.

The cached `2SC1685Q.pdf`, page 1, gives IC 100 mA and peak ICP 200 mA at 25 C.
The borrowed Q2SC945's gain and noise curves are printed pages 259 and 260 of
the cached NEC sheet; see [component provenance](../../circuit/components.md).
No target-device resistance measurement is claimed.

Results will be added when these bounded runs complete.
