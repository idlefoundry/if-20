# Status

The lead's working state, updated at every change, so the owner or the next lead can pick it
up. The plan is `docs/brief.md`; decisions are in `docs/decisions.md`.

Updated 2026-10-07 01:50.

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
| voice (`docs/work/voice.md`) | `w/voice` | `~/Code/ms20-circuit-w-voice` | 646897 | `01a114d9-a080-79d1-bcc4-e2cbccaec13b` | The joined voice converges (5 ms 0.64 CPU s, 50 ms 5.6 CPU s, silent) but with no key held the hold capacitor sits at -2.86 V and the VCOs stall. Resumed 01:49 (unit `ms20-w-voice-2`) with D23: the operating point with the key held, released after t = 0, pressed again once settled |
| transcribe-aux (`docs/work/transcribe-aux.md`) | `w/transcribe-aux` | `~/Code/ms20-circuit-w-transcribe-aux` | 554043 | `01a114bd-887f-7732-acb7-9f18c27e812f` | Stopped 01:10 on a source-stepping warning in the external signal processor's operating point (a comparator card's internal node), with its equivalence test, pages and measurements unfinished. Resumed 01:12 (unit `ms20-w-transcribe-aux-2`) to finish them and characterise the warning without editing the shared card |

Workers run as systemd user services (`systemctl --user status ms20-w-<task>`), `Nice=19` and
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

## Next

- Review and merge `w/transcribe-aux`; tell the voice worker to merge `main` and add KLM-128.
- The voice joined from the typed sections, one note from a settled operating point, timed
  (`docs/circuit/timing.md`), its WAV for the owner; the reusable WAV and resampling code is in
  `w/voice-first-run` (`crates/ms20-lab/src/audio.rs`, `run.rs`).
- Then the convergence study, calibration (the adjustment procedures), the preview.

## Waiting on the owner

- Two data-sheet downloads for the Korg35's transistors (2SC1623, 2SA812), and the recordings
  in `recordings-candidates.md`: asked at the milestone report of 2026-10-07 00:40.
