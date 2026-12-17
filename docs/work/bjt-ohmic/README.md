# Bounded generic BJT ohmic-resistance experiment

The lead authorised one change to the generic Q2SC1623 family: RB 200 ohm,
RE 0.3 ohm, RC 1 ohm and IKF 0.4 A, borrowed from Q2SC945 and labelled GS.
Retention is pending the lead's decision. This is a localisation experiment,
not a solver selection or a new calibration.

The full thirteen-section plain voice runs for 300 ms with D28's held-key start.
Before and after L3q use Gear order 2, reltol 1e-4, trtol 1 and a 0.5 us maximum
step. The after checks are L3h (the same options with 1 us) and L4 (reltol 1e-5,
trtol 1 and 2 us). Each run has a 1,200 user CPU-second Windows job limit.
Total user plus system CPU time is recorded separately. The lab's pinned kit owns each launch. The baseline's transport also holds
Windows' four shared slots and timing lock; the after runs use the native
Windows kit directly, so they occupy only Windows slots.
The machine is lab-windows, ngspice 47. The Linux workstation's load exceeded 150 at
preflight; Windows reported three percent CPU load, no ngspice and 329 GB free.
All new before and after comparisons use Windows; the historical collapsed
L4 and L3h runs were made on the Linux workstation and are identified as such.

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


## Results

The authorised family change lowers both observed reset peaks below 100 mA
and lengthens the physical capacitor discharge. Both after L3q and L3h reach
300 ms. L4 fails before accepting a transient point, so the change does not
remove every failure. These runs do not choose a solver or prove convergence.
Retention remains the lead's decision, proposed D38.

### Reset measurements at L3q

The peaks below are maxima of each entire saved current vector, including the
operating point and any incomplete final event. They equal the largest complete
reset peaks in these records. Before covers the prefix ending at 134.407950 ms,
where it collapses; after covers 300 ms. Widths and reset-local steps use every
complete reset: 74 and 75 before, and 160 per oscillator after.

| Device | Peak before / after, mA | Peak / 100 mA rating before / after | Median discharge before / after, ns | Minimum step within ±2 us before / after, ps | Minimum step inside discharge before / after, ps |
|---|---|---|---|---|---|
| VCO1 Q3 | 543.473992 / 30.165052 | 5.434740 / 0.301651 | 147.386645 / 1263.573006 | 0.009700574 / 17.788992501 | 59.976162 / 875.900269 |
| VCO2 Q10 | 530.038212 / 29.997032 | 5.300382 / 0.299970 | 72.510796 / 617.032999 | 0.155625512 / 19.754010927 | 4.553760 / 19.754011 |

Before peaks occur at 87.525071 and 114.283396 ms; after peaks at 12.743071
and 12.733618 ms. Against the sheet's separate 200 mA peak rating, the before
peaks are 2.71737 and 2.65019 times the rating; after are 0.15083 and 0.14999.
The before discharge-width ranges are 147.284 to 147.500 ns and 72.452 to
73.335 ns; after are 1259.625 to 1265.123 ns and 616.282 to 618.200 ns.

The common held-note window, 80 to 120 ms, contains 22 resets per oscillator
in each run. Its peaks are 543.474 to 29.924 mA and 530.038 to 29.753 mA;
its median widths are 147.389 to 1262.049 ns and 72.522 to 617.196 ns.
Thus unequal prefix lengths do not explain the current and width changes.
The smallest accepted step over the complete after L3q trace is 1.924697 ps
at the 70.019 ms key contact; this is distinct from the reset-local minima.

Every individual event is retained in the before
[VCO1](L3q-plain-before/vco1-resets.csv) and [VCO2](L3q-plain-before/vco2-resets.csv)
CSVs and after [VCO1](L3q-plain-after/vco1-resets.csv) and
[VCO2](L3q-plain-after/vco2-resets.csv) CSVs. The before and after
[summary](L3q-plain-before/resets.json) [records](L3q-plain-after/resets.json)
include peak and minimum-step times and the common held-note window.

### Bounded runs

All four new runs use the same Windows ngspice executable and SPARSE 1.3
solver. CPU below is total child user plus system time, not the kit's parsing
or transfer time. The job limit is 1200 user CPU seconds. Rejected fraction is
rejected / (accepted + rejected).

| Record | Outcome and reached time | Child CPU s | Accepted / rejected | Rejected fraction | Smallest accepted step, ps |
|---|---|---|---|---|---|
| [L3q-plain-before](L3q-plain-before/record.json) | collapse, 134.407950 ms | 224.015625 | 514,022 / 59,647 | 10.397459% | 0.003413936 |
| [L3q-plain-after](L3q-plain-after/record.json) | complete, 300.000000 ms | 357.031250 | 998,719 / 111,789 | 10.066474% | 1.924696513 |
| [L3h-plain-after](L3h-plain-after/record.json) | complete, 300.000000 ms | 284.468750 | 716,877 / 116,085 | 13.936410% | 1.922959188 |
| [L4-plain-after](L4-plain-after/record.json) | collapse, initial point | 0.421875 | 0 / 6 | 100.000000% | none |

Before L3q completes dynamic gmin stepping, then collapses at VCO1 Q5:
`time = 0.134408, timestep = 6.25e-19: trouble with j2sk30ao-instance j_vco1_q5`.
The last saved point is 134.407950122 ms. This Windows baseline differs from
the earlier complete Linux workstation L3q run, so only the new Windows before and after
reset numbers form a controlled comparison.

