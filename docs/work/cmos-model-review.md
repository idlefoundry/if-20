# Offline review: CMOS channel law and terminal-charge evidence

The owner approved this review after D75: "okay, please proceed". Review parent
6b5ec80 and this brief with fresh context. This is a source/model assessment,
not permission to resume D74's stopped native work. Use the circuit-plugin and
PDF skills. Read the shared-machine rules, docs/brief.md and D68 through D75 first.

## Questions to resolve

1. Independently inspect the four cached CMOS sheets against their pinned hashes.
   Read complete relevant electrical tables, curves, conditions and footnotes as
   rendered pages. Check the source-to-target interpretation in
   docs/work/cmos-qualification-protocol.md and its source-note-correction.md.
   Separate manufacturer hard limits, typical characterizations, graph-reading
   uncertainty and our chosen printed-precision reproduction intervals. Identify
   any mistaken condition, polarity, topology or test interpretation. Do not edit
   the frozen protocol, evidence or verdicts, or retroactively widen a gate.
2. Review the actual channel equations and topology in devices.rs/models.rs,
   the six-package qualification fixture and retained baseline/candidate results.
   Verify or refute the restricted-law bound in cmos-qualification-lead-review.md.
   Assess whether independent N/P parameters, source/body bias, channel-law shape
   or loading could explain the independent DC/transfer/switching observations.
   Distinguish a mathematical fit from an identifiable physical model. Derive
   offline constraints where useful; no parameter sweep in a simulator. Do not
   claim all MOS1 networks impossible from one failed KP/Cin candidate.
3. Assess what the cached sources actually constrain about terminal charge at
   IC22 pins 5/9, Meyer charge, body/junction charge, pin protection and leakage.
   Read docs/work/eg2-cmos-review-evidence/{findings,lead-addendum}.md and
   docs/work/eg2-node-qualification-report.md. If consulting ngspice equations,
   use only the already cached source, rehash against the recorded original-file
   hashes in solver-observation-evidence/baseline-build.json. No installed-software
   inspection. Do not equate input Cin or a switching intercept to a local pad
   capacitor. State whether any correction is supported, including its limits.
4. Recommend ONE concrete next path toward a defensible model. State the minimum
   missing source or real-device measurement, what it would distinguish, and the
   acceptance evidence needed before a candidate or joined run. If cached data
   cannot justify a correction, say so without manufacturing one. Do not recommend
   another full-circuit experiment to select parameters by convergence. Address
   whether exact typical-anchor reproduction is physically warranted; any proposed
   future policy change must be explicit and leave D74's failed result intact.

## Scope and deliverables

Work only in the supplied branch/worktree. Write docs/work/cmos-model-review-report.md
in at most 40 lines, with the conclusion, findings, supported/unsupported model
changes, concrete next path, verification and things not inspected. Put detailed
source/page citations, equations, source/tool/input hashes and provenance in
new docs/work/cmos-model-review-evidence/ files. Offline arithmetic or parsers
may live there if necessary; verify nonfinite/malformed input rejection when such
code supports a result. No repository runtime/model/test changes. Commit the brief's
review scope before substantive work if needed; commit findings in small steps.
Leave a clean branch. The lead reviews, merges and updates decisions/status.

No ngspice invocation (including --version), builds, Cargo tests, native cases,
research builds, downloads, internet fetches, package installation, system settings,
audio export, listening-page edits, subagents, pushes, merges, other worktrees,
other branches or other users' processes. Existing caches, source PDFs and all
D74 evidence/ledgers are read-only. No default model, part, trim, tolerance, gate,
protocol or ledger change. Use CARGO_TARGET_DIR=~/.cache/ms20-target-cmos-model-review
if a tool requires a target path, but no build is authorized. Rendering/offline
CPU work at absolute nice 19 under ionice -c3; check current nice first. Use scratch
renders outside git, retaining no source images in the deliverable. Do not run
Cargo checks for documentation-only changes; validate changed files with
`git diff --check`, verify cited sources/hashes and any offline calculations.
Stop at two hours on one failure or anything outside scope, commit and report.
