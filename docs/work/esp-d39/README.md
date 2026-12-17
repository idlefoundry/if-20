# D39 converter fixture endpoint

Main is merged at `ca06896`, including D39. The asserted converter fixture
ends at 1000 Hz, the highest passing candidate among 1000, 1050 and 1100 Hz.
The 1 mV guard, 200 ms wait, integer-cycle windows of at least 100 ms and
three cycles, cards, parts, trims and solver options are unchanged.

Both new traces complete on the Linux workstation with ngspice 47, through the pinned kit's
four shared slots and timing lock, at nice 19 under `ionice -c3`. Each has a
600 CPU-second limit, default tolerances, Gear order 2 and a 5 us maximum step.
The 1000 Hz trace is reused from the cache and revalidated by the lab.

| Candidate, Hz | Mean change, mV | 1 mV guard | Child CPU s | Accepted points |
|---:|---:|---|---:|---:|
| 1000 | 0.416106 | Pass | Cached; original cost unavailable | 308363 |
| 1050 | -1.049800 | Miss | 61.491 | 322925 |
| 1100 | 1.805920 | Miss | 58.483 | 327873 |

[Records](records.json) retain the means, extrema, cache keys and deck hashes;
`candidates/` retains both new decks, logs and CPU accounting. The public lab
command reports the exact unchanged guard error for each missed probe.
The six asserted points are 10.5, 10.6, 50, 100, 500 and 1000 Hz, with fixed
expected pulse counts. No point is silently dropped at test runtime.

D39 removes the 1150 Hz assertion and its former 99% ceiling-coverage
assertion. [esp.md](../../circuit/esp.md) now gives the D38 measurements and
reports 1150 Hz as a ceiling finding from the existing
[two-second trace](../esp-settling/README.md): up to 8.176168 mV mean change,
later means 8.413430680 to 8.423010787 V, and a final 2.027549 mV change.

Formatting, Clippy and the full debug workspace suite pass. The suite has
107 passes, zero failures and zero ignored tests with `REQUIRE_NGSPICE=1`,
including all 31 device tests and the actual D28 voice gate. The
[check record](checks.json) and [full log](workspace-tests.log) retain the
commands and results. The existing CPU wrapper caps each simulator at 600
seconds while preserving the voice gate's lower 120-second limit.

Reproduce a candidate with `ms20-lab esp-converter <Hz>`, using the existing
CPU wrapper through the kit and this worktree's cache. Missed probes return
their measurement guard's error; they are recorded findings. No calibration
or convergence ladder resumes. The changes are committed and work stops.
