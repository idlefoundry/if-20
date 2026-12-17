# D38 converter settling check

Main is merged at `3ba25bb`, including the lead's adopted D38 generic BJT set
and D35's R169 correction. This check changes no card, part, trim or option.
The requested longer measurement wait has no supported choice in the bounded
trace below. Selecting an isolated passing pair would conceal later drift.

One 1150 Hz, 0.4 V peak converter trace extends the existing reviewed deck
from 400 ms to two seconds, using the same ideal rails, printed C5, midpoint
trims, panel settings, 25 C, default tolerances, Gear order 2 and 5 us maximum
step. The Linux workstation runs ngspice 47 through the pinned `plugin-kit-spice`; its four
shared slots and timing lock are unchanged. The process has a 600 CPU-second
limit. It completes normally, and the ESP log, finite vectors, rails, saved
steps and full endpoint pass the existing validators.

The retained [deck](circuit.cir), [log](ngspice.log) and [record](record.json)
show 308.325 child CPU seconds, 1,691,024 accepted and 500,118 rejected points.
Rejected / (accepted + rejected) is 22.824536 percent. The smallest saved step
is 71.566975 ps. The binary trace remains in this worktree at
`target/convergence/esp-settling-1150/plot0.raw`.

The window length is the stated constant `WINDOW_SECONDS = 0.1` in
`windows.py`: exactly 115 input cycles. The script integrates linearly
interpolated native samples with time weighting; no resampling or wider
averaging window is used. It checks adjacent windows at each input-cycle
boundary and reports whether all subsequent pairs continue to meet 1 mV.
The preceding helper's strict raw reader rejects NaN, short or extra input;
the lab's transient validator also checks the complete diagnostic plot.

## Bounded outcome

No persistent 1 mV settling time is established within two seconds.
The [window record](windows.json) includes these nonoverlapping pairs:

| Previous / final windows, ms | Previous / final mean, V | Signed difference, mV |
|---|---|---:|
| 200–300 / 300–400 | 8.419066156 / 8.417702463 | -1.363694 |
| 500–600 / 600–700 | 8.417517918 / 8.417447429 | -0.070489 |
| 700–800 / 800–900 | 8.416116143 / 8.422347484 | 6.231341 |
| 1100–1200 / 1200–1300 | 8.415739486 / 8.416092752 | 0.353266 |
| 1800–1900 / 1900–2000 | 8.417521897 / 8.419549446 | 2.027549 |

The worst cycle-aligned pair after 200 ms differs by 8.176168 mV, between
680.869565–780.869565 ms and 780.869565–880.869565 ms.
Later final-window means range from 8.413430680 to 8.423010787 V. Thus the
converter test's separate 0 to 8.4 V mean-range guard would also reject a
later window in this measured range, even when a particular pair meets 1 mV.
This is observed bounded evidence, not an assertion about the infinite-time
limit or a diagnosis of its cause. The settling and range guards remain intact;
no production wait is chosen, and no additional circuit experiment follows.

## Reproduction

Run at nice 19 under `ionice -c3`, with `CARGO_BUILD_JOBS=4` and this branch's
`CARGO_TARGET_DIR=target/convergence`:

```sh
ionice -c3 python3 docs/work/esp-settling/build.py
ionice -c3 target/convergence/esp-settling-measure docs/work/esp-settling/circuit.cir /absolute/fresh/run
ionice -c3 python3 docs/work/esp-settling/windows.py /absolute/fresh/run/plot0.raw
```

The runner strips only the retained deck's control block and writes the same
two-second transient plus `rusage all` through the kit. The production converter
still uses its existing 200 ms wait and integer-cycle window of at least
100 ms and three cycles; its 1 mV guard and every other acceptance check are
unchanged.

The test launcher is retained as `checks-ngspice.sh`; the kit invokes it via
`NGSPICE`, and it caps a process at 600 CPU seconds while preserving any
existing lower limit, including the voice gate's 120 seconds. The initial
workspace attempt tried to raise that inherited limit and exited before
ngspice in the voice test. Its log is retained separately as
`workspace-tests-initial.log`; the corrected full-suite rerun is authoritative.

## Workspace checks

`cargo fmt --all -- --check` and
`cargo clippy --offline --workspace --all-targets -- -D warnings` pass in debug.
`REQUIRE_NGSPICE=1 cargo test --offline --workspace --no-fail-fast` finishes with
106 passes, one failure and no ignored tests. All 31 device tests, the actual
D28 voice gate, every other suite and both doc-test targets pass. The sole
failure is `esp_converter_tracks_from_the_hysteresis_boundary_to_the_manual_cv_range`:

```text
converter CV did not settle within 1 mV between integer-cycle windows: previous 8.419066156 V, final 8.417702468 V, difference -0.001363689 V
```

The full [test log](workspace-tests.log), [Clippy log](clippy.log) and
[exit-status record](checks.json) are retained. Verified existing raw caches
remain in this worktree; every cache key includes the complete deck, analysis,
simulator and machine, and cache reads rerun the existing validators.
No test target is skipped. Work stops with bounded negative evidence, rather
than claiming a passing suite or changing any acceptance target.
