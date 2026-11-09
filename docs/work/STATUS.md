# Status

The lead's working state, updated at every change, so the owner or the next lead can pick it
up. The plan is `docs/brief.md`; decisions are in `docs/decisions.md`.

Updated 2026-11-07 (the real-time stage); the plan and workers below are the reference stage's, as
of 2026-11-05.

## The real-time stage (branch `w/realtime`, `docs/brief-realtime.md`)

- The shared engine is plugin-kit's `plugin-kit-circuit` (D102, D103; plugin-kit pull requests #22
  and #23 merged on the owner's go). The TR-808's live engine, ngspice's MOS limiting and the retry
  are pull request #24 (`circuit-live`, K-CIRCUIT-LIVE), open; `Cargo.toml` pins its commit.
- The crate `ms20` (D104): the adapter from the typed parts to the engine, its three costly paths'
  operating points matched to ngspice node by node.
- Deliverable 1, the cost (D105, D106, `docs/realtime/cost.md`). The owner chose the order: option
  1 (the TR-808's engines, done: D106), then option 2 (fewer ports), option 3 later. On the live
  engine REV 1's filters cost 7.5 us a 192 kHz step, REV 2's 76 us, EG2 18.6 us a sample; EG2 now
  has no capped step and follows ngspice within 9 mV. Still above the Reference budget (about 21
  us a sample for the voice). Next: way B, then the timed table under the lock.

## The plan

1. Sources, revision and the carry-over audit against the archive's reviewers' reports.
2. The whole voice through ngspice on day one, from ideal rails, timed.
3. The transcription as typed data, block by block, each against the parts list.
4. Device models against their data sheets; the supply as a block.
5. Convergence study, proved at half the step.
6. Calibration and the manual's checks.
7. The independent transcription review (the other vendor, fresh context).
8. The preview for the owner to hear; then the precise reference on the idle machine.
9. The second review; recordings of real units.

## The real-time stage (2026-11-08)

The brief is `docs/brief-realtime.md`; this branch is `w/realtime`. The `ms20` crate has the
device-level engine's adapter (Reference, D104 to D107) and benches for the filters and EG2 only.
D108: HI is built as the CA-72's was, a real-time model per block held to ngspice; deliverable 1 is
finished on the costliest paths as HI prototypes against their CPU slices (of HI's whole-voice
budget of about 2.7 to 3.7 us a 48 kHz sample).

| Task | Branch | Slice | State |
|---|---|---|---|
| rt-filter-hi (`docs/work/rt-filter-hi.md`) | `w/rt-filter-hi` | 1.2 us a sample, REV 1 filters and VCA | Done, rejected at the slice (D109): the shared engine reduced costs 7.4 to 8.4 us; harmonics within 0.036 dB; capped at both PEAKs 10. Pushed. |
| rt-filter-hi-2 (`docs/work/rt-filter-hi-2.md`) | `w/rt-filter-hi-2` (pushed, 98edfe0, merged) | 1.2 us a sample | Done 2026-11-08: the optimisation round measured every listed change; the best keeps every guarded figure at 5.2 to 6.1 us a sample (4.4 to 4.9 at both 10s, worst block 1.6 to 1.7 ms, 30 to 32 %); 2x costs 1.9 to 2.6 us but harmonics 0.15 to 0.20 dB and mark 8's self-oscillation 25 cents. **To the owner:** HI exact at about twice the CA-72's cost, or at 2x with measured distances (recommended), or more method research |
| rt-eg2-hi (`docs/work/rt-eg2-hi.md`) | `w/rt-eg2-hi` (pushed, 78bc940) | 0.15 us a sample, EG2 | Done after three rounds (D110): the contour accepted (0.052 to 0.079 us, 0.987 mV); the events failed on the shared engine and as affine cells (0.62 to 1.13 us, a 9.6 ms block from the latch's chatter, 3.99 mV) |
| rt-eg2-hi-2 (`docs/work/rt-eg2-hi-2.md`) | `w/rt-eg2-hi-2` (pushed, merged) | 0.15 us (0.2 acceptable) | Done and accepted (D111): within 0.39 mV at the edges, 0.773 mV over the control matrix; 0.153 to 0.239 us a sample; five slow crossings over one sample recorded |
| rt-filter-disc (`docs/work/rt-filter-disc.md`) | `w/rt-filter-disc` (pushed, merged) | 2 us at 2x | Done: no discretisation keeps the figures at 2x within 2 us (D113) |
| rt-filter-hi-mode (`docs/work/rt-filter-hi-mode.md`) | `w/rt-filter-hi-mode` (pushed, c8d3300, merged as c319d6f) | 2x, 4x by rule | Done and merged (D117). fmt and clippy pass on the merge; its 38 touched tests pass in debug. **Owed:** the paced bench of the switching path (about 4 minutes, exclusive lock), starved for over four hours by other projects' shared holders (MC-79 reference batches, the TR-808's audition renders); the lead asks those leads for one window for this and the VCO benches together |
| rt-vco-hi (`docs/work/rt-vco-hi.md`) | `w/rt-vco-hi` (pushed, b4b8651) | 0.6 us | Stopped: the reset network solved per step caps at every rate tried; nothing past the reset built (D116) |
| rt-vco-hi-2 (`docs/work/rt-vco-hi-2.md`) | `w/rt-vco-hi-2` (pushed, 7a6171f) | 0.6 us | Shapers and PW measured (D120): over cost (0.57 to 1.64 us with shapers), triangle above C-1 and pulses short of 0.05 dB; real-time portamento and the hold logic open. Paused for the owner's choice of track |
| council-fixes (`docs/work/council-fixes.md`) | `w/council-fixes` (from `w/realtime`) | circuit reference | Started 2026-11-09 (D121): block-chain loads fail closed and per build, D99 relabelled, control laws, the reverse-beta fixture, VCO 2's pulse by simulation, the clone session's measurement list. T3 task `node:delegated-task:command%3Amcp%3A2a8bbb4a-b418-4e61-9d03-9dea572d7678%3Adelegate-task%3A56c3f984-c941-4746-bf9e-55071fef5d4e` |

Done (on `main`, merged here 2026-11-08): patch-gates (`docs/work/patch-gates.md`), all fourteen manual patch gates complete on the current reference; the three patch tests pass again on `main` and here, so workers no longer skip them; T3 task `node:delegated-task:command%3Amcp%3A4deb3f92-69c5-4457-aa0d-b92048f91899%3Adelegate-task%3A1c775891-b5ba-48aa-a189-512f3a2c3fd5`.

**Pending for plugin-kit** (D119): the transistor's substrate GMIN as an option a network turns on. This thread cannot start a worker in the plugin-kit project; it needs a plugin-kit thread (the owner's to open) or the lead's own change, as D103. Not blocking: the MS-20's VCO model adds GMIN in its offline solve.