After L3q and L3h both complete the D31 transient operating-point fallback.
Their only warnings are exactly the three failed stages, in order, followed
by `Note: Transient op finished successfully`. The pinned kit predates D31 and
returns those three warnings as an error even on a full completed run. The
collector applies the lab's same exact exception after validating the full
log, finite full-length plot, exit status and accepted count. Its named
`native_d31_accepts_only_exact_completed_fallback` test rejects an added singular
matrix, missing fallback completion and any changed warning text.
The initial collection rejection is retained in the runner logs; the separate
collection logs and final records give the accepted D31 result. No simulation
was repeated to fix collection.

After L4's three homotopy stages fail and transient operating-point recovery
fails too. Its exact final diagnostic is:
`doAnalyses: TRAN:  Timestep too small; initial timepoint: trouble with j2sk30agr-instance j_vco2_q12`.
It also reports `Error: Transient op failed, timestep too small`,
`Error: The operating point could not be simulated successfully.`, and
`Error: Finding the operating point for transient simulation failed`.
No raw plot, hold voltage or accepted-step minimum exists for that run.
Its six rejected points belong to failed startup; the table's 100 percent
counter fraction is not a measured transient rejection rate.

For historical context only, the old Linux workstation
[L3h](../convergence-d33-study/L3h-plain/settings.json) collapsed at 297.580 ms,
VCO1 Q5, with a 1.25e-18 s attempted step, 341.947 child CPU seconds,
866,680 accepted points and 13.422301 percent rejected. Its smallest accepted
step was 0.008382 ps. The old Linux workstation
[L4](../convergence-d33-study/L4-plain/ngspice.log) collapsed at 2.42679 ms,
VCO1 Q5, with a 2.5e-18 s attempted step and 1.813 child CPU seconds;
it saved 2,099 points, rejected 21.267817 percent, and its minimum was 0.232357 ps.
These historical comparisons cross machines and do not isolate numerical
build differences. L4 now fails earlier, on a different operating-point path.

D28's hold capacitor is 4.193254589 V before and 4.193254358 V in both complete
after runs at 20 ms. Their start guards pass before the 70.014 ms key press.
All conditions are confirmed at 62.723951 ms before, 62.021071 ms after L3q,
and 62.022724 ms after L3h. The individual oscillator and envelope settling
checks are retained in each record.

### Device qualification and provenance

All 31 device tests pass before and after on the Linux workstation, with ngspice required.
The target bounds are unchanged. The rank anchors' measured values change
slightly because the card's knee and series resistance change.

| Test value | Before | After | Change |
|---|---|---|---|
| 2SC1685 S hFE at 2 mA, 10 V | 365.055818 | 370.033781 | +4.977963 (+1.363617%) |
| 2SA564 S hFE at -2 mA, -5 V | 372.429680 | 377.694054 | +5.264374 (+1.413522%) |
| 2SC1685 Cob at 10 V, pF | 3.500498941 | 3.500430528 | -0.000068413 (-0.001954%) |
| 2SA564 Cob at -10 V, pF | 3.500498941 | 3.500430528 | -0.000068413 (-0.001954%) |

The generic Q2SC1623, Q2SA812 and Q2SC644R gain, VBE, Cob and reverse-beta
checks also pass. The complete [before](devices-before.log) and
[after](devices-after.log) logs retain every measured value and test name.
The generated [input diff](input-diff.txt) has only the four authorised
parameters in the five cards of the generic set. All sections, drawn parts,
trims, options, source timing, other models and saved probes are identical.
The 10 ohm timing resistors remain unchanged.

### Reproduction and checks

The saved `input.cir` and kit-written `circuit.cir` in each run are complete
model and circuit snapshots. Rawfiles remain locally and are ignored by git.
`build.py` builds the local diagnostic with the worktree's debug libraries;
`measure.py test` runs five measurement guard tests. The native Windows runner
is built from `native.rs` and the actual pinned plugin-kit-spice source at
commit `15e79be7117aa4a047205c07d2a3fed2344bc30e`. That cached `lib.rs` has SHA256
`3ea34a40ac1d3dbb57c3bf0f9151ff684929900215bd2bdc1a64fb4c621c1290`.
No source was downloaded or installed. The native kit was compiled as
`libplugin_kit_spice.rlib`, then linked into `native-runner.exe` with warnings
denied. `native.py` transports fresh after inputs and collects retained output;
existing local or remote inputs are protected from overwrite.

For regeneration, copy the saved input to a fresh run directory with
`windows.ps1` and `accounted.cmd`, and call the native runner with that directory
and the saved maximum step. Its own actual home directory is set for the
Windows kit's shared locks. The CPU job's limit is queried back before launch,
and every after process was observed at below-normal priority.
`runner verify <directory>` reads retained rawfiles, rechecks finite complete
vectors to the saved endpoint, and checks step and counter records; it performs
no simulation. All three saved plots have been verified. L4 has none.

Formatting and workspace Clippy pass. The five Python measurement tests and
the standalone Rust D31 guard test pass. Full workspace testing stops on
`esp_converter_tracks_from_the_hysteresis_boundary_to_the_manual_cv_range`:
`converter CV did not settle within 1 mV between integer-cycle windows: previous 8.419066156 V, final 8.417702468 V, difference -0.001363689 V`.
The six earlier converter tones completed; the final 1150 Hz tone fails the settling
guard. The ESP suite ends with seven passes and one failure after 1051.33 s
wall time, including shared-slot waits. Later suites were not run by Cargo.
The failed measurement is outside this bounded reset experiment; no rerun,
investigation, target adjustment or ESP change follows it.
The lead-owned records, solver choice and constants are unchanged. There were
exactly four experimental simulations, besides required qualification and
workspace tests. No remedy followed either failure. Retention is pending D38.
