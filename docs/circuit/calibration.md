# The service manual's adjustments on the circuit

This is the calibration worker's record, on the Linux workstation with ngspice 47. The source
is `Korg_MS-20_Service_Manual.pdf`, section 7, PDF pages 13 and 14 (printed
pages 12 and 13). Its Fig. 1 and Fig. 2 were read at 150 dpi in crops
900 x 500 +110 +1000 and 900 x 520 +90 +480, respectively. The source and its
hash are in [sources/manifest.tsv](sources/manifest.tsv); no file was downloaded.
The TR-808's calibration record and decision D14 provide the method precedent.

D37 distinguishes the 8-foot and keyboard adjustments from the other-scale
checks. The D35/D37 measurements below precede D38 and are historical.
The D38 confirmation at loose settings failed the previous-note guard.
The current pitch and keyboard positions come from the D48 two-group
procedure below. D37's filter positions remain in place; section 7-4 has
not been run in this continuation.

## Pitch adjustments on the block chain, D48

The calibration-2 worker uses D48's two-group procedure on the Linux workstation with
ngspice 47. D47 was accepted by the owner on 2026-11-04, as the current
`main` decision record states. The panel, screw mapping, concert-C octave
assumption, adjustment bounds and D37's distinction between adjustment and
scale checks below still apply. This does not approve the block chain's
unresolved native pitch-load fixture or the full voice as a reference.

`ms20-lab calibrate pitch-chain <absolute-output-directory>` starts from
`Trims::MIDPOINT`. It retains the first calibration's numerical procedure:
VCO1 high and low, VCO2 high and low, keyboard halving, then the paired
8-foot and keyboard constraints, repeated until a whole pass moves no screw.
The other scales are measured afterwards and never enter the adjustment
constraints. Section 7-4 is not run; it awaits the filter group. Section 7-1
remains the separate supply check below.

Every note, including a keyboard-voltage note, runs control at L1 (Gear
order 2, reltol 1e-3, trtol 7 and a 2 us maximum step) and oscillators at L3
(Gear order 2, reltol 1e-4, trtol 1 and a 2 us maximum step). Control is
replayed on D46's 100 kHz centered interval-average grid. Both groups use
the block chain's existing sections, loads, runner and hash-addressed cache.
A keyboard screw changes the control deck and its cache identity; oscillator
screws alone can reuse that control trace. The test
`keyboard_trim_changes_invalidate_control_decks_but_vco_screws_reuse_them`
enforces this distinction.

Both groups must pass `block_chain::readiness`: the released envelopes and
both previous-note oscillators, with the unchanged ten-cycle 0.1 percent
period-spread and adjacent-cycle limits. A rejected note stops the serial
calibration measurements. Each complete run retains its start-guard result.
Missing tools, nonfinite data, short coverage and unaccepted simulator logs
still fail. The kit's four shared slots and shared timing lock govern these
runs on a busy Linux workstation; the former load-24 veto is removed under D48's explicit
instruction to share the slots without waiting for other workers. Builds
and simulations run at nice 19, idle I/O and four Cargo jobs, with the
dedicated target directory `~/.cache/ms20-target-calibration-2`.

Pitch is measured at the native mixer output `mixed`, with only the selected
oscillator audible. The frequency helper calls this vector `signal_output`;
neither filters nor the output group are simulated. Its measurement starts
60 ms after the requested press, as the block chain does, followed by another
ten nominal cycles or 50 ms, whichever is longer. It spans at least twenty
complete cycles and keeps the 0.1 percent period-spread guard. The former
750 ms filter/output settling interval is specific to the whole-voice path.
Keyboard voltage still uses 30 to 40 ms after the requested press.

### The first attempt's endpoint mismatch

The first ignored re-derivation, on implementation `d98b223`, accepted these
midpoint readings before any adjustment. Each has 25 complete output cycles;
the targets are the same assumed 8-foot concert-C frequencies used below.

| VCO and key | Target | Mixer output | Error |
|---|---|---|---|
| VCO1, C-1. | 130.812783 Hz. | 142.417975 Hz. | +147.153261 cents. |
| VCO1, C-4. | 1046.502261 Hz. | 1135.175434 Hz. | +140.807814 cents. |
| VCO2, C-4. | 1046.502261 Hz. | 1170.274256 Hz. | +193.525487 cents. |

The largest previous-note period deviation among those three notes is
0.007511 percent; the largest adjacent-cycle change is 0.009373 percent.
Both are below 0.1 percent. Thus these L3 notes pass the start guard that
blocked D41; they are unadjusted baselines, not calibrated pitches.

The VCO2 C-1 run then reports `Timestep too small` at 389.923 ms, naming
`j_vco2_q8`, and is rejected. Its partial trace reaches exactly the original
requested duration, 0.38992343744205726 s. Both replay sources end there, but
the shared runner's twelve-place `tran` command asks for 0.3899234374421 s,
another 42.743586 femtoseconds. No pitch from that failed log is accepted.
No screw moved, and no keyboard adjustment or scale check was reached.
The ignored test exits 101 after 1959.75 s: 0 passed, 1 failed and 12 filtered
out. Its log is `target/calibration-2-rederive-test.log`; its original result
and measurements are retained as `target/calibration-2/before-endpoint-fix-*`.

Commit `3a54846` makes new calibration replay endpoints use the same
serialized duration as `tran`. Complete old caches are revalidated and reused.
An old failed identity remains blocked unless its evidence reaches the exact
requested endpoint, reports a timestep failure and has this positive rounded
stop gap within the existing 1 ps coverage bound. The original failed identity
is retained; its corrected endpoint has a different deck and duration hash.
No solver rung, physical part, card, start guard or data tolerance changes.
`calibration_stop_matches_replay_and_only_identified_endpoint_failures_are_retried`
passes and checks endpoint agreement, complete-cache reuse and refusal to
reclassify an earlier collapse or another diagnostic. The correction's native
validation was interrupted by the stop below; it is not claimed to pass.

### The workspace gate stops this task

The required debug workspace run on `d98b223` ends with 114 passed, 2 failed
and 1 ignored. Both failures are in `tests/patches.rs`:
`cached_patch_gate_rechecks_deck_log_native_vectors_measurements_and_tool`
and `every_manual_patch_joins_and_converges_for_25_ms_with_the_d28_start`.
Each reports `patch gate requires host load below 24`, before the relevant
simulation. The log is `target/calibration-2-workspace-tests.log`. Cargo's
default fail-fast behaviour leaves the subsequent test binaries unrun.

The worker treated a change to that separate patch workflow as outside this
pitch brief, and stopped under its scope rule. The patch code is untouched.
No new calibration experiment was started after that finding. The corrected
ignored-test attempt had revalidated the same three cached baseline pitches
and was running VCO2 C-1 when stopped. The driver and its simulator were
terminated by exact PIDs after their command lines were read separately.
Its interrupted cache is marked `terminated.json`, rather than complete or
a numerical failure. Its log is
`target/calibration-2-rederive-serialized-test.log`; it has no passing test
result and does not establish that the endpoint correction completes natively.