Next, once both report: the remaining blocks' HI models (keyboard and portamento, the VCOs with
the ring and mixer, the MG, EG1, noise, REV 2's filters), the voice as their sum, the scenarios,
the paced bench, and a first listening preview on the Tailscale page (`AGENTS.md`). Then the
plug-in (stage 2). Plugin-kit work goes to workers in the plugin-kit project.

## Workers

| Task | Branch | Worktree | PID | Session | State |
|---|---|---|---|---|---|
| convergence-3 (`docs/work/convergence-3.md`) | `w/convergence-3` (on the remote, not merged) | (removed) | (done) | `01a11806-23b2-73a3-aecc-ac83b58b9557` | D42 option 1 failed: 18 of 28 runs collapse with the stray capacitance; report and evidence in main (D45) |
| block-chain (`docs/work/block-chain.md`) | `w/block-chain` (not merged) | `~/Code/ms20-circuit-w-block-chain` | (stopped) | `01a1183e-c3fd-7ca2-b6e2-ba786e02c2ea` | Stopped 2026-10-07 23:31 on the stuck rule: control grid and mixer pass under D47; the filters collapse at tight tolerance (the 2 MHz grid member, L3h and L3q, naming the high-pass and low-pass Q4), no cause found. Output, VCA cuts and the chain's WAV not run |
| recordings (`docs/work/recordings.md`) | `w/recordings` (merged 16:20) | `~/Code/ms20-circuit-w-recordings` | (done) | `01a117b3-23d5-7562-9f14-9d74940c7159` | 16 WAVs measured, ready for the comparison (D44) |
| korg35-devices (`docs/work/korg35-devices.md`) | `w/korg35-devices` (from `w/block-chain`, merged; its last commits to follow) | `~/.t3/worktrees/ms20-circuit/t3-c90ede71` | (done) | see below | Done 2026-11-04: both cards from their sheets (ranks L5 and M5 proposed), the 2SK94's 1 ohm contacts, every other netlist byte-identical (named test). The four filter cases collapse at the same times as before (62.62, 62.85, 125.03, 250.01 ms, all naming the high-pass Q4), so the cards are not the cause. The fourteen patch gates' recorded deck hashes now need regenerating (load-gated) |
| calibration-2 (`docs/work/calibration-2.md`) | `w/calibration-2` (merged through `7efbca8`) | `~/.t3/worktrees/ms20-circuit/t3-ebc5ceed` | (done) | see below | Done 2026-11-05: adopted-Factory re-derivation passed once; all eight pitch targets and three halvings pass. All 32 scale readings are steady, with the known lowest 32-foot C at +10.460658 cents. Worker workspace: 164 passed, one ignored, three authorized exclusions; formatting and Clippy pass. Lead reviewed the logs and retained measurements (D57). |
| filter-time (`docs/work/filter-time.md`) | `w/filter-time` (from `w/korg35-devices`, not merged) | `~/.t3/worktrees/ms20-circuit/t3-626945ee` | (done) | see below | Done: the delayed L3q still collapsed at 125.03 ms; the collapse follows the clock (D51) |
| dyadic-grid (`docs/work/dyadic-grid.md`) | `w/dyadic-grid` (from `w/filter-time`, not merged) | `~/.t3/worktrees/ms20-circuit/t3-c5fa5f7a` | (done) | see below | Done: dyadic L3q collapsed at 180.29 ms, naming the high-pass Q4 (D52) |
| ngspice-mechanism (`docs/work/ngspice-mechanism.md`) | `w/ngspice-mechanism` (from `main`, not merged) | T3 delegate worktree | (done) | see below | Done: the mechanism in ngspice's PWL breakpoint arithmetic, predicted to the bit by an emulator and reproduced by synthetic decks (D54) |
| filters-l3 (`docs/work/filters-l3.md`) | `w/filters-l3` (merged locally) | `~/.t3/worktrees/ms20-circuit/t3-ea8c8df4` | (done) | see below | Done: the cure holds; the filters qualify at L1 on the 0.3 s fixture (D56) |
| cmos-model-review (`docs/work/cmos-model-review.md`) | `t3/cmos-model-review` (reviewed through `baad9be`) | `~/.t3/worktrees/ms20-circuit/t3-77497bea` | (done) | D77 | Sources do not identify a qualified replacement or terminal charge. Finite-search conclusions narrowed; real-device measurement handoff proposed. No native runs or downloads. |
| cmos-qualification (`docs/work/cmos-qualification.md`) | `t3/cmos-card-qualification` (reviewed through `f5c4918`) | `~/.t3/worktrees/ms20-circuit/t3-a021d8d8` | (done; stopped) | D75 | One candidate passes hard limits but fails typical reproduction gates. No joined run or audio; defaults unchanged. Native stop ledger remains latched. |
| eg2-cmos-review (`docs/work/eg2-cmos-review.md`) | `t3/eg2-cmos-review` (merged through `f8a92de`) | `~/.t3/worktrees/ms20-circuit/t3-cbb32a04` | (done) | D70 | Wiring matches; no sourced correction. Floating-node/charge qualification gap documented. Lead addendum finds both shared-node channel biases below threshold in retained accepted states; no new run. |
| solver-observation (`docs/work/solver-observation.md`) | `t3/solver-observation-logging` (merged through `ac1cdd4`) | `~/.t3/worktrees/ms20-circuit/t3-58d2fff7` | (done) | D68 | Both runs reproduce stock exactly. EG2 inverter charge truncation precedes IC22 clamp/shared-node Newton failure and Q17 cancellation. Correction remains unproved; the two-run allowance is consumed. |
| joined-startup (`docs/work/joined-startup.md`) | `t3/joined-startup-audit` (merged through `e113cc2`) | `~/.t3/worktrees/ms20-circuit/t3-ae08b105` | (done; stopped) | D66 | The one diagnostic reproduced every accepted time/voltage. Q17 was already in cutoff; cancellation is observed but the first rejection cause is unknown. Readiness and reference acceptance remain open. Further solver observation awaits owner approval. |
| chain-joined (`docs/work/chain-joined.md`) | `t3/joined-split-control-fixture` (merged through `97b7b2e`) | `~/.t3/worktrees/ms20-circuit/t3-320052e4` | (done; stopped) | D62 | One native case: joined L3 collapsed at 0.578052 ms before readiness, naming MG Q17 without isolating cause. Other cases not launched. No cut acceptance; no further native run commissioned. |
| chain-comparison (`docs/work/chain-comparison.md`) | `t3/chain-chain-comparison` (merged through `81abe0f`) | `~/.t3/worktrees/ms20-circuit/t3-c0597949` | (done) | D60 | Reviewed: different initialization paths; no replay defect. L3 histories pass readiness and periods, residual still fails. Four authorized cases completed; electrical-cut attribution unresolved. |
| chain-note (`docs/work/chain-note.md`) | `w/chain-note` (merged through `c5dcec1`) | `~/.t3/worktrees/ms20-circuit/t3-fb85af63` | (done; stopped per brief) | see below | Reviewed 2026-11-05: filter 0.5 us refinement passes; output qualifies at L1 with active refinement and both grids. Default-note control L1 and oscillators L3 complete. Required all-L1 VCO-period comparison fails; startup states and reset jitter prevent attributing it to an electrical cut. Filter run intentionally stopped, no complete chain or WAV (D58). |
| calibration (`docs/work/calibration.md`) | `w/calibration` (merged) | `~/Code/ms20-circuit-w-calibration` | (done) | `01a11512-9118-79c2-b1c8-6e0fb9ba5787` | Superseded by calibration-2 (D48) |

