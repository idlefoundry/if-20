# Status

The lead's working state, updated at every change, so the owner or the next lead can pick it
up. The plan is `docs/brief.md`; decisions are in `docs/decisions.md`.

Updated 2026-11-04 12:30.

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

## Workers

| Task | Branch | Worktree | PID | Session | State |
|---|---|---|---|---|---|
| convergence-3 (`docs/work/convergence-3.md`) | `w/convergence-3` (on the remote, not merged) | (removed) | (done) | `01a11806-23b2-73a3-aecc-ac83b58b9557` | D42 option 1 failed: 18 of 28 runs collapse with the stray capacitance; report and evidence in main (D45) |
| block-chain (`docs/work/block-chain.md`) | `w/block-chain` (not merged) | `~/Code/ms20-circuit-w-block-chain` | (stopped) | `01a1183e-c3fd-7ca2-b6e2-ba786e02c2ea` | Stopped 2026-10-07 23:31 on the stuck rule: control grid and mixer pass under D47; the filters collapse at tight tolerance (the 2 MHz grid member, L3h and L3q, naming the high-pass and low-pass Q4), no cause found. Output, VCA cuts and the chain's WAV not run |
| recordings (`docs/work/recordings.md`) | `w/recordings` (merged 16:20) | `~/Code/ms20-circuit-w-recordings` | (done) | `01a117b3-23d5-7562-9f14-9d74940c7159` | 16 WAVs measured, ready for the comparison (D44) |
| korg35-devices (`docs/work/korg35-devices.md`) | `w/korg35-devices` (from `w/block-chain`) | T3 delegate worktree | (T3 task) | see below | Started 2026-11-04: the Korg35's cards from their sheets, the 2SK94's ohmic resistances, the four failed filter cases once more |
| calibration-2 (`docs/work/calibration-2.md`) | `w/calibration-2` (from `w/block-chain`) | `~/.t3/worktrees/ms20-circuit/t3-ebc5ceed` | (T3 task) | see below | First pass stopped 12:15: at L3 the start guard holds (period spread 0.0075 % and 0.0094 % against 0.1 %); VCO2 C-1 failed on a 42.7 fs replay endpoint gap, fixed in 3a54846 (accepted). The two patch tests refuse under load (guard correct; skipped by name, the lead runs them later). Resumed 12:30 |
| calibration (`docs/work/calibration.md`) | `w/calibration` (merged) | `~/Code/ms20-circuit-w-calibration` | (done) | `01a11512-9118-79c2-b1c8-6e0fb9ba5787` | Superseded by calibration-2 (D48) |

T3 delegate tasks (2026-11-04, Codex GPT-6.1 Sol, extra high, each in its own T3 worktree):
- korg35-devices: `node:delegated-task:command%3Amcp%3Afa0d873b-4f4f-4778-b0aa-54fd5224d408%3Adelegate-task%3Abe782905-f06e-4e61-ae85-04d135c9346c`
- calibration-2: thread `thread:delegated-task:command%3Amcp%3Afa0d873b-4f4f-4778-b0aa-54fd5224d408%3Adelegate-task%3A5ea5029c-1a0e-4a73-88aa-db943215fc3a`, resumed as task `node:delegated-task:command%3Amcp%3Ad685d201-ad45-4f44-971f-b534fa1a96c7%3Athread-send%3A122c575f-f081-4efe-b271-d84a8e155547`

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

- After calibration and D38 merge: the study again on the calibrated voice (D35, D37, D38), rungs
  at reltol 1e-4 down to a 0.25 us step, its proposed measures (envelope at the EG nodes,
  harmonics and residual with VCO2's level at 0), the self-oscillating filter case, targets set
  from the real-time stage's scoring budgets; Windows when omarchy is loaded (its load reached 150
  from other agents' work).
- The sample-and-hold in the voice (its JFET F1 stops the joined solve; it passes alone), for the
  documented patches that use it (D29).
- Then the checks against the manual's figures, the reference set's design, the preview.

## Waiting on the owner

- Nothing (D47 accepted and the data sheets downloaded on 2026-11-04).