No high or low screw was adjusted, and 7-3's keyboard adjustments were not
reached. No new trim solution or claim of insufficient screw travel is made.
`Trims::FACTORY` retains the D37 positions below; the midpoint candidate was
never adopted. The three accepted midpoint readings are baseline measurements.
The following table records every unrun post-adjustment scale check explicitly.

| VCO | Scale | C-1 | C-2 | C-3 | C-4 | Manual check |
|---|---|---|---|---|---|---|
| VCO1. | 32 feet. | Not run. | Not run. | Not run. | Not run. | ±10 cents. |
| VCO1. | 16 feet. | Not run. | Not run. | Not run. | Not run. | ±10 cents. |
| VCO1. | 8 feet. | Not run. | Not run. | Not run. | Not run. | ±10 cents. |
| VCO1. | 4 feet. | Not run. | Not run. | Not run. | Not run. | ±10 cents. |
| VCO2. | 16 feet. | Not run. | Not run. | Not run. | Not run. | ±10 cents. |
| VCO2. | 8 feet. | Not run. | Not run. | Not run. | Not run. | ±10 cents. |
| VCO2. | 4 feet. | Not run. | Not run. | Not run. | Not run. | ±10 cents. |
| VCO2. | 2 feet. | Not run. | Not run. | Not run. | Not run. | ±10 cents. |

Sections 7-2 and 7-3 remain incomplete; 7-4 was not run, pending the filter
group. On `3a54846`, the endpoint regression, `cargo fmt --all -- --check`
and `cargo clippy --offline --workspace --all-targets -- -D warnings` pass.
The ordinary calibration tests passed in the workspace run; the explicitly
run slow test's first failure and subsequent interruption are separate results.
The complete workspace suite has not passed on the final code. Compact
evidence is in [calibration-2-evidence.json](../work/calibration-2-evidence.json),
and the worker's report is [calibration-2-report.md](../work/calibration-2-report.md).

### Lead-authorized resumption on 2026-11-04

The lead accepts the identified endpoint correction in `3a54846` and permits
the interrupted VCO2 C-1 note to run again, with a fresh stop-rule count.
The two patch tests' load guard is correct and remains unchanged. The resumed
workspace command skips exactly those two named tests, which are not run
because of the load guard, so that every later test binary can run.

The corrected VCO2 C-1 note completes at exactly 0.3899234374421 s and passes
both start guards. Its mixer output is 146.762548065 Hz at midpoints over
26 complete cycles, with 0.001464 percent period spread. The previous-note
VCO1 period deviation and adjacent-cycle change are 0.001287 and 0.001530
percent; VCO2's are 0.004454 and 0.004001 percent. Every spread remains below
the unchanged 0.1 percent bound. Thus the accepted endpoint correction is
now validated natively. The original failed and interrupted records remain
retained, and no screw has yet been adjusted at this checkpoint.

The resumed procedure uses the existing complete caches. Its log is
`target/calibration-2-rederive-resume.log`; the workspace log is
`target/calibration-2-workspace-resume.log`. Evidence for the corrected note
is in [calibration-2-resume-evidence.json](../work/calibration-2-resume-evidence.json).

The complete resumed baseline uses electrical midpoints. All four endpoint
pitches pass the native measurement and start guards, while remaining above
their tuning targets. The middle Cs' pitch baselines are not measured here.

| VCO | Key at 8 feet | Target | Mixer output | Error |
|---|---|---|---|---|
| VCO1. | C-1. | 130.812783 Hz. | 142.417975 Hz. | +147.153261 cents. |
| VCO1. | C-4. | 1046.502261 Hz. | 1135.175434 Hz. | +140.807814 cents. |
| VCO2. | C-1. | 130.812783 Hz. | 146.762548 Hz. | +199.176401 cents. |
| VCO2. | C-4. | 1046.502261 Hz. | 1170.274256 Hz. | +193.525487 cents. |

| Key | Midpoint KBD CV OUT | Successive-half error | Bound |
|---|---|---|---|
| C-1. | 1.046053959762 V. | -0.096156 percent. | ±0.1 percent. |
| C-2. | 2.094121552509 V. | -0.075425 percent. | ±0.1 percent. |
| C-3. | 4.191404469947 V. | +0.038458 percent. | ±0.1 percent. |
| C-4. | 8.379586329380 V. | No absolute-voltage target. | Not specified. |

All three midpoint halvings meet their bound. Section 7-2's ordered high and
low screw adjustments follow this baseline, before 7-3 and the joint checks.

The lead-prescribed resumed debug workspace check passes on the unchanged
source from `3a54846`: 163 passed, 0 failed, 1 ignored and 2 filtered out.
Every later test binary and the doc tests run. The two tests not run because
of their load guard are
`cached_patch_gate_rechecks_deck_log_native_vectors_measurements_and_tool`
and `every_manual_patch_joins_and_converges_for_25_ms_with_the_d28_start`.
The command uses `REQUIRE_NGSPICE=1 cargo test --offline --workspace` followed
by `-- --skip` for each exact name. This ordinary suite result is separate
from the slow re-derivation that is still running.

The first VCO1 high/low pair uses VR1 at 0.16177672336273563 and VR2 at
0.09122110073417655. Its C-1 is 130.755158614 Hz (-0.762790 cents), and its
C-4 is 1046.056430757 Hz (-0.737697 cents). Both endpoints meet ±2 cents at
these provisional positions. VCO2, the keyboard procedure and all four Cs
still have to be checked before a confirming unchanged pass or adoption.

The first VCO2 pair uses VR6 at 0.045931389071339764 and VR5 at
0.0853540621061285. Its C-1 is 130.748312563 Hz (-0.853436 cents), and its
C-4 is 1046.448233275 Hz (-0.089381 cents). Both endpoints meet ±2 cents.
These positions also remain provisional while 7-3 and all four Cs are checked.

The first 7-3 pass leaves VR4 and VR3 at 0.5. With both VCO pairs adjusted,
all four keyboard voltages and the three half errors are identical to the
midpoint baseline above. Both groups' guards pass at these current positions.
The four-C checks and confirming whole pass remain pending at this checkpoint.

The first complete four-C check of VCO1, after both endpoint pairs and 7-3,
gives errors of -0.761648, +1.473128, +2.066889 and -0.717885 cents for
C-1 through C-4. Each note passes its start and output steadiness guards.
C-3 exceeds the unchanged 2-cent bound, so the existing paired low-screw and
keyboard-null solve continues with all four Cs and all three half constraints.
This is an adjustment in progress, with no new factory positions adopted.

The first paired step measures both screws' responses at all four Cs and
all three halvings. Its bounded linear prediction proposes VR2 at its
electrical endpoint (computed fraction 1.3877787807814457e-17) and VR3 at
0.45282399331238754. The predicted largest error divided by its own bound
is 0.897181639, below 1. This is not a physical acceptance: the candidate's
complete native notes and all seven constraints still have to pass.

