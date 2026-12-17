# The unpatched voice as a chain of blocks

D45 divides the feed-forward voice into control, oscillators, filters and output.
The continuation of 2026-10-07 replaced native-point replay with uniform
interval averages and used local input-stage comparisons in place of the jittered
whole-L1 comparison. The chain-note brief of 2026-11-04 requires the default note's
whole-L1 comparison again, to measure the combined cuts. The first attempt remains
in `docs/work/block-chain-study`, including
`block-chain-first-study.md` and `report-first-study.md`. Its oscillator
L3 residual, -56.590509 dB, remains recorded. The lead attributes the residual floor
to VCO reset-timing noise. The owner accepted D47 on 2026-11-04.

The groups use unchanged typed sections, device cards and factory trims. Control
contains keyboard, total modulation, modulation generator, EG1, its KLM-128
distribution and modulation VCA, and EG2. Oscillators contain both VCOs, ring,
selectors and mixer. Filters contain both filters, their R108 and R109 coupling
and shared R110 and C25 rail. Output contains VCA, volume and D17's KLM-128 R42
and R47 headphone loads. No extra capacitance, IC, UIC or kick is added.

## Uniform replay

For spacing h = 1 / rate, a PWL knot at time k h has the time-weighted mean of
the native piecewise-linear voltage over [(k - 1/2) h, (k + 1/2) h]. Endpoint
bins are clipped to the simulated interval; a final duration knot covers a
nonintegral last interval. Each native segment is integrated by its exact
trapezoid area, with a streaming cursor and no subtraction of large cumulative
integrals. This centered average attenuates high frequencies; it is not an ideal
brick-wall filter. Values and times are written with round-trip precision.

Control replay starts at 100 kHz against 200 kHz. Audio replay starts at 1 MHz
against 2 MHz. Each pair holds the other cut's rate, upstream trace and receiving
solver fixed. A D40 or D47 miss refines only that cut by one octave. Filter and output
then use the prescribed solver ladder at those rates and repeat each grid pair
at the chosen solver. If that proof refines a source, its ladder is revalidated
with the refined source. No tolerance changes answer a grid miss.

The receiving studies now use the corrected control model and the oscillator
trace at its proved control replay rate. Each receiving comparison holds those
native traces fixed. The initial native replay and later 8 MHz attempts remain
history. The original native mixed replay had 824,699 points and 18,768
subnanosecond intervals; its collapse diagnosis is the lead's finding.
The lead stopped both uncapped 8 MHz runs at 22:28 after approximately 2.3 and
1.6 hours without complete traces: every uniform PWL point still forced a
breakpoint. Their records and full logs are retained in the study's
`lead-terminated-oscillator-8-MHz` and `lead-terminated-filter-8-MHz` directories.
The new control and audio grids retain interval integration of the native trace.

## Loads and local fixtures

Each upstream group retains the following cut model. Its local comparison replaces
that model with the receiving group's native first active stage and passive network.
All parts and devices in a fixture come from the unchanged drawn sections.

| Cut | Upstream source impedance | Model load | Actual local fixture |
| --- | --- | --- | --- |
| `vco1_cv` | IC5 feedback follower, R46 100 ohm and J26 0.1 ohm. | Both 100 kohm range ladders, contacts and J24 normal, with ideal logarithmic-amplifier summing grounds. | Both native logarithmic reference halves and feedback paths, range ladders, null and reference networks. |
| `exp_control` | IC4.b through R40 5.11 kohm, shunted by R38 100 ohm; passive Thevenin resistance 98.08 ohm. | The derived linear matched-pair base current below. | Q6.a and Q7.a in those native feedback stages; Q6.b and Q7.b are the following oscillator output stage. |
| `to_vcf` | IC6.b feedback follower. | Both modulation pots and full passive cutoff sums, including bias and trim feeds. | IC12.a with R93 and R98, and IC12.b with R94 and R97, attached to those sums. Their outputs terminate at the next stage boundary. |
| `eg2_vcf` | IC20.b feedback output through R161 1 kohm. | J14 and J21 normals, depth pots, R78 and R130 and both passive cutoff sums. | The same two cutoff amplifiers and feedback networks. |
| `eg2_vca` | IC21 feedback follower. | R125 100 kohm and R122 1 Mohm. | Native Q19, its emitter amplifier and complete VCA, volume and headphone loads; the signal input is replayed. |
| `mixed` | IC8.a feedback output. | R100 20 kohm and R104 47 ohm. | Complete native high-pass input core, C15, feedback, shared rail branch and passive low-pass input load. Its control inputs are replayed. |
| `lp_out` | IC11.a feedback output through C32 33 uF, with VR22 retained. | R123 6.2 kohm and R121 220 ohm. | Complete native VCA, including Q19's collector load; its envelope input is replayed. |

