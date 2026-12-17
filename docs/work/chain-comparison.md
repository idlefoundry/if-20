# Worker brief: separate startup and L1 timing from the oscillator cut

Written 2026-11-05 by the lead. The owner authorized this continuation after D58.
Read the shared-machine rules, docs/brief.md, decisions D40, D41 and D45 to D58, the chain-note
brief and report, block-chain-continuation.md, and the current block-chain.md first.
Use the circuit-plugin skill. This is one bounded implementation and measurement task.

## Question

D58 fails the required all-L1 whole-voice comparison, but both oscillator start
guards fail and the initial vco1_cv differs by about 4.57 V. The steady control
voltage differences are small. We need to distinguish startup/input history from
L1 reset timing before interpreting the result as an electrical-cut error.
Do not claim that passing local voltage projections validates the full chain.

## Work

1. Audit the retained written decks, operating-point logs and native vectors.
   Explain why the whole voice starts near -0.382 V at vco1_cv while the isolated
   control replay starts near 4.192 V. Check whether the D28 held-start contract
   and replay's first value are actually the same. Identify a concrete setup or
   implementation defect if there is one, with named regression coverage, and
   distinguish it from a different operating-point solution. Do not invent an
   initial state, use UIC, or force oscillator phase to make the comparison pass.
2. Analyze the retained native traces without launching a simulator first.
   Keep the predeclared 0.130014 to 0.185014 s window and unchanged targets.
   Report cycle sequences, timing variability and the complete input histories;
   averages of jittered cycles alone cannot prove an electrical error or its absence.
3. Commit the causal comparison protocol before new native runs. At most four
   new transient diagnostic cases are authorized: a paired two-factor comparison
   of isolated oscillator cores driven by the retained whole-voice controls versus
   isolated-control traces, at L1 and at the already-qualified oscillator L3.
   Keep the oscillator circuit, downstream load, panel, trims, replay construction,
   duration and measurement window identical within each pair. Reuse existing
   complete identical decks instead of rerunning them. A 0.3 s diagnostic fixture
   suffices; this is not a chunked reconstruction of a reference note. L3 is used
   to assess the known L1 numerical floor, not to answer a convergence failure by
   tightening tolerances. No new rungs, grid refinements or extra simulations.
   If the audit shows this design cannot distinguish the causes, report why and
   propose the smallest alternative; do not spend the four cases blindly.
   Preserve true source provenance when selecting controls from whole-voice saves.
   Never relabel an artifact to evade its validation. Enforce D54 where audio and
   control replay meet. Record initial states and start guards for every case.
4. Report which causal claims the result supports and which remain unresolved.
   Supply a concrete proposed next acceptance check for the chain, keeping D40
   and D47 unchanged. Do not declare the old whole-L1 failure a pass, change the
   acceptance window after seeing results, or export a WAV in this task. The lead
   reviews this result before the full filter/output note resumes.

## Scope and execution

Use the checkout supplied to you, on its own branch, with
CARGO_TARGET_DIR=~/.cache/ms20-target-chain-comparison. Do not create a second
checkout. Linux workstation only; check nice and run heavy work at nice 19 under ionice -c3,
CARGO_BUILD_JOBS=4. ngspice only through plugin-kit-spice or scripts/ngspice.sh,
under the machine-wide slots and shared timing lock. No fixed pauses or time chunks.
The prior cache is read-only at
~/worktrees/ms20-circuit/wt-fb85af63/docs/work/chain-note-evidence.
Its stopped filter case is not reusable as a completed result. Keep new caches
outside git, retain hashes, tool version, machine and CPU times with the evidence.

You may add a narrowly scoped comparison example, runner, tests, evidence and
report. Change existing lab code only to fix a demonstrated startup/replay defect
with a regression test. Do not change any physical part, device card, trim,
solver rung, target, ngspice, old evidence, decisions.md or STATUS.md. No other
repositories, branches or worktrees; no downloads, pushes, merges or subagents.

## Checks and finish

Run cargo fmt --all -- --check, cargo clippy --offline --workspace --all-targets
-- -D warnings, and REQUIRE_NGSPICE=1 MS20_CHAIN_SHARE_SLOTS=1 cargo test --offline
--workspace --no-fail-fast in debug. Exactly the three previously authorized patch
exclusions remain: every_manual_patch_joins_and_converges_for_25_ms_with_the_d28_start,
retained_manual_gate_records_match_every_current_deck_and_complete_all_14_runs,
and cached_patch_gate_rechecks_deck_log_native_vectors_measurements_and_tool.
Run explicit example tests if Cargo does not include them in the workspace run.
All new checks must reject NaN, short input and missing tools. Name the tests.

Commit small steps, leaving nothing uncommitted. Write
docs/work/chain-comparison-report.md in at most 40 lines, with the cause,
evidence, limits, checks and commits. Three experiments without an identified
cause, two hours on one failure, a native collapse, or anything outside this
brief: stop, commit and report. Do not add experiments to answer a failure.
