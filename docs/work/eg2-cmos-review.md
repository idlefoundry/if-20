# Independent review: EG2 CMOS wiring and model assumptions

Requested by the lead on 2026-11-05 after the matched solver observation.
This is a fresh cross-vendor review under the circuit-plugin review workflow.
Use the supplied checkout and branch; no additional checkout or subagents.
Read the shared-machine rules and docs/brief.md first. Review the sources, current transcription,
model equations and the bounded solver-observation result below. No parent chat
history is needed. Produce a committed source-backed report; do not change code.

## Question

The joined control/oscillator fixture at existing L3 fails before settling.
Two research runs reproduced stock's accepted states and failure bit for bit.
The observation locates the final contraction sequence in EG2: IC23.c's 3 pF
Cout controls the first loss of the maximum step, then IC22 pad clamps/MOS1 and
eg2_shared/eg2_sustain_top fail Newton before the later Q17 cancellation tail.
That establishes the rejecting path, not an erroneous model or justified fix.

Independently audit whether the EG2 circuit and CMOS cards faithfully represent
the approved schematic and data-sheet evidence at these operating conditions.
Identify a demonstrable transcription/model defect if one exists. Otherwise
state which assumptions remain unsupported and exactly what evidence is missing.
Do not infer that an element is wrong just because the solver reports it first.

## Primary material

Use only approved cached documents in ~/.cache/ms20-sources, rehashed against
docs/circuit/sources/manifest.tsv. The main service manual is
Korg_MS-20_Service_Manual.pdf (early-production drawing, page 4); the cached
alternate scan can resolve legibility. The cards cite cd4007ub.pdf and
cd4069ub.pdf as proxies for the original MC14007/MC14069B. Do not silently treat
proxy sheets as original-part proof. No download is authorized.

Read docs/circuit/eg2.md, components.md's CMOS section, assumptions.md A23,
review-transcription.md's relevant findings, crates/ms20-circuit/src/circuit/eg2.rs,
crates/ms20-circuit/src/devices.rs's Cmos definitions,
crates/ms20-lab/src/models.rs's protection/CMOS builders, and the existing CMOS
unit tests. Read docs/work/solver-observation-report.md and its evidence's
interpretation.md, observation.json, trace-excerpts.log and logging.patch.
Other evidence may be read when directly relevant; record what you read.
Full existing research logs are read-only under ~/.cache/ms20-solver-observation.
No new execution of either research simulator is authorized.

## Audit

1. Verify all IC22 package pins and six transistor terminals/bulk connections,
   IC23 gate pins, rails, EG2 shared node, sustain coupling and nearby hold/decay
   paths against drawing crops and the parts list. Separate known printed errata
   from transcription choices. Use the existing erratum for R169; do not reopen
   it without source evidence. Each finding needs a source location and code line.
2. Audit the electrical justification for the per-pad protection diodes, MOS1
   geometry/charges, input resistance/capacitance, output capacitors, bulk diodes
   and thresholds around IC22 and IC23. Distinguish drawn external parts,
   data-sheet figures, inferred topology and generic numerical assumptions.
   Explain what the existing named device tests do and do not establish.
3. Use existing observed voltages and rejection sequence to assess the cards'
   applicable regimes. The individual MOS1 rejected-iteration limits and charge
   maps were not captured. Do not fill that gap by assuming which transistor
   failed, asserting a correction, or interpreting ordinary truncation as a bug.
4. For each demonstrated defect, propose the smallest evidence-backed correction
   and a falsifiable validation plan. For an unsupported assumption, give the
   evidence needed to resolve it and explicitly separate a hypothesis from a fix.
   Prioritize only findings relevant to the established EG2 path. A clean audit
   with a precise remaining information gap is a valid result.

## Scope and finish

Read-only review of circuit/model/simulator/cache files. You may add only
docs/work/eg2-cmos-review-report.md and directly supporting provenance/crops or
small analysis records under docs/work/eg2-cmos-review-evidence/. Do not copy or
re-host source scans, change cards, parts, trims, measurements, targets, solver
settings, old evidence, decisions.md, STATUS.md, the listening page or any other
repository/worktree. No downloads, builds, simulator transients, packages,
installation, system changes, pushes, merges or subagents. The previous two-run
research allowance remains exhausted. Reuse existing results; no experiments.

For any heavy local document rendering or analysis, check nice and run at nice
19 under ionice -c3. No settings or other processes are touched. Report source
hash verification and relevant named test evidence accurately; no new test run
or numerical pass may be claimed merely because a test exists in source.

Commit the review, leaving a clean branch. The report is at most 40 lines of
plain prose, with severity, source/code locations, established facts, remaining
uncertainty and proposed next action. Longer evidence belongs in the supporting
records. State which material you did not inspect. If sources are missing or
you need anything outside this scope, stop and report the gap.