The first paired candidate completes all native measurements. Its C-1 through
C-4 errors are -2.057938, +0.819072, +1.730437 and -0.895789 cents. All
start and output guards pass, and all three keyboard halvings meet 0.1 percent.
C-1 remains outside ±2 cents, so this candidate is rejected. The inherited
measured finite-difference iteration continues with these native residuals;
no tolerance, guard or solver setting changes.

The second paired step completes the fresh finite-difference notes and all
three halving responses for each screw. It proposes VR2 at
0.03423242149996813 and VR3 at 0.482733340726496, with predicted worst
normalized error 0.875506205. The complete native validation remains pending;
this prediction alone does not accept a trim solution.

### The required two-hour stop

The first four-C miss was observed at 19:55:02 UTC on 2026-11-04. It
remained unresolved at 21:55 UTC, so the worker stopped under the brief's
two-hour rule. The second candidate's C-4 control trace completed and passed
its guard, but its oscillator note was unfinished. No pitch from that note
is accepted. The driver and its simulator were terminated by exact PIDs
after their command lines were read separately. The interrupted cache is
marked `terminated.json`, rather than a numerical failure or a completed run.

The resumption records no new simulator failure or rejected start guard.
The first candidate's measured C-1 miss and the second candidate's pending
validation establish no completed solution; they do not demonstrate
insufficient screw travel. The confirming unchanged pass was not reached.
All 32 post-adjustment scale checks in the D48 table above remain not run.
Section 7-4 was not run, as directed. `Trims::FACTORY` retains the historical
D37 positions, which this attempt does not confirm.

The slow test was interrupted with SIGTERM; Cargo exits 101 and no passing
re-derivation is claimed. The separate prescribed workspace check above
passes, and formatting and Clippy pass. Source files remain unchanged since
`3a54846`. The complete measured steps and stop record are retained in
[calibration-2-resume-evidence.json](../work/calibration-2-resume-evidence.json).
No additional experiment was started after the stop.

### Continuation with travel and candidate limits

The lead clarified that a measured iteration closing in on its targets is
progress, rather than a failure triggering the two-hour rule. The second
proposal resumes as the first of at most four further native VCO1 candidates.
A new candidate requiring any trim at or within 0.02 of either endpoint,
or beyond its travel, stops before its notes run. The existing two completed
historical candidates are replayed from their caches before those limits
activate at the explicitly authorised second proposal. Sensitivity probes
measure the screw responses; the cap counts the resulting candidate positions.

The optional `pitch-candidate-limits.json` in the calibration root selects
the resume position and named cached predecessors. `pitch-candidates.json`
retains candidate positions, all four pitch errors, all three half errors,
and a finding that blocks further automatic replay. The count survives a
restart. The tests `resumed_candidates_stop_before_end_travel_and_keep_the_budget_across_restarts`
and `resume_marker_accepts_only_named_cached_history_and_round_trips_real_positions`
enforce these limits and reject incomplete or nonfinite candidate readings.
No solver setting, physical part, start guard or manual tolerance changes.

| Stage | VR1, VCO1 high | VR2, VCO1 low | VR6, VCO2 high | VR5, VCO2 low | VR4, keyboard ratio | VR3, keyboard null |
|---|---|---|---|---|---|---|
| D37 adopted joint solution. | 0.169375498376694. | 0.191429397566437. | 0.062545953635559. | 0.222165635427339. | 0.5. | 0.432755978340706. |
| Electrical midpoints. | 0.5. | 0.5. | 0.5. | 0.5. | 0.5. | 0.5. |
| First VCO1 endpoint pair. | 0.161776723362736. | 0.0912211007341766. | 0.5. | 0.5. | 0.5. | 0.5. |
| First VCO2 endpoint pair and keyboard pass. | 0.161776723362736. | 0.0912211007341766. | 0.0459313890713398. | 0.0853540621061285. | 0.5. | 0.5. |
| First joint candidate, rejected. | 0.161776723362736. | 1.38777878078145e-17. | 0.0459313890713398. | 0.0853540621061285. | 0.5. | 0.452823993312388. |
| Second proposal; further candidate 1. | 0.161776723362736. | 0.0342324214999681. | 0.0459313890713398. | 0.0853540621061285. | 0.5. | 0.482733340726496. |

The other eight trims stay at 0.5 throughout the current candidate path.
D37 retained filter positions VR7 = 0.37928061707257466 and
VR8 = 0.38037253712937785; its other six trims were 0.5. These filters
are outside this continuation. D37 labels 0.1694 as VR1, with VR2 at 0.1914.
Its historical VCO1 32-foot errors for C-1 through C-4 are +10.408412,
+6.599788, +4.802999 and +2.408862 cents. The lowest C is outside the
10-cent scale check. Those whole-voice readings precede D38; no current
32-foot result or conclusion about insufficient trim travel is inferred.
Full positions are retained in [calibration-2-bounded-evidence.json](../work/calibration-2-bounded-evidence.json).

The debug workspace check on the bounded-run source (`a905cee`) passes:
165 passed, 0 failed, 1 ignored and 2 filtered out. All later test binaries
and both doc-test binaries run. The same two named patch tests remain not
run because of their load guard; patch code and its guard are unchanged.
Formatting, Clippy and both candidate-limit tests pass. The ignored native
re-derivation remains a separate running test at this checkpoint.

The following table distinguishes the native pitch readings from complete
candidate acceptance. Pending cells have no accepted reading. The current
partial row uses the accepted per-note log entries (frequency printed to
nine fractional decimal places); the complete native vectors remain cached.

| Candidate | C-1 error | C-2 error | C-3 error | C-4 error | Three halving errors, percent | Acceptance |
|---|---|---|---|---|---|---|
| First joint candidate, historical. | -2.057938 cents. | +0.819072 cents. | +1.730437 cents. | -0.895789 cents. | -0.072647, -0.063680, +0.044326. | Rejected at C-1. |
| Second proposal, further candidate 1. | -1.739418 cents. | +0.984217 cents. | +1.817955 cents. | -0.848551 cents. | -0.087565, -0.071133, +0.040602. | VCO1 targets met. |

Further candidate 1 completes every VCO1 adjustment constraint. Its four
Cs stay within ±2 cents and all three native halvings within 0.1 percent.
VR2 is 0.03423242149996813 and VR3 is 0.482733340726496; every trim
remains farther than 0.02 from either endpoint. The VCO1 solve uses one
of the four allowed further candidates. VCO2's four Cs at these keyboard
settings and the unchanged whole pass remain to be checked before adoption.

The complete ordered sequence finishes in two whole passes from midpoints.
The second pass moves no screw. Every 8-foot C and all three halvings pass
at the positions in further candidate 1; VCO2 needs no new joint proposal.
The step 7-2e scale checks run next and do not enter the adjustment solve.

| VCO at 8 feet | C-1 error | C-2 error | C-3 error | C-4 error | Bound |
|---|---|---|---|---|---|
| VCO1. | -1.739418 cents. | +0.984217 cents. | +1.817955 cents. | -0.848551 cents. | ±2 cents. |
| VCO2. | -0.556628 cents. | +0.948927 cents. | +1.692647 cents. | -0.044469 cents. | ±2 cents. |

