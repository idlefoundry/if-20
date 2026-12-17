On 2026-11-04 on the Linux workstation, w/dyadic-grid started at w/filter-time commit 50d427d after reading main's D45 to D51.
The retained native control and oscillator traces reproduced every original L3q replay byte before resampling.
The existing centered interval-mean method rebuilt audio at 2^-20 s and both controls at 2^-17 s.
The named written_dyadic_knots_and_differences_are_exact_across_clock_boundaries test checks every written timestamp, adjacent spacing and selected distant differences.
Preparation repeats the exact timestamp and spacing checks on the actual fixture.
The stop is exactly 39322 / 131072 s, or 0.3000030517578125 s; native endpoint values cover the extra approximately 3.052 us.
The unchanged 0.5 us print increment and maximum step are not exact binary fractions; fixed device time constants also remain unchanged.
Every fixture byte outside the replay sources and analysis stop is unchanged, including cards, trims and solver options.

The single L3q run collapsed: ngspice printed 0.18029 s and j2sk94-instance j_hp_ic9_q4, with an attempted step of 6.25e-19 s.
The exact raw endpoint is 0.18029022216796875 s; all 950,848 saved points and all ten vectors are finite.
The proposed cure fails for this case: rounded decimal knot times are not the mechanism tested, and no replacement cause was investigated.
L3e and grid halvings were not run because L3q collapsed.
Ngspice's Total analysis time counter was 156.761 s; separately metered child CPU was 131.688 s and wall time including admission was 233.960 s.
The fixture, source identities, executable and raw hashes, full log, commands and check records are in docs/work/dyadic-grid-evidence; dense files remain in its ignored cache.

Fmt and workspace clippy with warnings denied pass in debug; REQUIRE_NGSPICE=1, four build jobs, nice 19 and idle I/O priority were used throughout.
The complete workspace suite passes: 162 passed, zero failed, one existing ignored test and three named exclusions; the three dyadic unit tests and four existing experiment tests also pass.
The harness interrupted the first workspace attempt during recording tests; its log is retained, and the completed rerun reused caches without repeating the experiment.
Excluded as briefed: every_manual_patch_joins_and_converges_for_25_ms_with_the_d28_start.
Excluded as briefed: retained_manual_gate_records_match_every_current_deck_and_complete_all_14_runs.
Excluded as briefed: cached_patch_gate_rechecks_deck_log_native_vectors_measurements_and_tool.

Commit be3efb2 prepares and verifies the dyadic fixture; ad5beee records its collapse and stops the experiment.
This report commit records the completed checks and final stopping state; nothing was pushed or merged.