T3 delegate tasks (2026-11-04, Codex GPT-6.1 Sol, extra high, each in its own T3 worktree):
- korg35-devices: `node:delegated-task:command%3Amcp%3Afa0d873b-4f4f-4778-b0aa-54fd5224d408%3Adelegate-task%3Abe782905-f06e-4e61-ae85-04d135c9346c`
- calibration-2: thread `thread:delegated-task:command%3Amcp%3Afa0d873b-4f4f-4778-b0aa-54fd5224d408%3Adelegate-task%3A5ea5029c-1a0e-4a73-88aa-db943215fc3a`, resumed as task `node:delegated-task:command%3Amcp%3Ab2145889-89bd-4f23-99e5-35cf27454a3c%3Athread-send%3A750b65a8-c41c-4038-bd37-d8a87b17f0bc`
- filter-time: `node:delegated-task:command%3Amcp%3A9f230e50-1ebc-4d9d-b1c9-b32657f00b45%3Adelegate-task%3A9aeb9e77-1877-4207-a72e-6b397f61e776`
- dyadic-grid: `node:delegated-task:command%3Amcp%3A4b176b27-d0fe-472f-b12d-ac2d3189ed28%3Adelegate-task%3Aa7549b44-4e94-45fb-bb86-c77bad01ce3a`
- ngspice-mechanism: `node:delegated-task:command%3Amcp%3Ab2145889-89bd-4f23-99e5-35cf27454a3c%3Adelegate-task%3A01ffade8-bc7d-41fa-a25e-91ec068e4bc1`
- filters-l3: `node:delegated-task:command%3Amcp%3Ab2145889-89bd-4f23-99e5-35cf27454a3c%3Adelegate-task%3A4bcb5c22-1f1a-41f3-a659-db83f472960d`
- chain-note: `node:delegated-task:command%3Amcp%3A7ca88efc-72a0-4253-b34d-d1976da4e54a%3Adelegate-task%3Ade40669b-1ef9-4df7-971a-aae52d713aff`

