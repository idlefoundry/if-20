# Working in ms20-circuit

The Korg MS-20's voice transcribed into SPICE and simulated in ngspice 47, as the ground truth
for a circuit-derived plug-in. Read `docs/brief.md` (the frozen baseline) and the last records
of `docs/decisions.md` first. If you are a worker, your task's brief is `docs/work/<task>.md`;
it says what you may touch.

## Shared machines

The lab's machines run other simulations and builds beside yours.

- **Priority.** Run heavy work at the lowest priority (`nice -n 19`, `ionice -c3`) with
  `CARGO_BUILD_JOBS=4`.
- **ngspice** only through `plugin-kit-spice` (the lab) or `scripts/ngspice.sh` (by hand), which
  share the machine's simulation slots and timing lock. Never start ngspice any other way.
- **Processes.** Kill only your own, by exact PID, after reading the command line
  (`ps -o pid,ppid,args -p PID`) in a separate command. Never `pkill -f` or `pgrep -f | kill`.
- **No system settings,** packages, real-time limits or audio devices. Don't touch other
  agents' processes, branches or worktrees.
- **Record the machine** that made every reference file.
- **No fixed time-chunking and no fixed pauses.** Run a simulation as long as it needs; the
  slots and the lock do the sharing.

## Off limits

- Don't download anything without the owner's approval through the lead; don't disassemble or
  inspect installed software.

## Git

- One task, one branch, one worktree beside the checkout (never inside it), its own
  `CARGO_TARGET_DIR`.
- Commit small steps as you go; nothing left uncommitted at the end.
- Workers never push, merge or touch `main`, other branches or any remote. The lead merges.
- `docs/decisions.md` and `docs/work/STATUS.md` are the lead's. Put proposals in your report.

## Checks

`cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` and
`cargo test` for what you touched, in debug. Tests needing ngspice skip without it unless
`REQUIRE_NGSPICE=1` is set; set it here. Every check fails on NaN, short input or a missing
tool; never write that a check exists unless a named test enforces it.

## Writing

Whole sentences. No run-together numbers or abbreviations ("R105 15k", never "R10515k"), no
invented acronyms. Records short; experiments in reports, not in `decisions.md`.

## When to stop

Three experiments in a row without an identified cause, two hours on one failure, or anything
outside your task: stop, commit, and write your report. Never answer a failure by tightening
tolerances or by adding experiments.