### Later-production cuts (council fixes, 2026-11-09)

The table above describes the Korg35 filters and early VCA. Filter and VCA
switches are independent; all four combinations now retain their own loads.
A missing requested designator is an error, never an omitted load.

| Cut | KLM-307 model and local receiver |
| --- | --- |
| `to_vcf`, `eg2_vcf` | VR7/VR8 bias trims, VR18/VR23 modulation pots, VR20/VR21 cutoff pots, VR17/VR24 EG pots, RFCA_SUM 1 MΩ, RMG_SUM and REG_SUM 47 kΩ, RCUT_SUM from the selected build, J14/J21 normals, and R15/R34 2.2 kΩ sum shunts. The model ends before Q1.B/Q2.B's bases. The local fixture retains both complete native filters, including their exponential servos and OTA bias loads, with `mixed` replayed and the selected VCA's passive signal divider attached. |
| `mixed` | C2 2.2 nF feeds the high-pass OTA output and buffer input; no drawn passive shunt can replace that receiver. Both model and local fixture retain the complete native high-pass, including its PEAK and control networks, with controls replayed. R19 10 kΩ, R21 220 Ω, R22 10 kΩ and R23 10 kΩ retain the passive low-pass input and feedback-return load, stopping before its active devices. This cut has no reduced high-pass load approximation. |
| `eg2_vca` | The later VCA uses R47 47 kΩ (`R47.KLM307`) and R48 1 MΩ, stopping before R44 and the bases. The local fixture is the complete selected VCA. |
| `lp_out` | The later VCA uses R38 3.3 kΩ and R39 220 Ω, stopping before Q3's collector. The local fixture is the complete selected VCA. |

`every_cut_retains_connected_loads_for_both_filters_and_both_vcas` checks
all models and local fixtures against explicit part inventories and typed terminal
connections. These construction checks do not qualify the later cuts' replay
accuracy; the historical convergence evidence above applies to the early build.

The first pitch stages retain VCO1 VR2, R29, R203, R201, R202, IC3, Q6.a, D5,
R28 and C5, and VCO2 VR5, R42, R205, R204, R206, IC7, Q7.a, D6, R45 and C8.
Feedback-amplifier output impedance remains inside every upstream simulation.
The passive mixer and VCA signal models omit active current and require measured
local approval; low source impedance alone does not prove them.

The logarithmic stage forces each reference collector current approximately to
I_C = V_CV / (100 kohm * range). The unchanged Q2SC1583 card has forward beta 570,
so the two bases draw I_B,total = V_CV * [1 / (100 kohm * range_one) +
1 / (100 kohm * range_two)] / 570. The model is a linear controlled current
source from `exp_control` to ground, controlled by `vco1_cv`. Default ranges 2
and 4 and V_CV = 4.1921 V give 55.1592105 nA. Through R38 || R40 this lowers
`exp_control` by approximately 5.409 microvolts. It does not alter the source
resistance or oscillator device cards. This is a derived approximation, not a
measured pitch-cut approval; finite feedback error and other transistor effects
remain for the local comparison to quantify.

Local pitch voltages are projected through reciprocal CV-current period and the
matched pair's thermal voltage at 25 C to D40's 58 ppm target. Envelope cuts use
their own native generator crossings and 0.1 percent timing target. The modulation
cut uses native period, ten harmonics and aligned residual over twenty cycles.
Audio cuts use the upstream group's single-VCO native periods, ten harmonics and
aligned residual. D40 keeps 58 ppm and 0.1 dB; D47 permits -55 dB residual only for
outputs containing VCOs. Other residuals retain -60 dB. Full arrays,
fixture and replay hashes, start guards, logs and machine are retained.

