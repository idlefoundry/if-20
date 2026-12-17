# Worker brief: observe the initiating solver rejection

Written 2026-11-05 by the lead. The owner explicitly approved the bounded
solver-observation proposal with "yes, proceed". D67 is the exception to D53's
read-only source rule for this task only. Use the circuit-plugin skill.
Read the shared-machine rules, docs/brief.md, decisions D53 and D58 onward, the approved
solver-observation-proposal.md, joined-startup.md, its report, interpretation,
protocol, source-line provenance and observation evidence before implementation.
This is one bounded task with no subagents.

## Objective

Identify which rejection first initiates contraction in the retained joined-L3
failure, distinguishing it from later tiny-step cancellation, or report why
that identification remains unproved. The accepted-state observation is already
complete: all 680 original times and 29 voltage vectors were reproduced exactly,
Q17 had entered cutoff near 2.4 us, and the collapse was at 0.578051903 ms.
Do not answer this with another saved-state-only run or a numerical remedy.

## Approved exception and preparation

1. Work from the approved ngspice 47 source at
   ~/.cache/ms20-sources/ngspice-source/ngspice-47/. It remains read-only.
   Make separate research source/build copies under ~/.cache/ms20-solver-observation.
   Configure and compile an unmodified baseline and a twin with observation-only
   logging. Never install either. No downloads, packages, system changes or
   modifications to the installed simulator. If a prerequisite is absent, stop.
2. Record the original source/archive hashes, compiler, all configure/build flags,
   baseline feature choices and binary/library hashes. Use only the installed
   simulator's ordinary version banner and existing source-run metadata for
   feature matching; no disassembly or inspection of installed software.
   Keep research-specific library paths/environment local to the research runs.
   Never replace the default NGSPICE executable globally or alter the wrapper.
3. Commit the observation protocol and logging patch before using the logging
   build. The patch may report existing values/decisions in the transient loop,
   Newton convergence checks and relevant device loads. Capture the first
   rejection before the final tiny-step tail: Newton versus truncation reason,
   attempted and accepted time, iteration, step, integration order and Gear
   coefficients, first/subsequent nonconvergence flags and device identity,
   limiting flags, predicted/evaluated currents and existing error thresholds.
   Do not assume Q17 supplies the initiating flag. If the first device is elsewhere,
   the trace must make that visible. Any matrix residual diagnostic must use
   existing values or a read-only copy, never mutate solver arrays/state.
   No changed equations, expressions governing state, update ordering, return
   values, comparisons, tolerances, iteration limits, startup, loads or deck.
   Retain a reviewable diff and a named check of the allowed observation-only scope.

## Strict native-run allowance

At most TWO new diagnostic transients are authorized, with a durable ledger:

- One unmodified research-baseline run of the retained unchanged joined-L3 deck.
  Verify its electrical deck SHA-256 and all retained accepted times/29 voltage
  vectors, final failure and counters against the stock run. Any build or native
  identity mismatch stops this task before the logging transient. Do not try
  another compiler/configuration/run until something happens to match.
- One logging-twin run, only after that baseline matches. Require it to preserve
  the baseline/stock accepted sequence and failure. If logging perturbs them,
  report the mismatch and stop; there is no second logging run or adjusted patch.

The original deck and artifacts are read-only at
~/.cache/ms20-chain-joined/native/joined-L3. The prior observation is read-only
at ~/.cache/ms20-joined-startup/one-diagnostic. Requested duration remains 0.3 s,
with the unchanged D28 start, D55 trims, native circuit, panel, temperature and
L3 solver. Zero process exit does not imply completion; partial output stays a
failure. Do not run additional toy decks, simulator self-test transients,
make-check simulations or completed-note cases using the research binaries.
Compile/configuration feature probes are ordinary build work, not permission
for additional SPICE experiments.

Use scripts/ngspice.sh with its existing per-command NGSPICE override for both
research runs, preserving its four slots and shared timing lock. Never launch
a research ngspice executable directly. Record both full logs, partial native
plots, executable/model provenance, hashes, CPU and wall times. Keep generated
binaries, build trees and raw files outside git.

## Outcome and limits

Analyze the rejected-iteration history and source together. State exactly which
initiating path is established, which facts are later consequences, and what
remains inference. A named trouble device or roundoff scale alone is insufficient.
If the history supports a correction, propose the smallest correction and a
falsifiable acceptance check; do not apply that correction. No physical/model,
startup, solver or target change, matched-cut pass, reference pass or new audio
is authorized. The lead reviews the observation and any next remedy separately.

## Machine, code scope and checks

Use the supplied checkout/branch only. Own CARGO_TARGET_DIR is
~/.cache/ms20-target-solver-observation. Linux workstation only; check nice. All builds and
heavy analysis run at nice 19 under ionice -c3, CARGO_BUILD_JOBS=4; make uses at
most four jobs too. No fixed pauses/time chunks. No other processes or settings.

You may add research build/instrumentation scripts, a logging patch, tests,
evidence and the report under this task's paths. No changes to circuit/lab
library sources, the runner wrapper, old evidence, decisions.md, STATUS.md,
listening-page contents, other worktrees/repositories or remotes. No push,
merge, download, install or subagents. The source-copy research-build exception
above is the sole exception to the previous briefs; do not ask for it again.

Run debug fmt, all-target workspace Clippy with -D warnings, and
REQUIRE_NGSPICE=1 MS20_CHAIN_SHARE_SLOTS=1 cargo test --offline --workspace
--no-fail-fast. Keep NGSPICE unset so these required checks use stock ngspice.
The usual short stock tests are authorized; they do not expand the two research
runs. Explicitly run any new example or script tests. The only named exclusions
remain every_manual_patch_joins_and_converges_for_25_ms_with_the_d28_start,
retained_manual_gate_records_match_every_current_deck_and_complete_all_14_runs,
and cached_patch_gate_rechecks_deck_log_native_vectors_measurements_and_tool.
New checks must enforce missing-tool, NaN and short/mismatched data rejection.

Commit small steps; end clean. Write docs/work/solver-observation-report.md in
at most 40 lines with evidence, established cause/uncertainty, checks and commits.
At a baseline/logging mismatch, missing dependency, two hours on one failure,
three unexplained experiments or anything outside scope: stop, commit and report.
The two-run allowance is the stricter diagnostic bound; no automatic retries.
