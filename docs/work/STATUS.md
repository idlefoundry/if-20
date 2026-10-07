# Status

The lead's working state, updated at every change, so the owner or the next lead can pick it
up. The plan is `docs/brief.md`; decisions are in `docs/decisions.md`.

Updated 2026-10-06 23:42.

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
| voice-first-run (`docs/work/voice-first-run.md`, re-briefs `voice-first-run-rebrief.md`, `-rebrief-2.md`) | `w/voice-first-run` | `~/Code/ms20-circuit-w-voice-first-run` | 289451 | `01a1143c-b455-72b1-abc0-59efcb768698` | resumed 23:28 (unit `ms20-w-voice-first-run-3`). Found: the `.ic` on the modulation generator's integrator output disagrees with the op-amp macro's internal state and jumps 17 V in 20 ns at release, collapsing the time step (the 21 ns failure). Now: no `.ic`, a kick per oscillator, cost measured on 50 ms, then 1.0 s |
| power (`docs/work/power.md`) | `w/power` | `~/Code/ms20-circuit-w-power` | 340399 | `01a11473-3592-7c12-8add-b50b54f3088c` | started 23:41 (unit `ms20-w-power`): the typed shape from the TR-808, the supply as its first section, run as a block under the voice's rail currents |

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

## Next

- Review each worker's report and branch when it finishes; merge what holds.
- Then: the transcription as typed data, block by block (from the audit's verdicts); device
  models against their data sheets; the supply as a block; the convergence study.
- The independent transcription review is cross-vendor: the archive's three reviews were all
  by the same model as its builder (GPT-6.1 Sol), so a Claude reviewer with fresh context
  reviews the carried-over transcription.

## Waiting on the owner

- Two data-sheet downloads for the Korg35's transistors (2SC1623, 2SA812), to ask at the next
  milestone report.
