# The service manual's adjustments on the circuit

This is the calibration worker's record, on omarchy with ngspice 47. The source
is `Korg_MS-20_Service_Manual.pdf`, section 7, PDF pages 13 and 14 (printed
pages 12 and 13). Its Fig. 1 and Fig. 2 were read at 150 dpi in crops
900 x 500 +110 +1000 and 900 x 520 +90 +480, respectively. The source and its
hash are in [sources/manifest.tsv](sources/manifest.tsv); no file was downloaded.
The TR-808's calibration record and decision D14 provide the method precedent.

D37 distinguishes the 8-foot and keyboard adjustments from the other-scale
checks. This run adopts the lead's joint pitch solution, repeats the low-pass
filter with D35's R169 4.3k, and repeats the complete procedure until no screw
moves. Its 500.912573 Hz reading already meets the 1 Hz bound without moving
VR8. The earlier operating-point blocker and scale search below are history;
the final D35/D37 measurements are being completed.

## Screws and electrical fractions

The numbered screws in the adjustment figures correspond to the semi-fixed
tracks in the OLD PRODUCTION drawing, PDF page 4. A fraction is electrical
position under A5, with 0 at terminal 1 and 1 at terminal 3. VR4 uses only two
track terminals; its fraction is resistance divided by 100 kΩ.

| Figure and screw | Adjustment | KLM-127 designator | `Trims` field |
|---|---|---|---|
| Fig. 1, 1. | VCO1 high pitch. | VR1, 100 kΩ. | `one_pitch` |
| Fig. 1, 2. | VCO1 low pitch. | VR2, 10 kΩ. | `one_null` |
| Fig. 1, 3. | VCO2 high pitch. | VR6, 100 kΩ. | `two_pitch` |
| Fig. 1, 4. | VCO2 low pitch. | VR5, 10 kΩ. | `two_null` |
| Fig. 1, 5. | Keyboard high ratio. | VR4, 100 kΩ. | `keyboard_ratio` |
| Fig. 1, 6. | Keyboard low null. | VR3, 10 kΩ. | `keyboard_null` |
| Fig. 2, 1. | High-pass self-oscillation. | VR7, 100 kΩ. | `high_pass_cutoff` |
| Fig. 2, 2. | Low-pass self-oscillation. | VR8, 100 kΩ. | `low_pass_cutoff` |

VR2's name is duplicated in the source. Here the VCO1 null track is VR2; the
VCO2 panel PITCH track is `VR2.PITCH`, as the reviewed transcription records.
VR20 and VR21 are the panel cutoff tracks, not the filter screws. VR18 is
the high-pass modulation-depth track.

## The panels

`calibrate::panel` supplies every setting below. Knobs marked 0 on a unipolar
scale use fraction 0; those marked 10 use 1; cutoff 5 uses 0.5. A marked 0
on the bipolar MASTER TUNE or PITCH scale means the electrical midpoint 0.5.
No logarithmic taper is inferred. The normal-setting text supplies 0 for the
unmarked knobs in Fig. 1. Fig. 2 retains these otherwise inactive controls.