## Commands, evidence and current limits

Use `ms20-lab block-chain-uniform <phase> <output-directory>`, with phases
`local-control`, `local-filter-control`, `inputs`, `control-proof`, `filters`,
`output`, `local-mixer`, `local-audio`, `note-control` and `note`. The independent `note-control`
phase prepares the prescribed note's control trace; the final note phase reuses
its exact cache. Each complete native run is cached by exact
deck and replay hashes, solver, replay method and rate, fixture, duration, machine
and ngspice version. Cache reads validate the executable, deck, full D31 log,
finite full-duration native vectors, step, rails and solver counters. Numerical failures are retained and never rerun unchanged. An identified
execution-limit failure can receive a new execution identity with inherited
limits and identical physics; its terminated attempt remains retained. Complete
older caches are revalidated and reused. Dense cache files are ignored by Git.

All continuation runs use the Linux workstation, ngspice 47, nice 19 and idle I/O priority
through plugin-kit-spice's four slots and shared timing lock. Continuous studies
now inherit the caller's unlimited CPU time and run as long as needed, as the shared-machine rules
requires. The initial 3600-second cap was the worker's mistake: it terminated the
8 MHz oscillator replay at 3652.703 wall seconds without a complete trace or a
timestep diagnostic. That execution failure is retained separately and does not
count as an unexplained circuit experiment. The original filter attempt also ended at its imposed cap, after 3655.433 wall
seconds; it likewise produced no complete raw plot or timestep diagnostic. Their uncapped replacements were later stopped by the lead because of the
8 MHz breakpoint workload. All terminated attempts remain retained separately.
The experiment ledger blocks launches after three consecutive unexplained failures.
A failed pair counts toward that rule unless its cause is established; changing
the grid identifies a variable, not the cause. Octave refinement never changes
solver tolerances and remains bounded by the stop rule.

The control timing proof with the corrected load passes at L1 and its 1 us half
step. Maximum errors are 0.023359 percent against L3e and 0.021811 percent at
half step. The native cutoff-amplifier fixture passes locally: envelope error
0.000007690 percent, modulation period error 1.386031 ppm, maximum harmonic
error 0.000957 dB and aligned residual -87.520314 dB.

The native pitch fixture collapses at 0.578063 ms, naming keyboard J23, before
the key release. It reaches neither the comparison window nor an approved load
model result. Its cause is unknown and it is not retried or changed.

The oscillator control-grid proof uses L3, reltol 1e-4, trtol 1 and a 2 us maximum
step. The 100/200 kHz pair has maximum period error 18.957163 ppm, harmonic error
0.015061 dB and residual -56.867741 dB. It passes under D47, so the
control grid is 100 kHz. The prior 200/400 and 400/800 kHz pairs and old D40 stop
remain archived; their residuals did not improve consistently. The lead identifies
that floor as oscillator reset-timing noise and restarts the stop audit.

The local mixer load passes under D47 with the actual high-pass input stage attached:
maximum period error 5.107817 ppm, harmonic error 0.015160 dB and residual
-56.869660 dB. This proves the mixer load comparison, while source-grid proof
still requires complete receiving traces. In the historical zero-offset study,
the filter audio pair at 1 and 2 MHz,
with 100 kHz control and L3e, collapses at 62.62 and 62.85 ms respectively, naming
high-pass Q4. It supplies no grid comparison. The prescribed filter ladder
completes L1 and L3 for 0.3 s, but L3h collapses
at 250.01 ms, naming low-pass Q4, and L3q at 125.03 ms, naming high-pass Q4.
The complete candidates cannot be compared to the failed L3e baseline and supply
no qualified filter reference or preview. At that time device names located the
failures without identifying their cause. That study's ledger reached three unexplained failures
since the passing mixer check: the 2 MHz member, L3h and L3q. It blocks L5, L6,
half-step proofs, output studies and the remaining local VCA comparisons. D54
subsequently identified the breakpoint mechanism and restarted the filter audit
with offset control knots, as described below.

