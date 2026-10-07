# Status

The lead's working state, updated at every change, so the owner or the next lead can pick it
up. The plan is `docs/brief.md`; decisions are in `docs/decisions.md`.

Updated 2026-10-07 06:20.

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
| convergence (`docs/work/convergence.md`) | `w/convergence` | `~/Code/ms20-circuit-w-convergence` | 1080026 | `01a11502-1a33-74d1-8f21-a7b68b1fedcb` | L2 and L3 (reltol 1e-4) complete every case; L4 (1e-5) collapses on the plain note. Resumed 06:19 (unit `ms20-w-convergence-12`) under D33: collapses are results, half-step rungs at 1e-4 as the reference, a robust driven-case period |
| calibration (`docs/work/calibration.md`) | `w/calibration` | `~/Code/ms20-circuit-w-calibration` | 1073912 | `01a11512-9118-79c2-b1c8-6e0fb9ba5787` | First candidate: every C at 8' within 1.4 cents, keyboard halving 0.096 %, both filters 500.06 Hz; C-1 at 32' 12 cents sharp, then an operating point failed at one trim. Main (D28 to D32) merged into it; resumed 06:11 (unit `ms20-w-calibration-2`) for the joint 32' solve and the constants |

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
- `w/transcribe-aux`, merged 01:51: KLM-128's modules and KLM-129 typed; every section is now
  typed (D24); `assumptions.md` A25 to A27.
- `w/voice`, merged 02:15: **the whole voice runs a note** from a held previous note (D23), about
  300 CPU s per second of audio (D25); its first WAV sent to the owner.
- The photocoupler card's floor (D26); `w/esp-comparator`, merged 02:34: the comparator card in
  Norton form, the processor's converter tracking to 8.4 V (D27).
- `w/convergence` as far as rung L2 (merged 05:31): the plain voice with the modulation VCA plays
  its note (320 CPU s per second), D28 to D31; `w/jfet` (merged 05:31): D32.

## Next

- The sample-and-hold in the voice (its JFET F1 stops the joined solve; it passes alone), for the
  documented patches that use it (D29).
- Then the checks against the manual's figures, the reference set's design, the preview.

## Waiting on the owner

- Two data-sheet downloads for the Korg35's transistors (2SC1623, 2SA812), and the recordings
  in `recordings-candidates.md`: asked at the milestone report of 2026-10-07 00:40.
- R169: 43K as printed makes the sustain nearly silent (4.4 % of the peak at SUSTAIN 10); asked
  02:18 whether to treat 4.3k as an erratum (D13).