The three relative half errors are -0.087565, -0.071133 and +0.040602
percent, each inside ±0.1 percent. The accepted positions remain outside
the 0.02 endpoint bands. Factory adoption and the ignored-test pass remain
pending until the scale procedure completes.

### Current step 7-2e and the factory handoff

The native derivation completes all 32 scale readings. Every start guard
and output steadiness check passes; the largest output period spread is
0.017212 percent against 0.1 percent. There are 31 readings inside
±10 cents and one outside. Under D37 this is a tracking finding, independent
of the accepted 8-foot adjustments. No other-scale reading is used to
adjust a screw.

| VCO | Scale | Key | Target | Mixer output | Error | Period spread | Check |
|---|---|---|---|---|---|---|---|
| VCO1. | 32 feet. | C-1. | 32.703196 Hz. | 32.901432136 Hz. | +10.462517 cents. | 0.000583 percent. | Outside ±10 cents. |
| VCO1. | 32 feet. | C-2. | 65.406391 Hz. | 65.733331050 Hz. | +8.632173 cents. | 0.000573 percent. | Inside ±10 cents. |
| VCO1. | 32 feet. | C-3. | 130.812783 Hz. | 131.393233343 Hz. | +7.664947 cents. | 0.000572 percent. | Inside ±10 cents. |
| VCO1. | 32 feet. | C-4. | 261.625565 Hz. | 262.426515961 Hz. | +5.291971 cents. | 0.000766 percent. | Inside ±10 cents. |
| VCO1. | 16 feet. | C-1. | 65.406391 Hz. | 65.517579671 Hz. | +2.940533 cents. | 0.000974 percent. | Inside ±10 cents. |
| VCO1. | 16 feet. | C-2. | 130.812783 Hz. | 131.129655270 Hz. | +4.188561 cents. | 0.000665 percent. | Inside ±10 cents. |
| VCO1. | 16 feet. | C-3. | 261.625565 Hz. | 262.333482622 Hz. | +4.678119 cents. | 0.000496 percent. | Inside ±10 cents. |
| VCO1. | 16 feet. | C-4. | 523.251131 Hz. | 524.052204557 Hz. | +2.648415 cents. | 0.001234 percent. | Inside ±10 cents. |
| VCO1. | 8 feet. | C-1. | 130.812783 Hz. | 130.681417520 Hz. | -1.739418 cents. | 0.000575 percent. | Inside ±10 cents. |
| VCO1. | 8 feet. | C-2. | 261.625565 Hz. | 261.774343289 Hz. | +0.984217 cents. | 0.000774 percent. | Inside ±10 cents. |
| VCO1. | 8 feet. | C-3. | 523.251131 Hz. | 523.800880893 Hz. | +1.817955 cents. | 0.000962 percent. | Inside ±10 cents. |
| VCO1. | 8 feet. | C-4. | 1046.502261 Hz. | 1045.989451670 Hz. | -0.848551 cents. | 0.002361 percent. | Inside ±10 cents. |
| VCO1. | 4 feet. | C-1. | 261.625565 Hz. | 260.814052679 Hz. | -5.378303 cents. | 0.001046 percent. | Inside ±10 cents. |
| VCO1. | 4 feet. | C-2. | 523.251131 Hz. | 522.553176569 Hz. | -2.310799 cents. | 0.001227 percent. | Inside ±10 cents. |
| VCO1. | 4 feet. | C-3. | 1046.502261 Hz. | 1045.226805687 Hz. | -2.111279 cents. | 0.002023 percent. | Inside ±10 cents. |
| VCO1. | 4 feet. | C-4. | 2093.004522 Hz. | 2084.953520522 Hz. | -6.672248 cents. | 0.005255 percent. | Inside ±10 cents. |
| VCO2. | 16 feet. | C-1. | 65.406391 Hz. | 65.625469879 Hz. | +5.789075 cents. | 0.001354 percent. | Inside ±10 cents. |
| VCO2. | 16 feet. | C-2. | 130.812783 Hz. | 131.161868250 Hz. | +4.613799 cents. | 0.002690 percent. | Inside ±10 cents. |
| VCO2. | 16 feet. | C-3. | 261.625565 Hz. | 262.256767969 Hz. | +4.171777 cents. | 0.003641 percent. | Inside ±10 cents. |
| VCO2. | 16 feet. | C-4. | 523.251131 Hz. | 523.943360508 Hz. | +2.288805 cents. | 0.002385 percent. | Inside ±10 cents. |
| VCO2. | 8 feet. | C-1. | 130.812783 Hz. | 130.770730394 Hz. | -0.556628 cents. | 0.002402 percent. | Inside ±10 cents. |
| VCO2. | 8 feet. | C-2. | 261.625565 Hz. | 261.769007240 Hz. | +0.948927 cents. | 0.002036 percent. | Inside ±10 cents. |
| VCO2. | 8 feet. | C-3. | 523.251131 Hz. | 523.762969200 Hz. | +1.692647 cents. | 0.001909 percent. | Inside ±10 cents. |
| VCO2. | 8 feet. | C-4. | 1046.502261 Hz. | 1046.475380915 Hz. | -0.044469 cents. | 0.003010 percent. | Inside ±10 cents. |
| VCO2. | 4 feet. | C-1. | 261.625565 Hz. | 260.953291964 Hz. | -4.454306 cents. | 0.002176 percent. | Inside ±10 cents. |
| VCO2. | 4 feet. | C-2. | 523.251131 Hz. | 522.710617560 Hz. | -1.789271 cents. | 0.001763 percent. | Inside ±10 cents. |
| VCO2. | 4 feet. | C-3. | 1046.502261 Hz. | 1045.981829384 Hz. | -0.861167 cents. | 0.002927 percent. | Inside ±10 cents. |
| VCO2. | 4 feet. | C-4. | 2093.004522 Hz. | 2089.018937132 Hz. | -3.299830 cents. | 0.004411 percent. | Inside ±10 cents. |
| VCO2. | 2 feet. | C-1. | 523.251131 Hz. | 520.952642720 Hz. | -7.621552 cents. | 0.002376 percent. | Inside ±10 cents. |
| VCO2. | 2 feet. | C-2. | 1046.502261 Hz. | 1043.620059088 Hz. | -4.774620 cents. | 0.003863 percent. | Inside ±10 cents. |
| VCO2. | 2 feet. | C-3. | 2093.004522 Hz. | 2087.473340004 Hz. | -4.581188 cents. | 0.010925 percent. | Inside ±10 cents. |
| VCO2. | 2 feet. | C-4. | 4186.009045 Hz. | 4164.952278123 Hz. | -8.730556 cents. | 0.017212 percent. | Inside ±10 cents. |

The VCO1 32-foot check compares with D37 as follows. These are different
cards, solver settings and measurement paths: D37 used the whole voice
before D38, while the current readings use the proved two groups. The
comparison does not identify a cause or prove insufficient screw travel.