Current tables are in [convergence.md](convergence.md); compact evidence is in
`docs/work/block-chain-uniform-study`. The default control prefix completes for 1.570014 s, holding 0.5 s and recording
a full 1 s release. This is the historical prefix on the earlier trims. D55's
calibrated prefix is made again in the chain-note continuation below. D54 set
aside the earlier whole-note experiment. The
implemented export trims at -60 dB or the 1 s release limit, with separate voltage
and listening files, and discloses every accuracy gap. A receiving group's
qualified preview may drive a diagnostic note while its reference gap stays in
metadata. `CUTS_VALIDATED` remains false and the whole-voice note command
continues to refuse unproved reference settings.

## D54 filter continuation with offset control knots

D54 identifies coincident control and audio PWL knots as the cause of the
clock-dependent collapses. Ngspice's breakpoint arithmetic can separate their
breakpoints by two ulps; its next step then cannot advance simulated time.
The source analysis and synthetic reproductions are retained on
`w/ngspice-mechanism` in `docs/work/ngspice-mechanism-report.md`.

The bounded continuation uses the D49 Korg35 cards, original native sources and
original trims from `w/dyadic-grid`. Control knots are at k / rate + 0.25 us for
both 100 kHz and 200 kHz. Audio knots stay at k / rate for both 1 MHz and 2 MHz.
The same offset is held in both members of every comparison, so an audio-grid
comparison holds its control input fixed. Every written control knot must be
more than 1 ps from every audio knot; the actual minimum is approximately 0.25 us.
The unit test
`written_offset_decks_keep_every_control_knot_more_than_one_picosecond_from_audio`
enforces this on all four grid combinations, and preparation checks every deck.

The retained `pair-input-audit.json` records hashes from the actual executable
decks. Both audio pairs have byte-identical control replays, solver and fixture;
removing only their changed audio replay leaves identical deck bytes. The two
control pairs likewise hold their audio replay fixed. The half-step pair holds
every replay and the complete circuit body fixed, changing only the analysis step.

Control interval means are recomputed from the same native piecewise-linear
traces. Neighbouring knot midpoints bound the cells; the first begins at zero
and the last ends at 0.3 s. There is no control knot at zero or at the endpoint.
Ngspice holds the first and last means outside those knot times. The named test
`offset_interval_means_cover_the_native_window_and_reject_invalid_inputs`
checks exact linear means, boundary coverage and invalid input rejection.
The original zero-offset writer is unchanged.

The offset L3q cure completes 0.3 s, and every prescribed ladder rung completes
and passes against L3e on both `hp_out` and `lp_out`. L3e uses reltol 1e-4,
trtol 1 and a 0.25 us maximum step. The cure supplies L3q without another run.

| Rung against L3e | reltol | trtol | Maximum step, us | Worst period error, ppm | Worst harmonic error, dB | Worst residual, dB |
| --- | --- | --- | --- | --- | --- | --- |
| L1 | 0.001 | 7 | 2 | 0.002677364 | 0.000689591 | -86.970032 |
| L3 | 0.0001 | 1 | 2 | 0.001441976 | 0.000520198 | -89.761113 |
| L3h | 0.0001 | 1 | 1 | 0.001441976 | 0.000520198 | -89.761113 |
| L3q | 0.0001 | 1 | 0.5 | 0.001249438 | 0.000346248 | -93.044023 |
| L5 | 1e-05 | 1 | 0.5 | 0.000715351 | 0.000229551 | -97.018842 |
| L6 | 1e-06 | 1 | 0.5 | 0.000706987 | 0.000064283 | -102.356869 |

The preliminary grids also pass at L3e. Each row reports the largest error
across both outputs and all ten measured harmonics. The targets are 58 ppm,
0.1 dB and -55 dB; a more negative residual is better. Native periods use
rising mid-swing crossings over 0.130014 to 0.185014 s. Harmonics use twenty
cycles from 0.130014 s through the existing 96 kHz audio conversion. The
DC-removed, period-aligned residual uses the complete stated steady window,
0.130014 to 0.185014 s. Envelope timing remains measured at the
upstream generators; these results make no filter-output envelope timing claim.