omarchy rebooted at 11:58 on 2026-10-07 (not this project's doing); workers' units do not survive a reboot.
From 2026-11-04 workers run as T3 delegate tasks (Codex, GPT-6.1 Sol, extra high), each in its own
T3 worktree; their task ids are below the table. Earlier workers ran as systemd user services (`systemctl --user status ms20-w-<task>`), `Nice=19` and
idle I/O, so they outlive the lead's session: the first two, started from the session with
`setsid nohup`, were ended at 22:46 and 22:51 when the session restarted. Their output goes to
`.lead/<task>/events.jsonl` and `last.md` in the checkout.

Steer a worker with `codex exec resume <session> "<message>"`; stop one by its exact PID.

The lead's working folder is `.lead/<task>/` in the checkout (not in git): `events.jsonl`,
`last.md`, `pid`.

## Accepted

- D77: offline CMOS review accepted with lead corrections to overbroad finite-search
  and minimum-ratio inferences. Nine offline tests pass again; the complete constraints
  recompute identically. No model or native-run change. Next evidence request is
  `cmos-measurement-handoff.md`; bench access is not yet established.

- D75: CMOS qualification evidence reviewed through `f5c4918`; candidate not adopted.
  The required workspace checks pass (168 tests, one ignored, three authorized exclusions),
  plus the example test and eleven offline script tests. Lead rechecked hashes and repeated
  all eleven script tests. No new native run. See `cmos-qualification-lead-review.md`.

- D73: both requested MC-family sheets are cached and pinned, with public mirror URLs
  and 2014 revision 11 provenance recorded. All 30 sources verify offline. The fetcher
  supplies the browser user agent required by Farnell; six offline tests pass. Initial
  reading adds qualification anchors but no isolated pins 5/9 junction capacitance.
  No model or simulation changed. See `motorola-source-sheets-report.md`.
- D64: listening previews always use https://[tailnet-host-redacted]:8443/ .
  The private page and browser audio were verified from oma-laptop. Source is in
  `preview/listening/`; `scripts/publish-listening.sh` stages future updates.
- D62/D63, 2026-11-05: the joined-fixture stop is retained. The earlier completed whole-L1
  diagnostic is now available to hear, with a 96 kHz float raw file, a listening copy and
  source/failure metadata. Its export launches no transient and grants no reference pass.
  The 19 debug example tests, WAV artifact test, formatting and all-target Clippy pass.
- `w/chain-note` through `c5dcec1`, reviewed and merged 2026-11-05: the filter
  refinement and output qualification pass (D58). The default-note comparison failed,
  and no preview WAV was produced. Retained source and check-log hashes match; the worker's
  workspace log confirms 168 passed, one ignored and three authorized patch exclusions.
- `w/calibration-2` completion through `7efbca8`, reviewed and merged 2026-11-05: D55's
  pitch calibration now has its passing adopted-Factory re-derivation and stored scale checks
  (D57). This completion adds records only; code and trims were already merged. Filter
  procedure 7-4 remains open.
- The repository, the brief, the decisions D1 to D9 (2026-10-06).
- `w/sources-audit`, merged 23:04: 25 sources pinned (43.4 MB, `~/.cache/ms20-sources`), the
  fetch script failing closed (checked by the lead: exit 0 valid, exit 1 altered or missing), the
  drawing map confirmed from the scan's title blocks, the carry-over audit of eighteen blocks
  (`docs/circuit/carryover.md`). Decisions D11 to D14 follow from it.
- `w/devices`, merged 23:40: the device models from their sheets with 25 tests that fail when a
  model leaves its sheet (D15). The blocks still use the archive's cards until switched.
- `w/power`, merged 00:07: the typed shape from the TR-808 and the supply as a block (D16);
  `assumptions.md` A1 to A14.
- The cross-vendor transcription review (00:08 to 00:34): thirteen findings, the three largest
  checked by the lead against the scan (`review-transcription.md`, D17 to D19). The reviewed
  netlist is the fixture `crates/ms20-lab/tests/fixtures/reviewed-voice.cir`.
- Candidates of recordings of real units (`recordings-candidates.md`), for the owner's approval.
- `w/transcribe-pitch`, merged 01:00: the pitch side as typed data with the review's fixes (D20).
- The archive's voice, ported and diagnosed (`w/voice-first-run`, kept on the remote, not merged:
  D21).
