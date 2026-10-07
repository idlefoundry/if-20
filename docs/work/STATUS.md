# Status

The lead's working state, updated at every change, so the owner or the next lead can pick it
up. The plan is `docs/brief.md`; decisions are in `docs/decisions.md`.

Updated 2026-10-06 22:41.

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
| sources-audit (`docs/work/sources-audit.md`) | `w/sources-audit` | `~/Code/ms20-circuit-w-sources-audit` | 3876597 | `01a1143c-b33b-74f1-8f22-36774145b3ab` | running since 22:41, omarchy, nice 19 |
| voice-first-run (`docs/work/voice-first-run.md`) | `w/voice-first-run` | `~/Code/ms20-circuit-w-voice-first-run` | 3876605 | `01a1143c-b455-72b1-abc0-59efcb768698` | running since 22:41, omarchy, nice 19 |

Steer a worker with `codex exec resume <session> "<message>"`; stop one by its exact PID.

The lead's working folder is `.lead/<task>/` in the checkout (not in git): `events.jsonl`,
`last.md`, `pid`.

## Accepted

- The repository, the brief, the decisions D1 to D9 (2026-10-06).

## Next

- Review each worker's report and branch when it finishes; merge what holds.
- Then: the transcription as typed data, block by block (from the audit's verdicts); device
  models against their data sheets; the supply as a block; the convergence study.
- The independent transcription review is cross-vendor: the archive's three reviews were all
  by the same model as its builder (GPT-6.1 Sol), so a Claude reviewer with fresh context
  reviews the carried-over transcription.

## Waiting on the owner

- Nothing.