| Key at 32 feet | D37 error | Current error | Current minus D37 |
|---|---|---|---|
| C-1. | +10.408412 cents. | +10.462517 cents. | +0.054105 cents. |
| C-2. | +6.599788 cents. | +8.632173 cents. | +2.032385 cents. |
| C-3. | +4.802999 cents. | +7.664947 cents. | +2.861948 cents. |
| C-4. | +2.408862 cents. | +5.291971 cents. | +2.883109 cents. |

The lowest C remains outside ten cents, at +10.462517 cents compared with
D37's +10.408412 cents. Its current period spread is 0.000583 percent,
so this is a steady tracking finding. The adopted pitch and keyboard
positions are those in further candidate 1. `Trims::FACTORY` now stores
them, preserving D37's two filter positions and every other midpoint.
Section 7-4 remains not run.

The native procedure's passed result and measurements are archived in
`target/calibration-2/derived-before-factory-adoption`. The older test binary
was stopped after derivation to replace its obsolete stored-Factory check
with the adopted build; this is not a numerical failure. The confirmation
report now labels its actual control L1 and oscillator L3 settings. A denied
bounded resumption retains its prior measurement log as well as its count.
Both candidate-limit tests, formatting and Clippy pass on the updated source.

The lead then requested a pause for another project to hold
`~/.cache/daw-timing.lock` exclusively. No native run was active. The pause
does not count against the limits. The stored-trim ignored test and final
workspace simulations wait for the lead's explicit "lock free" message.

A lock-free check during the requested pause finds a handoff blocker:
`retained_manual_gate_records_match_every_current_deck_and_complete_all_14_runs`
fails its deck-hash comparison after the factory update. `gate_deck` uses
`voice::Setup::default()`, which now contains the new pitch trims. This test
renders decks and compares records; it invokes no ngspice and takes no
timing lock. The retained patch evidence is therefore stale for the changed
decks. Patch code, its load guard and the evidence are untouched. Regenerating
that separate evidence belongs to the lead when the patch workflow is allowed.
This targeted failure is separate from the final workspace command, which
remains deferred during the lock pause.


## Adopted Factory verification after the lead releases the lock

The lead explicitly released the timing lock after the SY-1 grid finished at
21:34:55. The requested pause is excluded from the limits. One invocation of
`factory_adjustments_are_rederived_and_match_stored_trims` passed on the
adopted Factory build on the Linux workstation: 1 passed, 0 failed and 12 filtered out,
exit 0, in 12635.21 seconds, including waits for shared ngspice slots.
It resumed from midpoints using validated retained notes, completed two
whole passes with no screw moved in the second, and checked derived and
stored positions against every adjustment target. The largest stored
pitch error is +1.816873 cents; the largest half error is 0.087565 percent.
The debug build ran at nice 19 under idle I/O with four Cargo jobs and its
own target directory. Its log is `target/calibration-2-adopted-test.log`;
its complete stored readings are in `target/calibration-2/verification.json`
and `docs/work/calibration-2-bounded-evidence.json`. Section 7-4 is not run.

All 32 stored scale readings are steady: 31 inside ten cents and one outside.
The greatest period spread is 0.017415 percent, below 0.1 percent. The lowest
32-foot C is +10.460658 cents, against D37's +10.408412 cents. This remains
a tracking finding; other scales are checked without entering the adjustment
solve. This table uses the adopted stored Factory; the preceding D48 table
uses the derived positions before Factory adoption.

| VCO | Scale | Key | Target | Output | Error | Period spread | Finding |
|---|---|---|---|---|---|---|---|
| VCO1. | 32 feet. | C-1. | 32.703196 Hz. | 32.901397 Hz. | +10.460658 cents. | 0.000667 percent. | Outside. |
| VCO1. | 32 feet. | C-2. | 65.406391 Hz. | 65.733412 Hz. | +8.634309 cents. | 0.000474 percent. | Inside. |
| VCO1. | 32 feet. | C-3. | 130.812783 Hz. | 131.393184 Hz. | +7.664301 cents. | 0.000520 percent. | Inside. |
| VCO1. | 32 feet. | C-4. | 261.625565 Hz. | 262.426302 Hz. | +5.290558 cents. | 0.001224 percent. | Inside. |
| VCO1. | 16 feet. | C-1. | 65.406391 Hz. | 65.517544 Hz. | +2.939582 cents. | 0.000743 percent. | Inside. |
| VCO1. | 16 feet. | C-2. | 130.812783 Hz. | 131.129547 Hz. | +4.187135 cents. | 0.000924 percent. | Inside. |
| VCO1. | 16 feet. | C-3. | 261.625565 Hz. | 262.333173 Hz. | +4.676075 cents. | 0.000942 percent. | Inside. |
| VCO1. | 16 feet. | C-4. | 523.251131 Hz. | 524.052455 Hz. | +2.649241 cents. | 0.001150 percent. | Inside. |
| VCO1. | 8 feet. | C-1. | 130.812783 Hz. | 130.681393 Hz. | -1.739747 cents. | 0.000757 percent. | Inside. |
| VCO1. | 8 feet. | C-2. | 261.625565 Hz. | 261.774435 Hz. | +0.984822 cents. | 0.000772 percent. | Inside. |
| VCO1. | 8 feet. | C-3. | 523.251131 Hz. | 523.800554 Hz. | +1.816873 cents. | 0.001086 percent. | Inside. |
| VCO1. | 8 feet. | C-4. | 1046.502261 Hz. | 1045.989972 Hz. | -0.847690 cents. | 0.002156 percent. | Inside. |
| VCO1. | 4 feet. | C-1. | 261.625565 Hz. | 260.813617 Hz. | -5.381195 cents. | 0.000806 percent. | Inside. |
| VCO1. | 4 feet. | C-2. | 523.251131 Hz. | 522.553373 Hz. | -2.310149 cents. | 0.001263 percent. | Inside. |
| VCO1. | 4 feet. | C-3. | 1046.502261 Hz. | 1045.227068 Hz. | -2.110846 cents. | 0.001976 percent. | Inside. |
| VCO1. | 4 feet. | C-4. | 2093.004522 Hz. | 2084.952814 Hz. | -6.672835 cents. | 0.005447 percent. | Inside. |
| VCO2. | 16 feet. | C-1. | 65.406391 Hz. | 65.625669 Hz. | +5.794325 cents. | 0.001616 percent. | Inside. |
| VCO2. | 16 feet. | C-2. | 130.812783 Hz. | 131.161830 Hz. | +4.613296 cents. | 0.002642 percent. | Inside. |
| VCO2. | 16 feet. | C-3. | 261.625565 Hz. | 262.257692 Hz. | +4.177878 cents. | 0.003955 percent. | Inside. |
| VCO2. | 16 feet. | C-4. | 523.251131 Hz. | 523.942100 Hz. | +2.284642 cents. | 0.002442 percent. | Inside. |
| VCO2. | 8 feet. | C-1. | 130.812783 Hz. | 130.770528 Hz. | -0.559301 cents. | 0.001811 percent. | Inside. |
| VCO2. | 8 feet. | C-2. | 261.625565 Hz. | 261.769127 Hz. | +0.949719 cents. | 0.006447 percent. | Inside. |
| VCO2. | 8 feet. | C-3. | 523.251131 Hz. | 523.763923 Hz. | +1.695799 cents. | 0.002048 percent. | Inside. |
| VCO2. | 8 feet. | C-4. | 1046.502261 Hz. | 1046.472485 Hz. | -0.049259 cents. | 0.002905 percent. | Inside. |
| VCO2. | 4 feet. | C-1. | 261.625565 Hz. | 260.952924 Hz. | -4.456749 cents. | 0.002006 percent. | Inside. |
| VCO2. | 4 feet. | C-2. | 523.251131 Hz. | 522.710946 Hz. | -1.788185 cents. | 0.002035 percent. | Inside. |
| VCO2. | 4 feet. | C-3. | 1046.502261 Hz. | 1045.981390 Hz. | -0.861895 cents. | 0.002486 percent. | Inside. |
| VCO2. | 4 feet. | C-4. | 2093.004522 Hz. | 2089.012719 Hz. | -3.304983 cents. | 0.005850 percent. | Inside. |
| VCO2. | 2 feet. | C-1. | 523.251131 Hz. | 520.951156 Hz. | -7.626494 cents. | 0.002137 percent. | Inside. |
| VCO2. | 2 feet. | C-2. | 1046.502261 Hz. | 1043.616457 Hz. | -4.780596 cents. | 0.003078 percent. | Inside. |
| VCO2. | 2 feet. | C-3. | 2093.004522 Hz. | 2087.477010 Hz. | -4.578144 cents. | 0.010631 percent. | Inside. |
| VCO2. | 2 feet. | C-4. | 4186.009045 Hz. | 4164.952420 Hz. | -8.730497 cents. | 0.017415 percent. | Inside. |

