# Worker brief: a joined and split control-plus-oscillator fixture

Written 2026-11-05 by the lead after reviewing the D59 result and the offline
alignment gate. The owner authorized continuing toward the listening note.
Read AGENTS.md, docs/brief.md, decisions D40, D41 and D45 onward, the
chain-comparison brief/report and evidence/interpretation.md, block-chain.md,
block-chain-continuation.md, and alignment-audit-evidence/results.json first.
Use the circuit-plugin skill. One bounded implementation/measurement task.

## Purpose

D59 traced the different starts to initialization paths, not a demonstrated
replay defect. L1 has a material timing confound; using the qualified oscillator
L3 makes both histories steady and their periods agree, but their mixer residual
still fails. The lead's offline analytic phase gate passes through the existing
converter and alignment without modification, including 83 harmonics below
44 kHz and native measured fundamental periods. This rules out a basic phase
alignment defect for those signals; it does not explain the native residual.
Do not claim the previous whole-L1 comparison has passed.

## Work

1. Commit the fixture and comparison protocol before any new native simulation.
   Build a 0.3 s single-VCO diagnostic joining the complete control and oscillator
   groups at existing L3. Use the D55 factory trims, identical panel and D28 key
   source, unchanged native devices, ring, mixer and full drawn downstream input
   loads. Compare with the same circuit split at the control-to-oscillator cuts:
   control L3 driving oscillator L3 with the accepted 100 kHz centered replay and
   0.25 us offset. Prove the fixture's section/device inventory and loads against
   the current drawn group builders; document every boundary. This fixture omits
   filter/output internals intentionally and is not a whole-voice reference.
2. At most three new transient diagnostic runs: joined control-plus-oscillators,
   isolated control L3, and split oscillators L3. Reuse any complete identical
   prior deck and validated inputs by hash. Keep all settings other than the
   intended join identical; record actual operating-point paths, initial states,
   native readiness and complete source provenance. L3 is the already qualified
   oscillator rung, chosen for a matched local test; do not introduce tighter
   rungs to answer a failure. No extra grids, warmup searches, phase forcing,
   UIC, invented initial voltages, repeated trials or changes to physical values.
3. Measure both native ramp periods, ten mixer harmonics, aligned mixer residual
   and relevant native control timings in the unchanged 0.130014 to 0.185014 s
   window. Both oscillator start guards must pass. D40/D47 remain 58 ppm,
   0.1 dB, 0.1 percent and -55 dB. A missing/NaN/short/unstable measure fails.
   Retain cycle sequences, alignment scale/offset and unaligned diagnostics,
   so good period or spectrum numbers cannot hide a residual failure.
4. Stop at a miss and analyze only the already completed vectors. Say whether
   a particular boundary or waveform feature is actually isolated; do not
   ascribe the cause to loading or jitter by elimination alone. Report what
   additional evidence would distinguish remaining causes, without launching it.
   If the fixture passes, report exactly which control/oscillator cuts it covers
   and what remains before the full-note chain can be accepted. No WAV export or
   full-note filter/output run in this task; the lead reviews the result first.

## Scope, machine and checks

Use T3's supplied checkout and branch, no additional checkout, with your own
CARGO_TARGET_DIR=~/.cache/ms20-target-chain-joined. omarchy only; check nice and
run heavy work at nice 19 under ionice -c3, CARGO_BUILD_JOBS=4. ngspice only
through plugin-kit-spice or scripts/ngspice.sh with the four machine-wide slots
and shared timing lock. No fixed pauses or time chunking; this short fixture is
an independent diagnostic, not stitched pieces of a full reference.
Read prior caches without modifying the prior worktrees:
/home/idlewile/.cache/ms20-chain-comparison-630a20b and
/home/idlewile/.t3/worktrees/ms20-circuit/t3-fb85af63/docs/work/chain-note-evidence.
Keep all new raw/deck caches outside git; retain hashes, tool, machine and CPU.

You may add a narrow fixture example, tests, runner, evidence and report. No
changes to parts, device cards, trims, solver rungs, measurement implementation,
targets, old evidence, ngspice, decisions.md or STATUS.md. No other repositories,
worktrees, downloads, pushes, merges, subagents or changes to other processes.

Run debug cargo fmt --all -- --check, cargo clippy --offline --workspace
--all-targets -- -D warnings and REQUIRE_NGSPICE=1 MS20_CHAIN_SHARE_SLOTS=1
cargo test --offline --workspace --no-fail-fast. Explicit example tests too.
The only three authorized exclusions are the patch tests named in the previous
brief: every_manual_patch_joins_and_converges_for_25_ms_with_the_d28_start,
retained_manual_gate_records_match_every_current_deck_and_complete_all_14_runs,
and cached_patch_gate_rechecks_deck_log_native_vectors_measurements_and_tool.
Existing short simulations in those standard checks are authorized; the three-case
limit concerns new diagnostic transients. Every claimed check needs a named test.

Commit small steps; nothing uncommitted at the end. Write
docs/work/chain-joined-report.md in at most 40 lines with results, limits,
checks and commits. Three unexplained experiments, two hours on one failure,
a native collapse, or anything outside scope: stop, commit and report. Never
add simulations or tighten tolerances to answer a failure.