| Control | Fig. 1, 7-2 and 7-3 | Fig. 2, 7-4 | Reading or assumption |
|---|---|---|---|
| VCO1 waveform. | Pulse. | Pulse. | Fig. 1 shows a square pulse; Fig. 2 is unmarked. |
| VCO1 pulse width. | 0. | 0. | Fig. 1 has a low-position pointer; Fig. 2 is unmarked. |
| VCO1 scale. | 8′, two ladder sections. | 8′, two ladder sections. | Fig. 1 marks 8′; Fig. 2 is unmarked. |
| VCO2 waveform. | Square. | Square. | The square contact grounds the comparator reference; Fig. 2 is unmarked. |
| VCO2 PITCH. | 0.5. | 0.5. | Fig. 1 marks bipolar 0; Fig. 2 is unmarked. |
| VCO2 scale. | 8′, four ladder sections. | 8′, four ladder sections. | Fig. 1 marks 8′; Fig. 2 is unmarked. |
| VCO1 level. | 1 for VCO1 and keyboard; 0 for VCO2. | 0. | Fig. 1 leaves the levels unmarked; audibility and 7-2's VCO2 instruction set them. |
| VCO2 level. | 0 for VCO1 and keyboard; 1 for VCO2. | 0. | 7-2 specifies 0 and 10 for the VCO2 procedure; 7-4 specifies both 0. |
| Portamento. | 0. | 0. | Fig. 1 marks 0; Fig. 2 is unmarked. |
| Master tune. | 0.5. | 0.5. | Fig. 1 marks bipolar 0; Fig. 2 is unmarked. |
| Pitch MG/T.EXT depth. | 0. | 0. | Fig. 1 marks 0; Fig. 2 is unmarked. |
| Pitch EG1/EXT depth. | 0. | 0. | Fig. 1 marks 0; Fig. 2 is unmarked. |
| High-pass cutoff. | 0. | 0.5. | Fig. 1 is unmarked; normal-setting text supplies 0. Fig. 2 marks 5. |
| Low-pass cutoff. | 1. | 0.5. | The figures mark 10 and 5, respectively. |
| High-pass peak. | 0. | 1 for HP; 0 for LP. | The text's separate procedures override Fig. 2's two drawn 10s. |
| Low-pass peak. | 0. | 0 for HP; 1 for LP. | The text's separate procedures override Fig. 2's two drawn 10s. |
| High-pass MG/T.EXT depth. | 0. | 0. | Both figures mark 0. |
| High-pass EG2/EXT depth. | 0. | 0. | Both figures mark 0. |
| Low-pass MG/T.EXT depth. | 0. | 0. | Both figures mark 0. |
| Low-pass EG2/EXT depth. | 0. | 0. | Both figures mark 0. |
| EG1 delay, attack and release. | 0, 0 and 0. | 0, 0 and 0. | Unmarked; the normal-setting text supplies 0. |
| EG2 hold, attack and decay. | 0, 0 and 0. | 0, 0 and 0. | Both figures mark 0. |
| EG2 sustain and release. | 1 and 0. | 1 and 0. | Both figures mark 10 and 0. |
| MG waveform/shape and frequency. | 0 and 0. | 0 and 0. | Unmarked; the normal-setting text supplies 0. |
| Main volume. | 1. | 1. | Both figures mark 10. |
| Wheel and button. | 0 and released. | 0 and released. | Unmarked and inactive in the current connected voice. |
| ESP signal level, low cut, high cut, CV adjust and threshold. | All 0. | All 0. | Unmarked, unpatched and outside the voice. |

There are no patch cables. D29 includes the twelve voice sections and the
modulation VCA, whose input loads EG1. The ideal +15 V, -15 V and +18 V rails
and the drawn main-output/phones input loads remain present. Noise, sample
and hold, wheel and ESP remain outside the plain voice.

## Targets and method

The manual labels the four C keys by their order across the keyboard. This run
assumes the archive's concert-C convention at 8′: the labels C-1, C-2, C-3 and
C-4 correspond to scientific C3, C4, C5 and C6. Their targets are 130.812783,
261.625565, 523.251131 and 1046.502261 Hz in equal temperament at A = 440 Hz.
The manual does not give these absolute frequencies or scientific octave names;
this is an assumption, not an authenticated WT-10A octave indication. The
midpoint circuit's highest key measures 1132.722571 Hz; the much lower
scientific-C1-to-C4 interpretation would require a separate octave assumption.

`ms20-lab calibrate all <absolute-output-directory>` implements 7-2 for VCO1,
then VCO2, then 7-3. It repeats that sequence until all four Cs at 8′ meet
±2 cents and all successive CV halvings meet 0.1 percent, with a confirming
whole pass, including both filter adjustments, that leaves every position
unchanged. A first-pass pitch
range miss with the unadjusted keyboard is recorded provisionally; 7-3 is
performed and 7-2 retried before declaring an adjustment unreachable. Step
7-4 sets both filters to 500 Hz ±1 Hz. Step 7-2e then measures every C on
every available scale beside its ±10 cent check; a miss is a finding, not
a failed calibration, under D37. VCO1's scales
are 32′, 16′, 8′ and 4′; VCO2's drawn scales are 16′, 8′, 4′ and 2′.