The lead authorizes three exclusions from the following workspace check:
`cached_patch_gate_rechecks_deck_log_native_vectors_measurements_and_tool`,
`every_manual_patch_joins_and_converges_for_25_ms_with_the_d28_start`, and
`retained_manual_gate_records_match_every_current_deck_and_complete_all_14_runs`.
The first two are load-gated patch tests. The lead regenerates the third's
stale deck hashes after D49 and D55. Patch code, guards and evidence remain
untouched here.


The final debug workspace check passes: 164 passed, 0 failed, 1 ignored and
3 filtered out, exit 0. All 23 test binaries and both doc-test binaries run.
The command uses `REQUIRE_NGSPICE=1`, `cargo test --offline --workspace
--no-fail-fast`, and the three named exclusions above; the full invocation
and binary list are retained in `calibration-2-bounded-evidence.json`.
The log is `target/calibration-2-completion-workspace.log`. Formatting and
workspace Clippy with all targets and `-D warnings` passed on `522af7f`;
the Rust sources and Cargo files remain unchanged since those checks.


## Confirmation after D38

The code is `1db0644e9bd5d7b4ea98e327cbb2ef94dd43acdf`, including D38's
generic transistor resistances, D39 and D40. Runs were made on the Linux workstation with
ngspice 47, Gear order 2, default tolerances and the lab's 2 µs maximum step.
The ordered manual procedure started from `Trims::FACTORY`. Its initial VCO1
C-1 and C-4 runs completed their native transients, but
`measurements::readiness` rejected their previous-note periods. It ended with
no adjustment and an unchanged candidate. A separate initial confirmation
likewise rejected all four VCO1 notes. These are failures before the requested
key press, not measured errors of those requested pitches.

Both quantities below must be at most 0.1 percent over the final ten previous-
note cycles. The shared guard tests both VCOs; it reports VCO1's failure first.

| Requested key, VCO1 at 8 feet | Previous-note VCO1 maximum period deviation from its mean | Maximum adjacent-cycle change | Guard |
|---|---|---|---|
| C-1. | 0.124482 percent. | 0.141916 percent. | Each ≤0.1 percent; failed. |
| C-2. | 0.112884 percent. | 0.166929 percent. | Each ≤0.1 percent; failed. |
| C-3. | 0.102557 percent. | 0.153516 percent. | Each ≤0.1 percent; failed. |
| C-4. | 0.090037 percent. | 0.137597 percent. | Each ≤0.1 percent; failed. |

In the saved C-2 note, the held keyboard voltage spans 4.190623063 to
4.190628122 V between release and the requested press, a 5.059 µV range.
VCO1 has an earlier qualifying ten-cycle window, ending at 39.657 ms, but
fails its final window. VCO2 has no qualifying ten-cycle window; its final
period deviation is 0.269794 percent and adjacent-cycle change is
0.351904 percent. This observation does not identify the cause of the jitter
or justify changing the wait, solver or guard. No extra diagnostic simulation
or tolerance change was made.

Consequently there are no accepted D38 readings against the eight 8-foot
±2-cent targets, three ±0.1-percent keyboard halvings or two 500 Hz ±1 Hz
filter targets. No new screw positions can be adopted from this attempt.
Step 7-2e was not reached; its ±10-cent scale checks remain unconfirmed on
D38, rather than inheriting the historical numbers below. Neither a tracking
miss nor insufficient screw travel has been established on D38.

The native notes and logs are under `target/calibration-d38/cache`.
`target/calibration-d38-initial-check.log` records the four failures, and
`target/calibration-d38-sequence/result.json` records the failed ordered
procedure and its unchanged starting and candidate positions. The read-only
trace analysis is `target/calibration-d38/startup-finding.json`.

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
Linux workstation at nice 19 and idle I/O, with four Cargo build jobs.
The original 1200 CPU-second allowance interrupted VCO2's highest 2-foot C.
That same note was repeated with a 3600 CPU-second allowance; the deck, solver,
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

## Historical adopted adjustments, with D35 and D37

The confirming pass started from the lead's supplied joint solution and took 1 whole pass. No position moved. D35 makes R169 4.3k, so the full-sustain low-pass reading is already within 500 Hz ±1 Hz at its previous VR8 position; the numerical procedure therefore leaves it there. Both filter screws remain at their prior electrical fractions. All runs use the Linux workstation and ngspice 47.

| Trimmer | Electrical fraction |
|---|---|
| VR1, VCO1 high. | 0.1693754983766945. |
| VR2, VCO1 low. | 0.19142939756643734. |
| VR6, VCO2 high. | 0.06254595363555897. |
| VR5, VCO2 low. | 0.2221656354273393. |
| VR4, keyboard ratio. | 0.5. |
| VR3, keyboard null. | 0.432755978340706. |
| VR7, high-pass. | 0.37928061707257466. |
| VR8, low-pass. | 0.38037253712937785. |

These were the D35/D37 factory positions. D48 updates the pitch and keyboard values above and retains the two filter values. `voice::Setup` uses `Trims::FACTORY`, whose archive trim overrides are gone. The six positions outside these procedures remain at 0.5: EG1 null, sample-and-hold null, modulation VCA, noise, ESP null and ESP frequency. Parts inventory generation and its tests use `Trims::MIDPOINT` explicitly.

