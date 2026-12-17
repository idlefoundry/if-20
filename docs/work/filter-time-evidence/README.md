# Filter clock experiment evidence

All new files were made on the Linux workstation on 2026-11-04. The branch starts at
`w/korg35-devices`, commit `3dab04c`. The task and D49 to D50 were read from main.
No circuit, card, trim, solver rung or production Rust source was changed.

`fixture.json` identifies the exact retained D48 executable deck and its hash.
Preparation requires that hash, recognizes exactly the three replay sources,
checks every finite, increasing original timestamp and every unchanged voltage
token, inserts each source's own initial value at zero, and shifts its original
points by 20 ms. Decimal addition is rounded once to binary64 and printed at
round-trip precision; common original knots therefore remain common. The
existing time-zero point moves to 20 ms. No averaging or resampling is repeated.
The three original source lengths total 360,003 points. Each gains one hold point.
The only analysis change is the stop time from 0.3 s to 0.32 s; the print increment
and maximum step remain 0.5 us. Every other fixture byte is compared unchanged.

`shifted.json` and `ngspice.log` record the single experimental run. The
diagnostic and finite raw data both end at the original simulated time of
125.03 ms, now only 105.03 ms through the original replay. The circuit prediction
was 145.03 ms, so the result meets the clock prediction. This establishes the
clock dependence; it does not identify the exact ngspice code defect.
The diagnostic still names `j2sk94-instance j_hp_ic9_q4`.

The recorded 424.730 s is ngspice's `Total analysis time (seconds)` counter,
the same counter called analysis CPU time in D48. It is not an independent
process CPU measurement. The cached manual, section 12.10.2, page 374, says
OpenMP builds use wall-clock `ftime` instead of summed process CPU time.
End-to-end wall time was 602.927 s, including admission waiting. No second run
was made to repair the missing independent CPU instrumentation.

`manual.json` records the cached manual's identity, the relevant sections and
the proposed cure. No documented direct minimum-step or clock-precision setting
was found. `TMAX` controls the ceiling; the explicit ceiling overrides
`nostepsizelimit`. `INTERP` and `numdgt` affect output, while `newtrunc` changes
the error estimator. None documents a remedy for an unrepresentable clock
increment, so no optional cure run was made. The proposal is an ngspice change
that makes breakpoint comparisons aware of representable clock spacing and
ensures a positive step actually advances time, preserving this rung's ceiling
and tolerances. It requires investigation and validation outside this task.

The commands below ran at nice 19 under `ionice -c3`. Builds and checks used
`CARGO_BUILD_JOBS=4`, `CARGO_TARGET_DIR=~/.cache/ms20-target-filter-time`,
`REQUIRE_NGSPICE=1` and `MS20_CHAIN_SHARE_SLOTS=1`. The simulator used the repository
wrapper and therefore the same four shared slots and shared timing lock as the kit.

```text
python3 docs/work/filter-time-evidence/experiment.py prepare BASELINE_DECK
python3 docs/work/filter-time-evidence/experiment.py run
python3 docs/work/filter-time-evidence/experiment.py test
cargo fmt --all -- --check
cargo clippy --offline --workspace --all-targets -- -D warnings
cargo test --offline --workspace -- --skip every_manual_patch_joins_and_converges_for_25_ms_with_the_d28_start --skip retained_manual_gate_records_match_every_current_deck_and_complete_all_14_runs --skip cached_patch_gate_rechecks_deck_log_native_vectors_measurements_and_tool
```

Preparation requires a fresh local cache directory. The run marker prevents
accidentally repeating the single experiment. The original baseline deck location
is in `fixture.json`. Dense decks and raw data stay in the ignored `cache/shifted`
directory; the checked-in hashes and preparation script identify and reproduce them.
`checks.json` records check results, exact exclusions and log hashes. The unit
tests cover the initial hold, preserved values, finite increasing source times,
and finite, complete, increasing raw data, including missing and truncated files.
The simulator log retains its original whitespace to preserve its recorded hash.