- `w/transcribe-filters`, merged 01:30: the filter side typed; the twelve voice sections converge
  joined for 5 ms at default tolerances in 0.7 s (D22); `assumptions.md` A19 to A24.
- `w/transcribe-aux`, merged 01:51: KLM-128's modules and KLM-129 typed; every section is now
  typed (D24); `assumptions.md` A25 to A27.
- `w/voice`, merged 02:15: **the whole voice runs a note** from a held previous note (D23), about
  300 CPU s per second of audio (D25); its first WAV sent to the owner.
- The photocoupler card's floor (D26); `w/esp-comparator`, merged 02:34: the comparator card in
  Norton form, the processor's converter tracking to 8.4 V (D27).
- R169 4.3k by the owner's erratum (D35); recordings downloaded and hashed (D36).
- `w/convergence-2` (merged 14:45): the second study, no setting qualifies (D42, stuck rule);
  `w/patches` (merged 15:05): cables, 35 jacks, fourteen manual patches, 88-note plan (D43, A28).
- `w/convergence` (all of it, merged 12:52): the first study, the smoothness localisation, D38, D39;
  `w/calibration` (merged 12:55): the factory adjustments, Trims::FACTORY (D37).
- GitHub refused every push from 12:38 to about 13:25 ("Internal Server Error", over SSH and
  HTTPS, while API writes worked); pushes work again and `main` is pushed.
