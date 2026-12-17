# Worker brief: the fourteen manual patch gates on the current reference

Written 2026-11-08 by the lead for one worker. Read the shared-machine rules, `docs/brief.md`, the last
records of `docs/decisions.md` (D43, D49, D55, D99) and `docs/work/patches-report.md` first.

## The task and why

The fourteen manual patches' gates (D43: each patch joined and converging for 25 ms with the D28
start) are recorded in `docs/work/patches-gates/` with each deck's hash. Since then the Korg35's
cards (D49), the factory trims (D55) and the CD4007's junction charge (D99) changed the decks, so
`retained_manual_gate_records_match_every_current_deck_and_complete_all_14_runs` fails on stale
hashes, and every worker skips the three patch tests. The gates refuse to run above a load of 24;
the Linux workstation's load is now about 1.

1. Run the fourteen gates on `main` as it is, through the lab's own patch-gate code, and
   regenerate `docs/work/patches-gates/` (its records, logs and `results.json`) with the machine
   recorded. Change no part, card, trim, solver setting or tolerance.
2. Each gate that completes is recorded as before. **A gate that fails is a finding:** record it
   with its log, time and device, keep going with the others, and do not change anything to make
   it pass.
3. Run the three patch tests (`every_manual_patch_joins_and_converges_for_25_ms_with_the_d28_start`,
   `retained_manual_gate_records_match_every_current_deck_and_complete_all_14_runs`,
   `cached_patch_gate_rechecks_deck_log_native_vectors_measurements_and_tool`) and the workspace.

## Branch and machine

Your own checkout, on a new branch: `git switch -c w/patch-gates main`. Your own
`CARGO_TARGET_DIR` (`~/.cache/ms20-target-patch-gates`). Linux workstation, at nice 19 under `ionice -c3`,
`CARGO_BUILD_JOBS=4`, ngspice only through the lab's runner. If the load rises above 24, wait for
it as the gate requires; never bypass the gate.

## Don't touch

`docs/decisions.md`, `docs/work/STATUS.md`, `docs/circuit/assumptions.md` (the lead's), any part,
card, trim, solver setting, tolerance or gate condition, `main`, any other branch, any remote,
other repositories, the machine's settings, other users' processes. No push, no merge, no
download.

## Done when

- All fourteen gates run, the evidence regenerated; failures recorded as findings.
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` and
  `REQUIRE_NGSPICE=1 cargo test --workspace --no-fail-fast` in debug pass, or fail only on gates
  recorded as findings.
- `docs/work/patch-gates-report.md`: at most 25 lines of plain prose, with the commits.

Commit as you go; nothing left uncommitted at the end. Stop rule as the shared-machine rules.
