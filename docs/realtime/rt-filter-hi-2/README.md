# Timing evidence for the HI REV 1 filters from their own equations

Each CSV is one run of `scripts/realtime/bench_filter_hi2.sh crates/ms20/tests/fixtures/rt-filter-hi-period.txt 2 FACTOR`
on the Linux workstation (AMD Ryzen 7 7800X3D), 8 November 2026: release with `debug = 1`, nice 19, idle I/O,
the exclusive timing lock, one thread, paced at 256 frames and 48 kHz, five 2 s runs a case.
Its log holds `uptime` before and after. Another program (a DAW's helpers, at nice -8 and
five to seven cores) ran beside every pass and does not take the lock: the load average was 13
to 20 throughout, so these are upper bounds.

| File | Code | Factor |
|---|---|---|
| cost-4x-pass-a.csv | 13411bb | 4 |
| cost-4x-pass-b.csv | 01f6f00 with the bench's on-CPU column | 4 |
| cost-8x-pass-a.csv | the same | 8 |
| cost-4x-pass-c.csv | 0a43600 (the final model and path) | 4 |
| cost-4x-pass-d.csv | 0a43600 | 4 |

Columns: the case, the factor, the run, the 256-frame blocks timed, the mean time a 48 kHz
sample (us), the worst block (us), the thread's time on a CPU a sample (us, from
`/proc/thread-self/schedstat`; absent in pass A), the solves, the Newton iterations, the most in
one solve, and the solves that reached the cap (zero in every run).