The independent derivation starts at electrical midpoints. Its endpoint and keyboard readings before adjustment are below; the full eight-note table then gives the adopted settings after the confirming pass. The middle C keys have no measured midpoint baseline in this run.

| Midpoint measurement | Reading | Error or target |
|---|---|---|
| VCO1, C-1, 8 feet. | 141.826666 Hz. | +139.950340 cents. |
| VCO1, C-4, 8 feet. | 1132.717917 Hz. | +137.055840 cents. |
| VCO2, C-1, 8 feet. | 145.938973 Hz. | +189.434024 cents. |
| VCO2, C-4, 8 feet. | 1165.077318 Hz. | +185.820325 cents. |
| C-1, KBD CV OUT. | 1.046053962 V. | -0.096156 percent from half the next voltage. |
| C-2, KBD CV OUT. | 2.094121555 V. | -0.075421 percent from half the next voltage. |
| C-3, KBD CV OUT. | 4.191404317 V. | +0.038454 percent from half the next voltage. |
| C-4, KBD CV OUT. | 8.379586334 V. | No absolute-voltage target. |

| VCO | Key at 8 feet | Target | Output | Error | Adjustment bound |
|---|---|---|---|---|---|
| VCO1. | C-1. | 130.812783 Hz. | 130.742458 Hz. | -0.930956 cents. | ±2 cents. |
| VCO1. | C-2. | 261.625565 Hz. | 261.612794 Hz. | -0.084512 cents. | ±2 cents. |
| VCO1. | C-3. | 523.251131 Hz. | 523.398922 Hz. | +0.488915 cents. | ±2 cents. |
| VCO1. | C-4. | 1046.502261 Hz. | 1045.889058 Hz. | -1.014723 cents. | ±2 cents. |
| VCO2. | C-1. | 130.812783 Hz. | 130.926784 Hz. | +1.508085 cents. | ±2 cents. |
| VCO2. | C-2. | 261.625565 Hz. | 261.804938 Hz. | +1.186540 cents. | ±2 cents. |
| VCO2. | C-3. | 523.251131 Hz. | 523.680831 Hz. | +1.421129 cents. | ±2 cents. |
| VCO2. | C-4. | 1046.502261 Hz. | 1046.644915 Hz. | +0.235977 cents. | ±2 cents. |

| Key | KBD CV OUT | Successive half error | Bound |
|---|---|---|---|
| C-1. | 1.046758478 V. | -0.062491 percent. | ±0.1 percent. |
| C-2. | 2.094826035 V. | -0.058607 percent. | ±0.1 percent. |
| C-3. | 4.192108957 V. | +0.046860 percent. | ±0.1 percent. |
| C-4. | 8.380290892 V. | No absolute-voltage target. | Not specified. |

| Filter | Before D35, revised-card replay | With D35 and the adopted trims | Change | Target |
|---|---|---|---|---|
| High-pass. | 500.034976 Hz. | 500.354657 Hz. | +0.319681 Hz. | 500 Hz ±1 Hz. |
| Low-pass. | 501.372642 Hz. | 500.912573 Hz. | -0.460069 Hz. | 500 Hz ±1 Hz. |

The comparison is a complete voice replay, rather than an isolated device measurement. Both filters were rechecked during the unchanged confirming pass. The native notes, logs, measured cycles and period spreads are retained under `target/calibration-d37/cache`; the procedure record is `target/calibration-d37-findings/result.json`.

## Historical step 7-2e, the scale checks before D38

D37 makes these findings independent of calibration acceptance. Each measured C is listed beside the procedure’s 10-cent check. VCO2 offers 16, 8, 4 and 2 feet, rather than VCO1’s 32, 16, 8 and 4 feet. The same check is applied at every available position. No circuit part or card is changed to fit these results.

| VCO | Scale | Key | Target | Output | Error | Check | Finding |
|---|---|---|---|---|---|---|---|
| VCO1. | 32 feet. | C-1. | 32.703196 Hz. | 32.900404 Hz. | +10.408412 cents. | ±10 cents. | Outside. |
| VCO1. | 32 feet. | C-2. | 65.406391 Hz. | 65.656209 Hz. | +6.599788 cents. | ±10 cents. | Inside. |
| VCO1. | 32 feet. | C-3. | 130.812783 Hz. | 131.176203 Hz. | +4.802999 cents. | ±10 cents. | Inside. |
| VCO1. | 32 feet. | C-4. | 261.625565 Hz. | 261.989848 Hz. | +2.408862 cents. | ±10 cents. | Inside. |
| VCO1. | 16 feet. | C-1. | 65.406391 Hz. | 65.516288 Hz. | +2.906403 cents. | ±10 cents. | Inside. |
| VCO1. | 16 feet. | C-2. | 130.812783 Hz. | 130.989390 Hz. | +2.335723 cents. | ±10 cents. | Inside. |
| VCO1. | 16 feet. | C-3. | 261.625565 Hz. | 261.972262 Hz. | +2.292650 cents. | ±10 cents. | Inside. |
| VCO1. | 16 feet. | C-4. | 523.251131 Hz. | 523.454156 Hz. | +0.671603 cents. | ±10 cents. | Inside. |
| VCO1. | 8 feet. | C-1. | 130.812783 Hz. | 130.742458 Hz. | -0.930956 cents. | ±10 cents. | Inside. |
| VCO1. | 8 feet. | C-2. | 261.625565 Hz. | 261.612794 Hz. | -0.084512 cents. | ±10 cents. | Inside. |
| VCO1. | 8 feet. | C-3. | 523.251131 Hz. | 523.398922 Hz. | +0.488915 cents. | ±10 cents. | Inside. |
| VCO1. | 8 feet. | C-4. | 1046.502261 Hz. | 1045.889058 Hz. | -1.014723 cents. | ±10 cents. | Inside. |
| VCO1. | 4 feet. | C-1. | 261.625565 Hz. | 260.954070 Hz. | -4.449142 cents. | ±10 cents. | Inside. |
| VCO1. | 4 feet. | C-2. | 523.251131 Hz. | 522.474295 Hz. | -2.572154 cents. | ±10 cents. | Inside. |
| VCO1. | 4 feet. | C-3. | 1046.502261 Hz. | 1045.480090 Hz. | -1.691810 cents. | ±10 cents. | Inside. |
| VCO1. | 4 feet. | C-4. | 2093.004522 Hz. | 2088.919882 Hz. | -3.381922 cents. | ±10 cents. | Inside. |
| VCO2. | 16 feet. | C-1. | 65.406391 Hz. | 65.676647 Hz. | +7.138636 cents. | ±10 cents. | Inside. |
| VCO2. | 16 feet. | C-2. | 130.812783 Hz. | 131.138767 Hz. | +4.308858 cents. | ±10 cents. | Inside. |
| VCO2. | 16 feet. | C-3. | 261.625565 Hz. | 262.126521 Hz. | +3.311766 cents. | ±10 cents. | Inside. |
| VCO2. | 16 feet. | C-4. | 523.251131 Hz. | 523.643821 Hz. | +1.298773 cents. | ±10 cents. | Inside. |
| VCO2. | 8 feet. | C-1. | 130.812783 Hz. | 130.926784 Hz. | +1.508085 cents. | ±10 cents. | Inside. |
| VCO2. | 8 feet. | C-2. | 261.625565 Hz. | 261.804938 Hz. | +1.186540 cents. | ±10 cents. | Inside. |
| VCO2. | 8 feet. | C-3. | 523.251131 Hz. | 523.680831 Hz. | +1.421129 cents. | ±10 cents. | Inside. |
| VCO2. | 8 feet. | C-4. | 1046.502261 Hz. | 1046.644915 Hz. | +0.235977 cents. | ±10 cents. | Inside. |
| VCO2. | 4 feet. | C-1. | 261.625565 Hz. | 261.246540 Hz. | -2.509914 cents. | ±10 cents. | Inside. |
| VCO2. | 4 feet. | C-2. | 523.251131 Hz. | 522.888458 Hz. | -1.200357 cents. | ±10 cents. | Inside. |
| VCO2. | 4 feet. | C-3. | 1046.502261 Hz. | 1046.380564 Hz. | -0.201336 cents. | ±10 cents. | Inside. |
| VCO2. | 4 feet. | C-4. | 2093.004522 Hz. | 2091.710558 Hz. | -1.070637 cents. | ±10 cents. | Inside. |
| VCO2. | 2 feet. | C-1. | 523.251131 Hz. | 521.645372 Hz. | -5.320998 cents. | ±10 cents. | Inside. |
| VCO2. | 2 feet. | C-2. | 1046.502261 Hz. | 1044.483637 Hz. | -3.342645 cents. | ±10 cents. | Inside. |
| VCO2. | 2 feet. | C-3. | 2093.004522 Hz. | 2090.309368 Hz. | -2.230740 cents. | ±10 cents. | Inside. |
| VCO2. | 2 feet. | C-4. | 4186.009045 Hz. | 4178.133051 Hz. | -3.260392 cents. | ±10 cents. | Unsteady mean; not accepted. |