| L3e grid comparison | Worst period error, ppm | Worst harmonic error, dB | Worst residual, dB |
| --- | --- | --- | --- |
| 100/200 kHz control, fixed 1 MHz audio | 0.000111386 | 0.000007988 | -115.899006 |
| 1/2 MHz audio, fixed 100 kHz control | 0.004413711 | 0.000791041 | -72.654600 |

### Chosen filter setting and its scope

L1 is the first passing independent candidate. It is qualified for this 0.3 s
single-VCO fixture at Gear order 2, reltol 1e-3, trtol 7 and a 2 us maximum
step, with 100 kHz control replay offset by 0.25 us and 1 MHz audio replay.
It passes L3e and both grid proofs repeated at L1. D56 identifies the 1 us
comparison as uninformative: the audio knots already bound the steps below it.
The 0.5 us comparison below supplies the further refinement.
The following rounded values are the worst across both filter outputs; every
comparison passes D40 and the owner-accepted D47 residual target.

| L1 proof | Worst period error, ppm | Worst harmonic error, dB | Worst residual, dB |
| --- | --- | --- | --- |
| Against L3e | 0.002677364 | 0.000689591 | -86.970032 |
| Own 1 us cap, identical trace | 0.000000000 | 0.000000000 | -197.140586 |
| 100/200 kHz control, fixed 1 MHz audio | 0.002929900 | 0.000070742 | -100.279326 |
| 1/2 MHz audio, fixed 100 kHz control | 0.002464570 | 0.001099013 | -72.056250 |

All twelve offset runs finish 0.3 s. Revalidation checks complete finite native
vectors, saved steps, rails, full logs and exact deck and raw hashes. Filters
have no independent startup guard; this proof does not add one. The steady
comparison window is stated above. This is a proof over the fixture window,
not the whole 1.570014 s default note or every patch. D54 sets aside both the
prepared 240 ms fallback comparison and the whole-note experiment; neither ran.
The completed original zero-offset L3 audio pair is retained separately.

### Run records and CPU time

The following child CPU counters use wait4 user plus system time, including the
wrapper and slot admission. Wall time includes admission and parsing. Ngspice's
separate total-analysis counter is retained without calling it CPU time.

| Offset case | Child CPU, s | Wall, s | Saved points |
| --- | --- | --- | --- |
| cure-L3q | 393.959560 | 1912.541446 | 1,659,231 |
| L3e | 508.889841 | 2232.640286 | 2,197,717 |
| preliminary-control-200k | 586.603438 | 2258.866884 | 2,287,700 |
| preliminary-audio-2MHz | 1209.587691 | 3706.831529 | 3,129,409 |
| L1 | 384.986729 | 955.361750 | 1,650,390 |
| L3 | 388.097763 | 1414.647714 | 1,659,218 |
| L3h | 374.520654 | 813.844082 | 1,659,218 |
| L5 | 391.270723 | 1164.831815 | 1,674,560 |
| L6 | 306.041785 | 410.503454 | 1,707,482 |
| half-L1 | 324.663120 | 395.780175 | 1,650,390 |
| chosen-control-200k | 390.003612 | 457.846248 | 1,800,348 |
| chosen-audio-2MHz | 856.110620 | 947.085455 | 3,120,010 |

The [compact result index](../work/filters-l3-evidence/offset/results.json)
contains every solver, rate, offset, knot separation, deck hash, raw hash, log
hash and run-record path. Full logs, exact commands and individual harmonic
arrays are beside it. Dense decks, raw files and exact copies of both native
input caches remain in ignored local caches. The
[worker report](../work/filters-l3-report.md) records checks, commits and the
lead-requested timing-lock pause. That worker's final audio run finished normally;
only no-lock measurement and reporting followed it. The new chain-note brief
authorises the continuation below on the Linux workstation through the shared slots.