- `w/convergence` as far as rung L2 (merged 05:31): the plain voice with the modulation VCA plays
  its note (320 CPU s per second), D28 to D31; `w/jfet` (merged 05:31): D32.

## Next

- **D74:** the owner authorized source-based CMOS candidate qualification, including
  the compact device matrix and one joined check only after all stated gates pass.
  `docs/work/cmos-qualification.md` is the scope. Charge uncertainty stays explicit;
  the lead reviews adoption and the next full-note phase.

- **D73:** review the MC-family data against the TI-derived card before a revision:
  input loading and protection differ, while isolated-node junction charge remains
  unspecified. No numerical correction or native run is commissioned.

- **D72:** the single IC22 frozen-bias qualification completed. The current shared-node
  card measures 6 pS and zero equivalent AC capacitance; H1 is not falsified. No model
  correction is justified without physical charge evidence. All native allowances are
  consumed, and no new simulation or download is commissioned.

- **D71:** the owner approved the single stock frozen-bias OP/AC measurement. Its
  protocol and one-invocation ledger are under `eg2-node-qualification-evidence`.

- **D70:** one frozen-bias qualification of the unchanged IC22 shared node is proposed in
  `docs/work/eg2-node-qualification-proposal.md`. It uses stock ngspice, no transient or
  model change. The prior research allowance is exhausted; this new check awaits approval.

- **D68/D69:** the matched solver trace locates the path in EG2 but does not justify a
  correction. The fresh offline CMOS/source review is the next step. Both research
  transient allowances are consumed; no additional simulation is commissioned.

- **D67:** the owner approved the temporary source-build exception and bounded research
  observation. `docs/work/solver-observation.md` governs execution; no new permission
  is needed within that exact scope. Stock ngspice and the reference stay unchanged.

- **D66:** the startup audit is reviewed and stopped. The remaining cause needs rejected
  Newton-iteration observations unavailable in the saved traces. The bounded proposal
  `docs/work/solver-observation-proposal.md` requests an exception to D53 for temporary
  diagnostic builds from the cached source; it is not authorized or running.

- **D65:** the owner authorized the early-collapse audit and conditionally one instrumented
  run with unchanged circuit/startup/solver. `docs/work/joined-startup.md` is the scope.
  The lead reviews the cause and any proposed correction before further native work.

- **D62:** the joined fixture collapsed before readiness; its brief is closed at the
  recorded stop. No new native diagnostic or qualified full-note render is running.
- **D63:** the retained whole-L1 single-VCO listening diagnostic is exported under
  `preview/diagnostic-single-vco/`, with failed readiness and accuracy explicitly retained.
  The raw and listening WAVs total 1,180,916 bytes. The default two-VCO chain
  qualification remains blocked.

- **D60/D61:** the bounded comparison is reviewed; the offline analytic phase gate passes.
  `docs/work/chain-joined.md` supplies the next local acceptance fixture. No measurement
  implementation, target or physical part is changed. The complete note remains blocked.

- **Comparison continuation authorized (D59):** `docs/work/chain-comparison.md` audits
  the existing traces and permits a bounded paired diagnostic at L1 and existing L3.
  The lead reviews it before the full note and WAV resume.