The high and low 8′ adjustments use a secant on electrical position; an
escaped secant brackets a bisection with measured endpoints. The paired
solve then minimises the largest absolute error divided by its own manual
bound. After the manual's keyboard procedure, it holds the selected VCO high
screw fixed and varies that VCO's low screw with keyboard null VR3. Its
constraints are all four Cs at 8′ and all
three successive keyboard halvings. A bounded linear programme uses
circuit-measured finite differences of both screws, and every proposed
position is measured again. The other scales are absent from the adjustment
constraints. A linear prediction alone cannot establish physical feasibility.
The travel limits remain electrical fractions 0 through 1.

Every evaluation uses the shared note code: `voice::deck_for_duration` and
`voice::run_cached`, the lab's Gear order 2, default tolerances and 2 µs
maximum step. The cache key covers the deck, analysis duration, ngspice
version and machine. Its per-deck lock prevents duplicate writers. Cache
reads repeat D31's exact ordered homotopy gate and the complete transient
guards. The executable must exist even for a cache read. The kit owns the
four machine-wide slots and the shared timing lock. Heavy work runs on
omarchy at nice 19 and idle I/O, with four Cargo build jobs.
The original 1200 CPU-second allowance interrupted VCO2's highest 2-foot C.
That same note is repeated with a 3600 CPU-second allowance; the deck, solver,
measurement window and gates are unchanged. An incomplete note is not cached.

D28 holds previous key 24 through 20 ms of transient, so the capacitor can
acquire through its own JFET even if the operating point found the other
stable state. Release completes at 20.010 ms. The requested key is pressed
after another 50 ms or twelve nominal previous-note cycles, whichever is
longer. At 8′ it starts at 70.010 ms; VCO1 at 32′ starts at 111.744 ms.
Every run requires both actual VCO periods and both released envelopes to
pass `measurements::readiness` after release and before the press. Keyboard
voltage is measured 30 to 40 ms after the requested press and must remain
positive and within 0.1 percent of its mean throughout that window.

Pitch comes from interpolated rising midpoint crossings of SIGNAL OUT over
at least twenty complete cycles, after the press, 750 ms of settling, and another ten nominal cycles or
50 ms, whichever is longer. The first low-C trace had a
steady VCO period but a 0.942 percent main-output period spread: EG2 fell from
1.158 V to 0.700 V during its early window. That trace is rejected; the later
window retains the same 0.1 percent maximum period spread check. Before the
requested press, each run also enforces the lab's ten steady previous-note cycles
and both released envelopes' settling through `measurements::readiness`.
The period window ends at the validated trace's actual final timestamp: the
lab's twelve-place scientific time formatting rounded one requested endpoint
down by 2.85 × 10⁻¹⁴ s. Complete voice coverage retains its existing 1 ps bound;
no shortened note is accepted to work around the rounding.
At 32′ the main output has a secondary lobe that crosses its midpoint twice
per fundamental period. The raw midpoint intervals alternate near 8.103 ms
and 22.264 ms, despite a steady 30.367 ms VCO period and settled EG2. If
midpoint crossings outnumber dominant-lobe crossings, or fail the period
spread check, a Schmitt crossing arms below 25 percent of the full excursion
and fires above 75 percent. The twenty-cycle and 0.1 percent checks still
apply. The measurement records which crossing method was used.
Missing tools, vectors, time coverage, coarse steps, NaN, silence and too few
cycles fail. Keyboard step 7-3b follows successive halving, as 7-3c requires,
instead of the conflicting C-2/C-4 wording described in carryover question 7.
Filters are measured at the main output rather than the manual's PHONES jack;
both carry the same self-oscillation. Their acceptance is 500 Hz ±1 Hz.

## Supply, 7-1

The separate [power block](power.md) already checks positive and negative
ripple against the manual's 2 mV peak-to-peak maximum. Its maximum regulated
ripple is 0.255 mV peak to peak, with +15.002 V and -15.003 V outputs at the
documented proxy loads, 50 and 60 Hz, and both readings of C23. No supply
simulation is inserted into the voice.

