# The third convergence study

This task changes only the board parasitic: the lab's `STRAY_CAPACITANCE` is 1 pF,
written as `.option cshunt` in each voice, patch and section deck. Device cards
and their data-sheet fixtures have no board parasitic.

The Linux workstation's load exceeded 24 at preflight. Windows, lab-windows, was idle,
with three percent CPU load, no simulator and 305 GB free. All study cases and
all paired movement measurements run on Windows using ngspice 47 at
`C:\Spice64\bin\ngspice_con.exe`. Their remote root is
`C:\Users\lab\ms20-runs\convergence-3-20261007`. The local runner log is
`runner.log`, the final selection record is `study.json`. Native rawfiles stay
local and ignored; exact decks, logs, counters, metadata and accounting remain.

The Windows helper is linked against the actual cached plugin-kit-spice source
at `15e79be7117aa4a047205c07d2a3fed2344bc30e`, whose SHA-256 is
`3ea34a40ac1d3dbb57c3bf0f9151ff684929900215bd2bdc1a64fb4c621c1290`.
No dependency is downloaded. The native kit owns Windows' four shared slots;
the CPU wrapper also holds the shared timing lock, enforces below-normal
priority and verifies a 1200 user CPU-second job limit before launch. Total
child user plus system time is recorded separately.

`runner.rs` generates the exact study decks and collects transported runs
through the lab's unchanged measurements, collapse classifier, targets and
selection. `retained_on_machine` requires the explicitly recorded simulation
machine and exact deck, setup, solver, duration and ngspice version. The local
machine is never substituted for the machine that produced a rawfile.

The four cases and seven rungs repeat the second brief exactly. L3e is the
comparison baseline, never a selectable self-comparison; L5 is informational.
A collapse is retained as a result. No extra remedy follows a target miss.

All 28 prescribed runs are recorded: ten complete and eighteen collapse, at
4,139.297 child CPU s total. L3e completes only bright, so there is no eligible
reference or preview and no half-step proof. Rejected fractions fell in seven
of 28 historical case/rung comparisons; the second study used the Linux workstation, so the
comparison does not isolate capacitance from the machine change. The current
[convergence tables](../../circuit/convergence.md) contain every outcome and gap.

## Retained records

Each study directory retains `input.cir`, the exact executable `circuit.cir`,
the simulator log, declared settings, Windows limits and child accounting,
the kit result, and its evaluation or collapse record. The preparation commit
in settings is the source of the deck; `analysis_commit` records later read-only
analysis. Rawfiles are ignored and remain in this worktree and the Windows
task directory. A fresh clone has the evidence and tables, but needs the matching
rawfiles for waveform reanalysis.
Retained text logs normalize line endings and trailing whitespace; the original
Windows logs remain in the remote task directory. No diagnostic or counter is removed.

The movement record contains four additional paired simulations, with the
capacitance plain and low-pass results reused from L3. It retains the same-machine
VCO shifts, the unproved high-pass mean shift, and the unavailable envelope and
low-pass shifts. The [required checks](checks.md) describe the separate short
section and patch tests on the Linux workstation. The [patch-gate records](patch-gates/results.json)
were collected from the fourteen completed test runs, without another simulation.

## Build and reanalyse

Run these commands from the worktree root. Check `nice` first and lower priority
to 19 if necessary; do not add another nice adjustment if already at 19.

```sh
ionice -c3 python3 docs/work/convergence-3-study/build.py
ionice -c3 target/convergence-3/runner study
ionice -c3 target/convergence-3/movement collect
ionice -c3 python3 docs/work/convergence-3-study/summarise.py
```

The build uses `CARGO_TARGET_DIR=target/convergence-3`, `CARGO_BUILD_JOBS=4`,
offline Cargo and debug libraries, then compiles the three standalone collectors
with `rustc -D warnings`. The subsequent commands only reanalyse retained
records; they do not run ngspice. `summarise.py` rebuilds the current convergence
document and restores both historical studies from `a79b734`.

## Repeat the prescribed simulation in fresh directories

A new experiment must use fresh local and Windows directories. Check the
machines' load first as the brief requires, and keep all four cases on one
machine. This native harness requires lab-windows and its recorded ngspice
47 path. It refuses an existing per-run Windows directory; it never overwrites
these retained simulations.

Set `CONVERGENCE_3_RECORDS` to a new local output directory and
`CONVERGENCE_3_WINDOWS` to a new absolute Windows task directory. Create both
parent directories, then run the offline build above and
`target/convergence-3/runner prepare`. The same variables are used by the
preparation, transport, collection and movement helpers.

Copy `native.rs` and the already cached `plugin-kit-spice/src/lib.rs` at
revision `15e79be7117aa4a047205c07d2a3fed2344bc30e` to that Windows parent, naming
the latter `plugin-kit-spice.rs`. Check its SHA-256 against the value above on
both machines; do not fetch a dependency. In PowerShell, set the build process
to BelowNormal priority and compile in that directory:

```powershell
[Diagnostics.Process]::GetCurrentProcess().PriorityClass = 'BelowNormal'
rustc --edition=2024 --crate-name plugin_kit_spice --crate-type=rlib plugin-kit-spice.rs -D warnings -o libplugin_kit_spice.rlib
rustc --edition=2024 native.rs --extern plugin_kit_spice=libplugin_kit_spice.rlib -D warnings -o native-runner.exe
```

Back in the local worktree, `ionice -c3 python3
docs/work/convergence-3-study/native.py` transports the decks and runs all seven
rungs, four cases per rung, through the pinned native kit. It sets only
`NGSPICE_SLOTS_DIR` to Windows' real machine-wide cache; the CPU wrapper holds
the shared timing lock. User plus system child time, the verified user CPU
limit, and simulator statistics are transported with every result.

For the authorized paired measurements, run `target/convergence-3/movement
prepare`, then `ionice -c3 python3 docs/work/convergence-3-study/movement.py`,
then `target/convergence-3/movement collect`. The plain and low-pass after
records reuse the already completed L3 cases. No half-step proof or additional
remedy follows a no-choice result. This study stopped at that boundary.
