# Worker brief: qualify the MC-family CMOS cards against manufacturer data

Written 2026-11-05 by the lead after the owner's "do it". This approves the
bounded qualification/model task recommended after D73, including one conditional
joined-fixture check. It is not another request for the previous observation runs.
Read the shared-machine rules, docs/brief.md, decisions D15, D38 and D68 onward, the MC-family
source report, independent EG2 CMOS review, lead addendum and frozen-node
qualification before implementation. Use the circuit-plugin and PDF skills.

## Goal

Turn the new manufacturer data into explicit qualification targets; evaluate the
current card and derive the smallest source-supported candidate revision. Keep
uncertainty in body/junction charge explicit. A candidate must be chosen from
source evidence, not by whether the joined circuit happens to converge.

## Sources and extraction

Use only the already approved cache ~/.cache/ms20-sources, rehashing against
docs/circuit/sources/manifest.tsv. The new MC14007UB/D and MC14069UB/D sheets
are ON Semiconductor revision 11 from July/August 2014, not authenticated vintage
Motorola die data. Both are named mc14007ub-onsemi.pdf / mc14069ub-onsemi.pdf.
Keep the older TI sources as the provenance of the existing baseline.

1. Commit a compact source-to-target table and fixture protocol before new device
   runs. Inspect complete relevant pages/crops, including conditions and footnotes.
   Extract topology, VIL/VIH, rail outputs, source/sink drive, input loading,
   quiescent/dynamic current and loaded switching figures that can constrain the
   card. Preserve stated maxima and distinguish typical anchors from guarantees.
   Predeclare tolerances from source precision/conditions; do not widen them to
   accommodate measured misses. Reconcile input-C and pad-protection differences
   from the TI proxies. The warning about two unprotected MC14007 outputs does
   not identify them by itself; no unsupported clamp removal is authorized.
2. Explain which model parameters or combinations are identifiable from those
   figures and which are not. The switching intercept includes the 20 ns input
   edge and is not automatically a pin-5/9 junction capacitor. A global input
   capacitance figure does not uniquely determine a floating channel-pad charge.
   No guessed capacitance, conductance or body parameter may be added merely
   to cure the joined failure. Any retained generic assumption must be explicit
   and must not be presented as data-sheet-derived or real-device qualification.

## Qualification and candidate

3. Add named, fail-closed device tests in debug for the predeclared source figures.
   Exercise the real package configurations and test loads/edges from the sheets.
   The existing rail-referenced-pair tests do not cover the shared-node stack.
   Retain a clear distinction between baseline TI tests and MC-family targets:
   never silently replace an old test's evidence while leaving its claim unchanged.
   Record the baseline's measured failures before changing candidate parameters.
4. Derive candidate parameters offline from the target data as far as possible.
   At most TWO evidence-derived candidate parameter sets may be evaluated.
   Commit each choice, derivation, unknowns and fixture matrix before its device
   runs. Reuse complete caches by deck/input/tool hashes; do not repeat identical
   native cases. A compact predeclared matrix at the documented supply/drive
   points and 50 pF switching conditions is authorized. No parameter/grid/solver
   search driven by full-voice convergence. Missing charge identifiability is a
   valid limit to report, not permission to invent a value or start a third set.
5. Keep candidate MC-family cards separate from the existing default/baseline
   until qualification succeeds and the lead reviews them. You may extend the
   typed card/model representation and tests as needed, preserving the faithful
   six-device topology and explicit provenance. Do not change drawn circuit parts,
   factory trims, the existing solver ladder, ngspice or D40/D47 targets. Inventory
   every instance affected by any proposed eventual adoption; do not silently
   apply the candidate to keyboard, EG1 or unrelated blocks. Do not claim the
   old factory calibration or patch fingerprints apply to changed model decks.
6. If a candidate meets every predeclared qualification gate, one 0.3 s joined
   control/oscillator L3 fixture run is authorized, selecting only the stated
   EG2 candidate IC22/IC23 cards. Use the retained D62/D68 circuit, D28 start,
   D55 trims, panel, downstream loads, temperature, duration and solver unchanged
   except for the explicit candidate-card selection. Commit the choice and exact
   deck-difference proof before that run. This is a conditional diagnostic, not
   automatic reference acceptance. Require native readiness; retain full log,
   hashes and measurements. A collapse or unresolved qualification miss stops
   the task. No second joined case, phase/grid change, bypass or full-note render.

## Evidence and handoff

Report actual supported improvements and remaining uncertainty. If isolated
qualification passes but floating-node charge remains unidentifiable, say so
explicitly even if the joined diagnostic completes. Give the smallest justified
next step; do not claim a general reference pass or export audio. The lead reviews
model changes before adoption and before the complete note resumes.

Record machine, tool, source/deck/model hashes, native resource counters and every
fixture/candidate result. Raw files and source scans stay out of git. Use an own
cache under ~/.cache/ms20-cmos-qualification, with a ledger enforcing two candidates
and one conditional joined run. A malformed/incomplete result stays failed.

## Machine, boundaries and checks

Use the supplied checkout/branch only and
CARGO_TARGET_DIR=~/.cache/ms20-target-cmos-qualification. Check nice; builds,
rendering and simulations at nice 19 under ionice -c3, CARGO_BUILD_JOBS=4.
Stock ngspice 47 only via plugin-kit-spice or scripts/ngspice.sh with the four
machine-wide slots and shared timing lock. No research builds, downloads,
packages, installation, system changes, other processes, repositories/worktrees,
push, merge or subagents. No fixed pauses/time-chunking. Existing evidence is
read-only. Do not edit decisions.md, STATUS.md or the listening page.

Run cargo fmt --all -- --check, cargo clippy --offline --workspace --all-targets
-- -D warnings, and REQUIRE_NGSPICE=1 MS20_CHAIN_SHARE_SLOTS=1 cargo test --offline
--workspace --no-fail-fast, plus explicit new example/script tests. Tests must
reject NaN, short input and missing tools, with mutation witnesses for the new
source gates where useful. The three existing authorized patch exclusions remain:
every_manual_patch_joins_and_converges_for_25_ms_with_the_d28_start,
retained_manual_gate_records_match_every_current_deck_and_complete_all_14_runs,
and cached_patch_gate_rechecks_deck_log_native_vectors_measurements_and_tool.
The standard stock workspace simulations are authorized in addition to the
predeclared device matrix; they do not expand the candidate/joined allowance.

Commit small steps, leaving a clean branch. Write docs/work/cmos-qualification-report.md
in at most 40 lines, with source gates, baseline misses, candidate changes/results,
remaining unknowns, checks and commits. Three unexplained experiments, two hours
on one failure, a joined collapse or anything outside scope: stop, commit and
report. Never loosen targets, tighten tolerances or add cases to answer failure.