- **Preview blocked (D58):** the all-L1 comparison does not isolate electrical-cut error
  because both oscillator start guards fail and initial control states differ. Review a
  comparison that separates those effects before authorizing another native experiment.
  The chain-note task has stopped; no render is running for that task. Its cache remains
  in `~/.t3/worktrees/ms20-circuit/t3-fb85af63/docs/work/chain-note-evidence/cache`.

- **Merged and pushed** (2026-11-04 22:00): `w/filters-l3` (with `w/block-chain`,
  `w/korg35-devices`, `w/filter-time`, `w/dyadic-grid`), `w/calibration-2` and
  `w/ngspice-mechanism`. On `main`: fmt and clippy pass, and `REQUIRE_NGSPICE=1 cargo test
  --workspace` passes 168 tests with one ignored and the three patch tests skipped by name (two
  load-gated, one with deck hashes stale after D49 and D55).

- The fourteen manual patch gates regenerated on the new cards and trims (D49, D55), when the
  load allows.

- **The filter collapses' signature (the lead's reading, 2026-11-04):** each starts just after the
  simulated time crosses a power of two, at the point matching its maximum step: 62.5 ms at
  0.25 us, 125 ms at 0.5 us, 250 ms at 1 us (and L3 at 2 us completes 0.3 s, short of 500 ms).
  ngspice's minimum step is 1e-11 of the maximum step, and the time's floating-point spacing
  doubles at each power of two, so a numerical cause, not a circuit one, is the candidate. The
  control and audio replays share their coincident knots exactly (checked). The whole voice's
  collapses (D42) are at scattered times and do not share the pattern. One decisive experiment is
  proposed to the owner (the stuck rule): shift the run's start so the circuit's events move
  against the power-of-two boundaries, and see which the collapse follows.

- After calibration and D38 merge: the study again on the calibrated voice (D35, D37, D38), rungs
  at reltol 1e-4 down to a 0.25 us step, its proposed measures (envelope at the EG nodes,
  harmonics and residual with VCO2's level at 0), the self-oscillating filter case, targets set
  from the real-time stage's scoring budgets; Windows when omarchy is loaded (its load reached 150
  from other agents' work).
- The sample-and-hold in the voice (its JFET F1 stops the joined solve; it passes alone), for the
  documented patches that use it (D29).
- Then the checks against the manual's figures, the reference set's design, the preview.

## Waiting on the owner

- D81 recording setup is staged on the Mac: desktop MS20 Record.command and MS20
  Recording Guide.html; project ~/Code/MS20 Reference 2026-11-06. Hardware is
  K-2 MK II and MOTU 828ES. D83 priority: targeted EG2 diagnostic, filters, oscillators, general envelopes. Fifteen mono
  returns and three short note patterns are prepared; MIDI controls notes, ES-3
  outputs stay unpatched. The guide gives six exact ES-6 return connections.
  The owner's photo is annotated at `k2-jack-map.png` on the private listening
  service and copied to the Mac desktop as MS20 Jack Map.png.
- Connected preflight at 18:40 EST: hardware-meter activity is visible and MOTU
  routes match Analog 1 / ADAT A 1–6. The running menu still has SSH-attributed
  Microphone denial and zero host input. The owner must quit the old remote menu
  and launch the desktop shortcut directly from Finder. MIDI response, physical
  jack mapping and DC coupling remain unverified; no test notes were emitted.
- Not ready to assert real-input capture: the remote two-second test wrote all
  takes with no overruns but all samples were zero. macOS logs SSH microphone
  denial. Launch the shortcut directly from Finder, grant Terminal microphone
  access if needed, and verify a held note with L. Optical clock/module assignment
  and ES-6 DC coupling must also be checked. No synth recording has been received.
- Private guide URL works from oma-laptop. Mac DNS resolves the private hostname
  to public addresses and fails on port 8443; the local desktop guide avoids that
  issue during recording. No DNS settings were changed.
- D82 adds menu D: three 60-second EG2 hold/decay/retrigger observations, the
  first capture block after signal/DC checks, before filters and oscillators (D83). See `eg2-hardware-capture.md`;
  hidden-node charge and numerical causality remain unmeasured.
- D74 remains stopped. Its verdict/ledger, models and solver settings are unchanged.