## Earlier attempts, before D35 and D37

The committed solver starts at `Trims::MIDPOINT`. The initial checks and
adjustments are recorded in `target/calibration-full/measurements.jsonl`,
with the partial/final result in `result.json`. The rawfiles, netlists and
simulator logs remain under its hashed `cache/` on omarchy.

At unadjusted midpoints, the earlier direct held-key baseline gave C-1 KBD CV
OUT 1.046051829 V. The corrected previous-note baseline gives C-2 2.094121555 V.
The earlier direct held C-4 VCO1 output is 1132.722571 Hz over 26 cycles, with
maximum relative period spread 0.000493965 and output swing 0.262729 V. These
startup configurations differ and are not a halving acceptance check.

The corrected previous-note baseline, measured after the actual EG2 decay,
gives the following midpoint values in the ordered run.

| Measurement | Midpoint value | Target |
|---|---|---|
| VCO1 C-1. | 141.838067 Hz. | 130.812783 Hz. |
| VCO1 C-4. | 1132.740345 Hz. | 1046.502261 Hz. |
| VCO2 C-1. | 145.965211 Hz. | 130.812783 Hz. |
| VCO2 C-4. | 1165.124557 Hz. | 1046.502261 Hz. |
| C-1 KBD CV OUT. | 1.046053962 V. | Half of C-2. |
| C-2 KBD CV OUT. | 2.094121555 V. | Half of C-3. |
| C-3 KBD CV OUT. | 4.191404473 V. | Half of C-4. |
| C-4 KBD CV OUT. | 8.379586334 V. | No absolute-voltage target in 7-3. |

The midpoint halving relative errors, from low to high, are −0.000961564,
−0.000754249 and +0.000384579. All are inside the specified 0.1 percent bound;
the low pair uses 96.16 percent of it. These tolerances admit nonzero errors.

After the first pitch/keyboard pass, both VCOs meet all four 8′ targets.
The keyboard screws remain at 0.5: their largest halving error is 0.0960852
percent. VR1 is 0.17094121594283512 and VR2 is 0.30824434703931314. These are
rejected candidate positions: the lowest-scale check below exceeds its tolerance.

| Key | VCO1 output | VCO1 error | VCO2 output | VCO2 error |
|---|---|---|---|---|
| C-1. | 130.810504 Hz. | −0.030152 cents. | 130.793968 Hz. | −0.249015 cents. |
| C-2. | 261.750302 Hz. | +0.825213 cents. | 261.720738 Hz. | +0.629666 cents. |
| C-3. | 523.660257 Hz. | +1.353111 cents. | 523.619344 Hz. | +1.217848 cents. |
| C-4. | 1046.393376 Hz. | −0.180139 cents. | 1046.510992 Hz. | +0.014443 cents. |

Each reading covers 23 cycles. The largest relative period spread is
0.000259645. VR6 is 0.06254595363555897 and VR5 is 0.2221656354273393.

Entering 7-4 with the pitch adjustments made and both filter screws at 0.5,
the high-pass output is 789.794623 Hz over 37 cycles. Its six evaluations
finish at VR7 fraction 0.37928061707257466, with 500.057970 Hz over 23 cycles,
period spread 0.000001617 and output swing 0.049906 V. This is inside ±1 Hz.
The low-pass starts at 787.576659 Hz, after the high-pass adjustment. Its six
evaluations finish at VR8 fraction 0.38037253712937785, with 500.055445 Hz over
23 cycles, period spread 0.000001836 and output swing 0.073839 V. Both filter
adjustments meet ±1 Hz.

The original executable was stopped at its first 32′ probe after both filter
adjustments completed, because its 50 ms lead-in could not satisfy ten previous
cycles at that scale. Only the worker's verified ngspice child was terminated.
The updated ordered run confirms unchanged positions in its second pass.
Its first scale check measures VCO1 C-1 at 32′ at 32.931327 Hz over 23 cycles,
or +12.034810 cents against 32.703196 Hz. This exceeds ±10 cents, so the
first endpoint-only trim pair is rejected. Its completed pitch/keyboard sequence
took two passes, with the second leaving every position unchanged. The later
attempt to satisfy both low-key tolerances stopped at a convergence failure.

