# Exact dyadic replay experiment

All new evidence is made on the Linux workstation on 2026-11-04. The branch starts at
`w/filter-time`, commit `50d427d`; main's D45 to D51 and the current brief were
read before switching. Production circuit and solver code is unchanged.

`dyadic_grid.rs` is a preparation-only example. It requires the D50 original
executable hash and validates the retained control and oscillator records with
the existing loader. Rebuilding the original 1 MHz and 100 kHz replays must
match every original byte. It then uses the same centered native interval
integration at 2^20 Hz for mixed audio and 2^17 Hz for both control sources.
The unit test `written_dyadic_knots_and_differences_are_exact_across_clock_boundaries`
parses every written knot back to exactly k times 2^-n, checks every adjacent
difference and selected distant differences, and checks the serialized stop.
The preparation repeats these checks on all actual replays before writing.

The first common grid point beyond 0.3 s is 39322 / 131072 s, exactly
0.3000030517578125 s. Each retained native vector ends at 0.3 s; its endpoint
is held for the additional 3.0517578125 us before the existing centered mean
integration. No initial hold or time shift is added. This endpoint extension
is the only source change beyond the specified resampling. The native source
event times are retained in their values, not introduced as replay breakpoints.

The L3q print increment and maximum step stay at 0.5 us; L3e uses its original
0.25 us if L3q completes. These decimal times are not exact binary fractions,
but changing either would change the prescribed solver rung. Device transit
times and other circuit time constants also remain unchanged. All explicit
replay times, their intervals, the analysis start and the stop are dyadic.
`fixture.json` records source identities, native raw hashes, replay hashes and
the common SHA-256 of every fixture byte outside the replays and analysis.

All commands use nice 19, idle I/O priority, CARGO_BUILD_JOBS=4,
CARGO_TARGET_DIR=~/.cache/ms20-target-dyadic-grid,
REQUIRE_NGSPICE=1 and MS20_CHAIN_SHARE_SLOTS=1. Cargo is offline throughout.
The exact preparation invocation is in `preparation.log`.

```text
cargo test --offline -p ms20-lab --example dyadic_grid
python3 docs/work/filter-time-evidence/experiment.py test
python3 docs/work/dyadic-grid-evidence/experiment.py L3q
python3 docs/work/dyadic-grid-evidence/experiment.py L3e
```

The last command is permitted only after L3q completes; the runner enforces
this condition and refuses to repeat either case. It uses scripts/ngspice.sh,
the same four slots and shared timing lock as the kit and the prior experiment.
Dense decks and raw data remain in ignored `cache/L3q` and, if run, `cache/L3e`.
Each result records the executable, log and raw SHA-256, complete finite raw
timeline summary, full diagnostic, ngspice analysis counter, elapsed wall time
and separately metered child user and system CPU including wrapper admission.
The prior raw reader's named tests reject missing, truncated, nonfinite and
nonmonotone data. Missing simulator output or an unexplained short run raises
an error and leaves a running marker that prevents an accidental retry.

L3q collapsed; `L3q.json` and `L3q-ngspice.log` retain the result. The raw
endpoint is exactly 0.18029022216796875 s; the diagnostic prints 0.18029 s and
names j2sk94-instance j_hp_ic9_q4. No L3e or grid-halving run followed.
`checks.json` records the completed debug checks, named exclusions and hashes.
The first workspace attempt was interrupted by the harness during the recording
tests; its incomplete log is preserved separately. The complete rerun reused
finished caches and passed all 162 tests, with one existing ignored test and
the three briefed patch exclusions. This rerun did not repeat the experiment.