Of the 31 steady scale readings, 1 is outside ten cents; the remaining scale reading is an unsteady finding. The largest magnitude is +10.408412 cents at VCO1, 32 feet, C-1. These are historical tracking findings at the adjusted 8-foot settings and the cards before D38. Their physical or model cause is not established by this calibration; they do not prove a transcription error or insufficient screw travel. The lead can carry them into the checks table with that provenance.

The original 1200 CPU-second allowance interrupted VCO2’s highest 2-foot C before transient completion. That note was repeated with a 3600 CPU-second allowance through the same shared runner. The deck, solver settings, output window and all physical gates are unchanged. An incomplete note cannot become a cache hit.

VCO2, 2 feet, C-4 has a diagnostic mean of 4178.133051 Hz (-3.260392 cents), but a 0.159526 percent period spread. It fails the unchanged 0.1 percent steadiness check and has no accepted pitch classification. The saved VCO2 ramp also varies, at 0.116641 percent over this window. Its cause is not established. D37 retains this off-scale finding without failing the adjustments; every 8-foot and filter adjustment still requires the same steadiness check.

## Independent re-derivation and checks

`factory_adjustments_are_rederived_and_match_stored_trims` starts from `Trims::MIDPOINT`, runs the manual’s ordered adjustments and requires a confirming pass with no position moved. It requires derived and stored positions each to meet exactly the adjustment targets: every 8-foot C within 2 cents, each successive keyboard half within 0.1 percent, and both filters within 1 Hz of 500 Hz. These tolerance intervals admit multiple positions; no extra equality of their errors or track fractions is imposed. Other scales are measured and reported, with numerical misses retained as findings. Invalid data, incomplete notes, missing tools and rejected homotopy still fail.

The Linux workstation's 11:58 reboot interrupted the former D35/D37 ignored re-derivation mid-solve; it never produced a passing result. Its completed notes remain in the historical cache, and its former assertion on scale steadiness is superseded by D37. The earlier CPU-limited attempt was interrupted and retained separately.

The D38 ignored test was run once to its end on the Linux workstation on 2026-10-07. Its
one-minute load was 4.54 at launch, below the user's Windows threshold of 24.
It started from `Trims::MIDPOINT` and failed after 551.95 seconds, exit 101,
before the first adjustment. Both initial VCO1 endpoint notes report
`vco1_ramp never meets the ten-cycle 0.1 percent limit`. The final test output
is `FAILED. 0 passed; 1 failed; 0 ignored; 10 filtered out`. Its unchanged
midpoint candidate and failure are in `target/calibration-d38-test/result.json`;
the log is `target/calibration-d38-rederive-test.log`. This is a completed
failing test, not an interrupted solve or a passing re-derivation. Its native
notes share only the new D38 cache; no pre-D38 note is reused.

The exact test invocation, with `REQUIRE_NGSPICE=1`, four Cargo jobs, the
worktree's own target directory and idle I/O, was
`cargo test --offline -p ms20-lab --test calibration factory_adjustments_are_rederived_and_match_stored_trims -- --ignored --exact --nocapture`.

On the same D38 code, `REQUIRE_NGSPICE=1 cargo test --offline --workspace`
passes 117 tests, with no failures and one ignored test by default, exit 0.
The explicitly run ignored test's failure above is separate from that result.
The workspace log is `target/calibration-d38-workspace-tests.log`.
`cargo fmt --all -- --check` and
`cargo clippy --offline --workspace --all-targets -- -D warnings` also pass.
All checks ran on the Linux workstation; no missing-tool skip was accepted.

The D35/D37 debug workspace suite passed 112 tests with one ignored; its output is `target/calibration-d37-workspace-final-tests.log`. Those results precede D38. `factory_targets_require_every_adjustment_and_reject_nonfinite_or_outside_readings` enforces the complete adjustment set and its bounds; `voice_uses_factory_trims_without_archive_overrides` enforces the default handoff. `scale_statistics_report_jitter_but_adjustments_reject_it_and_both_reject_bad_data` enforces diagnostic reporting without weakening adjustment steadiness or accepting nonfinite and short traces. The existing period, serialized-time, tool and shared voice tests enforce their measurement gates.

## Earlier blockers

The first attempt rejected a fallback operating point whose hold capacitor was near -95 microvolts. D28’s previous key acquired 4.19454 V by 20 ms through the drawn JFET, resolving that blocker with D31’s exact recovered-stage gate. The former main-output window was still growing through 600 ms; the present 750 ms wait retains the unchanged twenty-cycle and 0.1 percent steadiness guards.

The earlier card replay still passed all eight 8-foot notes, with largest change 0.559397 cents, but low-pass was 501.372642 Hz and the original lowest 32-foot C was +12.016219 cents. The joint VR2/VR3 candidate passed all 8-foot Cs and the keyboard halves, but its lowest 32-foot C was +10.409259 cents. The two-hour stop rule ended that search; insufficient travel was never proved. D37 then adopted that joint solution and classified the other scales as checks. The earlier native measurements remain under `target/calibration-d32-confirm` and `target/calibration-d32-joint`; their superseded rejected candidates are not defaults.