## The stopped low/null adjustment

The joint low/null search holds VR1 at 0.17094121594283512, with the other
trims at their initial midpoints. The output measurements below are on
omarchy with the same Fig. 1 panel and unchanged lab solver constants.

| VR2 fraction | C-1 at 8′ | Error against 130.812783 Hz | C-1 at 32′ | Error against 32.703196 Hz |
|---|---|---|---|---|
| 0.5. | 131.029179 Hz. | +2.861513 cents. | 32.989456 Hz. | +15.088057 cents. |
| 0.6. | 131.142170 Hz. | +4.353783 cents. | 33.019302 Hz. | +16.653621 cents. |
| 0.2741598953537886. | 130.768155 Hz. | −0.590718 cents. | 32.920244 Hz. | +11.452088 cents. |
| 0. | 130.353758 Hz. | −6.085618 cents. | 32.810531 Hz. | +5.672783 cents. |
| 1. | 131.706530 Hz. | +11.788019 cents. | 33.168488 Hz. | +24.457977 cents. |
| 0.25. | 130.737338 Hz. | −0.998757 cents. | 32.912100 Hz. | +11.023766 cents. |
| 0.125. | 130.565560 Hz. | −3.274949 cents. | 32.866554 Hz. | +8.626314 cents. |
| 0.1875. | 130.655761 Hz. | −2.079342 cents. | Rejected operating point. | Not measured. |

At VR2 fraction 0.1875 on the 32′ panel, dynamic gmin, true gmin and source
stepping all fail. The simulator then reports a successful transient operating
point, but its initial keyboard storage is −95.2349 µV and KBD CV OUT is
−26.6767 µV, despite the held previous key 24. The kit rejects the three
homotopy warnings; this trace is not a valid frequency measurement. Its
netlist and log are in
`target/calibration-full/cache/aa0972ea1de920f1ac01241d03a22419e4707697691fe827e0f2ecae84583e5c/`.

The feasibility of alternate trim pairs remains unproved. Changing the lab
solver or device cards is outside this worker's scope and belongs to the
parallel convergence study. No further adjustment experiments were run.
The other scales remain unmeasured; there is no complete factory calibration.
`Trims::default()` still returns `Trims::MIDPOINT`, and the frozen archive
overrides in `voice::Setup::default()` remain. A successful calibration must
replace those overrides when adopting its factory constants.

`calibration_period_requires_twenty_steady_output_cycles_and_valid_complete_data`,
`calibration_output_period_rejects_secondary_lobe_crossings_without_relaxing_steadiness`,
`electrical_trim_solver_fails_closed_and_finds_a_bracketed_target`,
`calibration_selects_the_existing_contact_without_changing_voice_parts_or_solver`
and `calibration_requires_the_tool_even_with_a_populated_cache` pass. These
test the measurement and solver gates, not completed factory adjustment.
`calibration_uses_the_validated_serialized_end_time_and_still_rejects_short_notes`
also passes. The calibration suite has seven passing ordinary tests, including
`joint_trim_solver_handles_coupled_constraints_and_complete_travel`, which
checks coupled algebraic constraints, full travel and nonfinite rejection.

`factory_adjustments_are_rederived_and_match_stored_trims` is ignored in the
ordinary suite because it reruns the full procedures from `Trims::MIDPOINT`.
It compares the result with the stored positions through circuit measurements:
each C at 8′ within 2 cents of the target and re-derived reading, successive CV
halving within 0.1 percent and the same difference from the re-derived ratios,
and both filters within 1 Hz of 500 Hz and the re-derived reading. It also
checks all stored octave settings to 10 cents. It was run once here with
`REQUIRE_NGSPICE=1` and the full calibration cache. It fails at 7-2, VCO1,
pass one, at the same rejected operating point, before reaching the stored
positions comparison: zero passed, one failed and six filtered out, in
218.16 seconds. Its output is `target/calibration-rederive.log`.

## Resumed with D28 to D32

