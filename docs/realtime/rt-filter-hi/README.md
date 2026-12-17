# REV 1 filter candidate evidence

All numeric runs and files in this directory were made on the Linux workstation on 2026-11-08.
The production code is commit `182fbf4`, based on `430ffb450ed820ca190dce7e68f6694686dd0897`.
The final report commit tightens the device-Jacobian test's ceiling without changing production
arithmetic. Rust is 1.97.1; plugin-kit-circuit is pinned at `f3973bea670d984731f75a36402e190da76a485f`.

`paired-a.csv` and `paired-b.csv` contain two consecutive timing passes, each with five runs
of each successful setting. Their logs include uptime before and after, the operating-point
criterion warning, and the high-PEAK cap which makes the command exit 1. The benchmark holds
the timing lock exclusively. No audio device, system setting or other process was changed.
The initial timing passes with extra diagnostic decimation or heavy DAW contention are excluded.

`retained-patch-failure.log` is the independent exact-name rerun of the existing failing test.
`checks.txt` records the full workspace check's outcome and the new tests' results.
`listening-verification.txt` records the Windows machine's successful page/audio fetch and
content checks. The WAVs and their per-file hashes are in `preview/rt-filter-hi/record.json`.