This continuation uses `cargo run -p ms20-lab --example filters_l3` and the
evidence directory's `study.py`; the generic `block-chain-uniform` command
still uses the historical zero-offset replay by default. No part, trim, device
card, solver rung or ngspice installation changed. The output stage and complete
note were pending at that checkpoint. `CUTS_VALIDATED` remains false.

## Chain-note continuation of D56

The filter comparison retains every byte of the D56 L1 deck and its inputs,
changing only the transient maximum step from 2 us to 0.5 us. Both native
outputs pass D40 and D47 over the same 0.3 s fixture and steady window.
The new trace has 1,650,463 finite points and a largest accepted step of
0.448786 us. Its child CPU time is 386.591366 s and wall time is 1383.510041 s.
CPU means wait4 user plus system time, including wrapper and slot admission;
ngspice's analysis counter is retained separately.

| Filter output, 0.5 us against 2 us | Period error, ppm | Worst harmonic error, dB | Residual, dB |
| --- | --- | --- | --- |
| hp_out | 0.001901500 | 0.000052148 | -98.084204 |
| lp_out | 0.002533490 | 0.000193554 | -97.918807 |

The [native run](../work/chain-note-evidence/filter-half-0.5us.json) and
[comparison](../work/chain-note-evidence/filter-half-0.5us-against-L1-filters.json)
retain the deck, raw and log hashes and every harmonic. The original input
files also have verified copies in this task's ignored cache;
[retained-inputs.json](../work/chain-note-evidence/retained-inputs.json) maps them.

The default note uses D55's current `Trims::FACTORY`, key 24, both default
sawtooth mixer levels, the D28 held start, a key press at 0.070014 s, a 0.5 s
hold and a complete 1 s release. Its control and oscillator traces are made
again at L1 and L3 respectively; both complete 1.570014 s and pass their
native start guards. Control uses 157.655762 s of child CPU and oscillators
858.693163 s. Their records, full logs and guards are in
`docs/work/chain-note-evidence/note-control*` and `note-oscillators*`.

The bounded driver is `crates/ms20-lab/examples/chain_note.rs`, with the study
phases in `docs/work/chain-note-evidence/study.py`. Control replays use a
0.25 us offset and native interval means; audio replays retain the zero-offset
grid. Preparation reads back every written replay knot and requires more than 1 ps
between control and audio. The named test
`every_written_output_and_local_cut_replay_keeps_control_knots_away_from_audio`
enforces the four control/audio grid combinations and rejects coincident and
nonfinite knots. The historical generic driver retains its old behaviour.

New runs are cached by the executable deck, replay and native input hashes,
machine and ngspice version. The default and single-VCO diagnostic have
byte-identical control decks, so the latter reuses the calibrated control
trace. Its record names the original run and charges no second simulation
CPU time. The test
`the_default_and_single_vco_notes_have_identical_control_decks_for_cache_reuse`
enforces that equality.

### Output group qualification

The complete VCA, Q19 and its emitter amplifier, main output, volume network
and D17 headphone input loads qualify at L1 on the retained 0.3 s single-VCO
fixture. This is Gear order 2, reltol 1e-3, trtol 7 and a 2 us maximum step,
with 100 kHz controls offset by 0.25 us and 1 MHz audio. The original filter
and control traces and their original trims remain fixed throughout this
qualification; the calibrated full note uses its own new inputs above.

The output has its driving period at the saved LP input. Its main output's
harmonics and aligned residual are scored; the VCO periods and generator
times belong to their native groups. Applying the VCO's 0.1 V amplitude guard
to the 66.4 mV main output interrupted the first measurement. The correction
uses the saved input and remeasures the same raw files. The named test
`output_harmonics_use_the_drive_period_without_weakening_the_oscillator_amplitude_guard`
enforces this distinction and rejects NaN, short and missing vectors.

| Output rung against L3e | Worst harmonic error, dB | Residual, dB |
| --- | --- | --- |
| L1 | 0.000480058 | -97.084970 |
| L3 | 0.000478005 | -97.125775 |
| L3h | 0.000478005 | -97.125775 |
| L3q | 0.000333301 | -100.257268 |
| L5 | 0.000324096 | -100.559067 |
| L6 | 0.000177416 | -105.839068 |

