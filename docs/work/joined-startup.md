# Worker brief: audit the early joined-fixture collapse

Written 2026-11-05 by the lead. The owner approved this bounded diagnosis after
D62 and the lead's recommendation: existing records first, then one instrumented
run only if they identify a specific question. Use the circuit-plugin skill.
Read AGENTS.md, docs/brief.md, decisions D28, D38, D40, D41 and D58 onward,
chain-joined.md, its report/protocol/interpretation and failure audit, and the
chain-comparison report with its initialization audit first.

## Question and scope

The joined control/oscillator L3 fixture collapses at 0.578052 ms, before D28's
held-key settling and readiness checks. It names the modulation generator's Q17,
but that device is not a demonstrated cause. Initialization used transient
operating-point fallback after the other stepping paths failed. We need a cause
supported by evidence, or a precise statement of which observations are missing.
Do not launch a general convergence campaign or replace the failed comparison.

1. Audit the retained executable deck, log, native vectors and model equations.
   Trace Q17's actual terminals and surrounding modulation-generator feedback
   from the typed circuit and approved drawings. Check the computed initial
   state, held-key trajectory, final accepted time steps and any nearby switching
   event. Distinguish saved accepted states from failed Newton iterates. Compare
   relevant existing successful control and whole-L1 starts and the earlier
   pitch-input collapse read-only, recording circuit/setting differences. Similar
   failure times or a named trouble device alone do not identify a mechanism.
2. You may read the already approved ngspice 47 source at
   ~/.cache/ms20-sources/ngspice-source/ngspice-47/ and the cached manual to
   establish what this build can report and what the failure message means.
   Do not configure, build, install, patch or download ngspice. Do not inspect
   installed executables or other software. Document source paths/lines used.
3. Before any new native diagnostic, commit a short protocol stating the
   particular competing explanations, the exact observations needed, and how
   they could distinguish those explanations. A vague request for more traces
   is insufficient. If the existing evidence cannot support a discriminating
   instrumented run, stop with a concrete missing-evidence report; do not use
   the allowed run just because it is available.
4. At most ONE instrumented diagnostic transient is authorized. Derive it from
   the retained joined-L3 deck, with the same complete circuit, values, device
   models, trims, panel, temperature, solver options, requested 0.3 s duration
   and D28 startup. Only saved terminal voltages, currents/device state and
   supported observation/logging settings may differ. Verify the electrical
   deck and solver are unchanged by a named test. Any diagnostic flag must be
   supported by the existing source/manual and must not change solver behaviour.
   Do not force an operating point or phase, use UIC, alter a time step, tolerance,
   minimum step, iteration limit, integration method, grids, load or connectivity.
   Keep exact provenance for the instrumentation and its potential observer
   effects. Run only through the shared ngspice wrapper or kit. Do not rely on
   a zero exit code: the old collapse returned zero. Preserve finite partial raw
   data and counters as failure evidence, never as completed measurements.
5. Analyze that run once, if made, against the protocol. If it collapses again,
   that consumes the single allowance; preserve evidence and stop native work.
   If it unexpectedly completes, compare instrumentation/deck identity and
   report the discrepancy; no repeat or restored matched cases are authorized.
   Report what mechanism is established, what remains inference, and the
   smallest proposed correction or decisive follow-up, without applying it.
   No matched-comparison acceptance, full note, new audio or reference pass is
   claimed by this diagnosis. The lead reviews any proposed remedy separately.

## Execution and limits

Use only the checkout and branch supplied by T3, with your own
CARGO_TARGET_DIR=~/.cache/ms20-target-joined-startup. Check nice; heavy commands
must run at nice 19 under ionice -c3 and CARGO_BUILD_JOBS=4. omarchy only,
ngspice 47 through plugin-kit-spice or scripts/ngspice.sh, with the machine-wide
four slots and shared timing lock. No fixed pauses or time-chunking.
Original cache, read-only: /home/idlewile/.cache/ms20-chain-joined/native/joined-L3.
Related caches, read-only: /home/idlewile/.cache/ms20-chain-comparison-630a20b and
/home/idlewile/.t3/worktrees/ms20-circuit/t3-fb85af63/docs/work/chain-note-evidence.
Keep new raw/deck caches outside git; retain hashes, machine, tool and CPU times.
Existing failed cases retain their status. This is an owner-authorized bounded
observation of D62, not a reset that permits another series of retries.

You may add a narrow instrumented-fixture example/runner, named tests, evidence
and report. Do not change lab/circuit library sources, any physical value,
device card, factory trim, solver rung, measurement target, existing evidence,
decisions.md, STATUS.md, listening page or other repositories/worktrees. No
push, merge, download, system changes, other processes or subagents.

## Checks and handoff

Run cargo fmt --all -- --check, cargo clippy --offline --workspace --all-targets
-- -D warnings and debug REQUIRE_NGSPICE=1 MS20_CHAIN_SHARE_SLOTS=1 cargo test
--offline --workspace --no-fail-fast, plus explicit tests of any new example.
The only authorized exclusions are:
every_manual_patch_joins_and_converges_for_25_ms_with_the_d28_start,
retained_manual_gate_records_match_every_current_deck_and_complete_all_14_runs,
and cached_patch_gate_rechecks_deck_log_native_vectors_measurements_and_tool.
The usual short simulations in the required checks are authorized; the ONE-run
limit concerns the new instrumented diagnostic. Every claimed check must have a
named test that rejects missing tools, NaN and short/incomplete data as relevant.

Commit small steps, leaving a clean branch. Write docs/work/joined-startup-report.md
in at most 40 lines with evidence, cause/uncertainty, checks and commits. Three
unexplained experiments, two hours on one failure, or anything outside this task:
stop, commit and report. Never add experiments or tighten tolerances to answer
failure. The one instrumented diagnostic is the stricter native-run bound here.
