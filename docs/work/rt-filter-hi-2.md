# Worker brief: the REV 1 filters' HI model from their own equations

Written 2026-11-08 by the lead. Read the shared-machine rules, `docs/brief-realtime.md` (the stage's frozen
brief), the last records of `docs/decisions.md` (D100 to D109), `docs/realtime/cost.md`,
`docs/realtime/fidelity.md` and `docs/work/rt-filter-hi-report.md` (all on `w/rt-filter-hi`)
first. Then the CA-72, the gold standard (`~/Code/ca-72`, read with `git show github/main:<path>`):
`docs/circuit/numerics.md` ("Real-time filter", "Potato", "Performance") and its filter's code
under `crates/ca72`: how a ladder's few states and nonlinear unknowns are solved each sample, at
what rate, with what warm start and cap. Read the transcription in `docs/circuit/hp.md`, `lp.md`
and `vca.md`, and Mori's Korg35 internals as they describe them.

## The task and why

HI is a real-time model per block (D108). The first prototype of the REV 1 filters reduced the
shared engine's network and costs 7.4 to 8.4 us a 48 kHz sample against a 1.2 us slice, and stops
at the Newton cap with both PEAKs at 10 (D109). This task builds the model the CA-72's way: from
the filters' own equations.

1. **The equations, by hand, from the transcription:** each Korg35 with its external network as
   a minimal state space (its capacitors' voltages), the nonlinear unknowns only where the circuit
   is nonlinear (Q2 and Q3 as the current-controlled resistor, the Q4 and Q5 buffer, D9 and D10
   limiting the op-amp's feedback, and the VCA's Q19), every value, trim and device card read
   from `ms20-circuit` as data, and the derivation written down in `docs/realtime/filter-hi.md`.
   Say what is exact and what is approximated (for example a buffer taken as its operating
   point's small-signal gain), and why each approximation is safe, with its measured effect.
2. **The solve:** a discretisation chosen and stated (the trapezoidal rule as ngspice uses, or
   another with its reason), Newton on the few unknowns with an analytic Jacobian (checked against
   central differences in a test), a warm start, its cap counted and required to be zero in every
   test, the PEAK 10 settings included; oversampled only as the nonlinearity needs, with the
   decimator the production path will use.
3. **Against ngspice,** reusing `w/rt-filter-hi`'s harness and its regression guards: harmonics 1
   to 20 at the takes' drive; the resonance's frequency and level at CUTOFF marks 0, 2, 4, 6, 8, 10
   and PEAK 0, 7, 10, small signal; self-oscillation pitch where PEAK makes it; the VCA's law;
   controls moving (a CUTOFF sweep). Aim at the brief's figures (resonance within 0.5 cent and
   0.5 dB, harmonics within 0.05 dB, self-oscillation within 1 cent); each found figure guarded by
   a test with a ceiling a little above it.
4. **The cost**, paced at 256 frames and 48 kHz under the exclusive timing lock, as the first
   worker measured: default, LP 7 PEAK 7, and the costliest settings (both PEAKs 10, high CUTOFF,
   the hottest drive). The slice is **1.2 us a sample** for both filters and the VCA.
5. Tables in `docs/realtime/cost.md` and `docs/realtime/fidelity.md`; a labelled listening
   comparison with ngspice on the project's local-network listening page (the shared-machine rules, "Deliver listening
   previews"), verified from another local-network machine.

If the slice cannot be met faithfully, stop and say by how much, what costs it, and what would
change it.

## Branch and machine

Your own checkout, on a new branch from the first prototype:
`git fetch origin && git switch -c w/rt-filter-hi-2 <the commit 6d93f01 of w/rt-filter-hi>` (the
lead pushes `w/rt-filter-hi` before you start). Your own `CARGO_TARGET_DIR`
(`~/.cache/ms20-target-rt-filter-hi-2`). Linux workstation, at nice 19 under `ionice -c3`,
`CARGO_BUILD_JOBS=4`; ngspice only through the lab's runner.

## Don't touch

`docs/decisions.md`, `docs/work/STATUS.md`, `docs/brief-realtime.md`, `docs/circuit/assumptions.md`
(the lead's), any part value, trim or device card, the reference's netlists, plugin-kit, `main`,
any other branch, any remote, other repositories, the machine's settings, other users'
processes. No push, no merge, no download. Open no audio device.

## Done when

- The model runs the path with no capped solve, its fidelity tabulated and guarded, its cost
  measured paced under the lock, and the listening comparison published; or the stop above.
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` and
  `REQUIRE_NGSPICE=1 cargo test --workspace --no-fail-fast` in debug pass, skipping by name the
  three manual-patch tests (`every_manual_patch_joins_and_converges_for_25_ms_with_the_d28_start`,
  `retained_manual_gate_records_match_every_current_deck_and_complete_all_14_runs`,
  `cached_patch_gate_rechecks_deck_log_native_vectors_measurements_and_tool`), whose evidence the
  lead is regenerating.
- `docs/work/rt-filter-hi-2-report.md`: at most 40 lines of plain prose, with the commits.

Commit as you go; nothing left uncommitted at the end.

## Stop rule

Three experiments in a row without an identified cause, two hours on one failure, or anything
outside this task: stop, commit and write the report. Never answer a failure by loosening a
tolerance or voicing by ear.