The lead merged the revised note startup, log gate and device cards into
this branch. Calibration now calls the shared voice note builder and cached
runner. The previous key 24 is held to 20 ms; its release completes at
20.010 ms. Both VCOs and both envelopes must pass the note readiness gate
after release and before the requested calibration key. The requested key
uses its existing ladder contact; no circuit part or solver setting changes.

The first revised note found the former fallback state, near -95 microvolts,
and acquired 4.19454 V in the hold capacitor by 20 ms. It passed D31's exact
ordered homotopy gate and the released-start checks. The main output was
still growing through 600 ms, so the earlier window had only 17 complete
amplitude crossings. The bench now waits 750 ms plus ten nominal cycles
before measuring at least twenty cycles with the unchanged period guard.

The previous candidate was replayed with the revised shared note and cards.
These are complete output measurements, not isolated device comparisons.

| Key at 8 feet | VCO1 error | Change from earlier | VCO2 error | Change from earlier |
|---|---|---|---|---|
| C-1. | +0.517548 cents. | +0.547701 cents. | +0.310381 cents. | +0.559397 cents. |
| C-2. | +0.990422 cents. | +0.165209 cents. | +0.629491 cents. | -0.000174 cents. |
| C-3. | +1.218074 cents. | -0.135036 cents. | +0.978755 cents. | -0.239093 cents. |
| C-4. | -0.038620 cents. | +0.141519 cents. | +0.008488 cents. | -0.005956 cents. |

All eight measurements pass the unchanged 2 cent bound. Successive keyboard
halving errors are -0.0960894, -0.0753970 and +0.0384766 percent, all within
0.1 percent. The high-pass output is 500.034976 Hz, a change of -0.022993 Hz,
and still passes. The low-pass output is 501.372642 Hz, a change of
+1.317196 Hz; it needs retuning to meet the 1 Hz bound. The full confirmation
is `target/calibration-d32-confirm/confirmation.json`, made on omarchy.

The original candidate's lowest 32-foot C remains outside its bound at
+12.016219 cents. A joint VR1/VR2 step proposed VR1 fraction
0.1693754983766945 and VR2 fraction 0, predicting worst normalised error
0.630126. Actual 8-foot C-1 was -6.791970 cents, so that proposal failed.
A second proposal at VR1 0.16928623475260313 and VR2 0.20571254541283712
gave 8-foot C-1 about -2.52 cents while 32-foot C-1 passed at about
+9.48 cents. The first-order prediction was inaccurate over the large move;
the low screw's measured response changes with position. This search was
stopped in favour of the requested low-screw and keyboard-null pair.

The revised joint solve holds the VCO's high screw fixed and varies its low
screw with keyboard null VR3. Its constraints include every 8-foot C,
the lowest 32-foot C and all three successive keyboard halvings. It minimises
the largest tolerance-normalised residual using measured finite differences,
bounded by both screws' complete travel. Every proposal is measured again;
the remaining Cs and scales must also pass before acceptance. A failed
constraint on another scale is added to the next solve. A feasible linear
prediction is not a proof that the nonlinear circuit is feasible.

At VR1 0.1693754983766945, the first VR2/VR3 proposal is respectively
0.19142939756643734 and 0.432755978340706. Its measured 8-foot errors are
-1.575083, -0.399568, +0.319228 and -1.004120 cents; all pass. Its lowest
32-foot C is 32.900420 Hz, +10.409259 cents, and fails. The keyboard halving
errors at this pair are -0.062487, -0.058604 and +0.046863 percent, all passing.
The next finite-difference measurements were incomplete when the brief's
two-hour-on-one-failure limit was reached, at 12:37 UTC on 2026-10-07.
Only this worker's search and its simulator children were stopped, after
their exact command lines were checked. Every completed source note and
partial response is retained under `target/calibration-d32-joint` on omarchy;
`stopped.json` records the last fully measured pair and its constraints.

The travel limits have not been proved insufficient. The other Cs and scales
have not been accepted at this pair, so factory constants and the archive
override replacement remain unadopted. The ignored factory re-derivation
was not rerun after this resume. The required debug workspace test run with
`REQUIRE_NGSPICE=1` passed 109 tests with one ignored; its output is
`target/calibration-d32-final-tests.log`. Formatting and Clippy also passed.
