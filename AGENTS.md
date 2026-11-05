# Working in ms20-circuit

The Korg MS-20's voice transcribed into SPICE and simulated in ngspice 47, as the ground truth
for a circuit-derived plug-in. Read `docs/brief.md` (the frozen baseline) and the last records
of `docs/decisions.md` first. If you are a worker, your task's brief is `docs/work/<task>.md`;
it says what you may touch.

## The machine is shared

omarchy runs other agents' simulations and builds beside the owner's work.

- **Priority.** Sessions here start at nice -8: `nice -n 19` reaches only 11. Check with `nice`;
  run heavy work so that it sits at 19 (`nice -n 27` from -8) under `ionice -c3`, with
  `CARGO_BUILD_JOBS=4`.
- **ngspice** only through `plugin-kit-spice` (the lab) or `scripts/ngspice.sh` (by hand): four
  slots for the whole machine (`~/.cache/ngspice-slots`), the timing lock
  (`~/.cache/daw-timing.lock`) held shared. Never start ngspice any other way.
- **Processes.** Kill only your own, by exact PID, after reading the command line
  (`ps -o pid,ppid,args -p PID`) in a separate command. Never `pkill -f` or `pgrep -f | kill`.
- **No system settings,** packages, real-time limits or audio devices. Don't touch other
  agents' processes, branches or worktrees.
- **Other machines.** Long runs may go to the Windows machine (`ssh windows`, PowerShell,
  ngspice 47 at `C:\Spice64`) or the Mac (`ssh mac`, Homebrew's ngspice 47) when omarchy is
  busy; check each is idle first, and record the machine that made every file.
- **No fixed time-chunking and no fixed pauses.** Run a simulation as long as it needs; the
  slots and the lock do the sharing.

## Off limits

- Don't read `~/Code/DAW-v2`, `~/Code/daw-scratch` or `~/Code/daw-corpus-*`.
- `~/Code/ms20-reference` is the archive of earlier work: read it, never change it, never push
  from it.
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

## Deliver listening previews

The owner switches machines. Always publish audio previews on the project's private
Tailscale listening page: https://[tailnet-host-redacted]:8443/ . Keep that page
current and deliver its URL. A local file link, localhost URL or copy to one laptop
is not sufficient. Stage updates with scripts/publish-listening.sh and verify the
page and its audio from another tailnet machine before handing back. Retain honest
validation labels. Never enable public Funnel for this page.