L1's largest accepted step is 0.329375 us. Its refinement uses a 0.25 us cap,
below that maximum and the 1 us audio knot spacing, and passes with 0.000479816 dB
and -97.087947 dB. The test
`test_proof_refines_accepted_steps_below_audio_knots_and_rejects_invalid_inputs`
enforces the selection. The orchestration was restarted after L3h completed
to apply it; every completed run was reused and no simulation was interrupted.

| Output replay proof | Worst harmonic error, dB | Residual, dB |
| --- | --- | --- |
| L3e, 100/200 kHz control | 0.000005501 | -133.664717 |
| L3e, 1/2 MHz audio | 0.000761791 | -90.020496 |
| L1, 100/200 kHz control | 0.000052176 | -116.256167 |
| L1, 1/2 MHz audio | 0.001166915 | -87.855922 |

All twelve output runs complete 0.3 s. They use 4470.337687 s of child CPU in
total. The [result index](../work/chain-note-evidence/output-results.json)
retains each solver, input separation, deck, raw and log hash, CPU, wall time
and accepted step. The [complete study](../work/chain-note-evidence/output-study.json)
retains every harmonic and both grid proofs. Each comparison uses the D40
steady window, 0.130014 to 0.185014 s; harmonics use twenty cycles and residuals
the complete window through the existing 96 kHz conversion.

### Default note stopped at the required whole-voice comparison

The calibrated control and L3 oscillator groups complete the full note above.
The same 1.570014 s single-VCO diagnostic also completes as a whole voice at L1
and through the chain's L1 oscillator group. The native generator times agree
within 0.010422 percent, but both native VCO periods exceed D40's 58 ppm limit.
The steady measurement window was fixed before these runs at 0.130014 to
0.185014 s; generator timing retains the actual key release at 0.570014 s.

| Native period | All-L1 chain, ms | Whole voice at L1, ms | Error, ppm |
| --- | --- | --- | --- |
| VCO1 | 1.909832213 | 1.909630005 | 105.888627 |
| VCO2 | 1.910335588 | 1.911002310 | 348.886192 |

This is the first required divergence, in the oscillator group with replayed
controls and the filter input load. It does not isolate one electrical cut.
The represented steady input differences project to only 0.775 ppm from CV
and 8.542 ppm from exponential control, whereas native cycle-period RMS
variation ranges from 430 to 1205 ppm. Both L1 oscillator start guards fail.
The initial CV also differs: 4.19158 V in the replayed group and -0.38220 V
in the whole voice before the D28 held start settles. D41's loose-solver
reset jitter and startup-state sensitivity confound attribution to a load
approximation; the present evidence cannot separate them.

The brief requires stopping at a cut over budget. No all-L1 filter or output
run followed, and the calibrated full-note filter run was deliberately
interrupted. This was not a reported timestep collapse. SIGINT skipped the
batch write and rusage; the old runner then raised on the missing raw before
retaining final child CPU or wall time. Those counters and final simulated
time are unavailable; the last observed ngspice process CPU was 00:52:48.
The corrected runner retains resource counters on validation exceptions and
refuses further cases after the recorded stop; a named Python test enforces it.

The whole-voice column validator initially counted only its first .save list.
It now checks all 42 written columns, including eight panel normals. The
original invalid metadata is retained, and the unchanged deck, raw and log
pass the corrected native checks without a second simulation. The named test
`whole_voice_column_metadata_includes_panel_normals_from_every_save_statement`
enforces the complete list.

The [result index](../work/chain-note-evidence/chain-note-results.json),
[partial required comparison](../work/chain-note-evidence/whole-comparison.json)
and [native diagnostic](../work/chain-note-evidence/prefix-native-diagnostic.json)
retain the limits, logs, hashes and measured CPU times. The completed runs use
6933.563042 s of child CPU, excluding historical inputs and the interrupted
run. Dense decks and raw plots occupy approximately 3 GiB in this worktree's
ignored `docs/work/chain-note-evidence/cache`. No WAV was exported, and the
main-output comparison remains unmeasured. Further work needs the lead's
decision on separating L1 numerical variation from electrical cut costs.
