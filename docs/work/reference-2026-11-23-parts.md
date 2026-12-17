# Task: the owner's second answers on `REFERENCE_2026_11_23` (worker brief)

Branch `w/reference-2026-11-23-build`, worktree `~/Code/ms20-circuit-w-reference-2026-11-23-build` on the Linux workstation. This
continues from bdd14bb, after the build task and its round 2. Read `docs/work/reference-2026-11-23-build-report.md`
(both parts) first: it found the questions answered here. The lead merges; you never push or merge.

## The owner's answers (2026-11-23, late): all in scope, on the reference build only

1. **VCA:** switch `REFERENCE_2026_11_23` (and its REV 2 variant) to `circuit::Vca::Klm307`. In the report and in a
   test, record the shortfall below about 1.5 V (4.7–5.7 dB at 0.84 V) and the missing −81.6 dB bleed. Check what
   else the switch changes: fitted results that depended on `Early` (LEVEL's dB law, anything measured through the
   VCA) must be re-verified, and refitted if they move.
2. **EG time scale:** fit one timing part per EG time control, so that mark 10 matches the clone, as D87 did with
   resistors. The controls are EG1 DELAY, EG1 ATTACK, EG1 RELEASE, EG2 HOLD, EG2 ATTACK, EG2 DECAY and EG2 RELEASE.
   - The shared EG law (the taper) then keeps every mark's shape.
   - Choose the part that sets that control's time alone, without disturbing the others or the levels.
   - Use E24/E96 values and say which.
   - Re-check HOLD's marks 9 and 10 (14.27 s and 15.42 s) afterwards.
   - EG2 simulations need a maximum step of 100 µs or less.
3. **PORTAMENTO:** try C6 at 270 nF, the nearest value that reaches marks 9 and 10 (the drawn track tops out at
   388 ms). C6 is also the keyboard's hold capacitor, so confirm in ngspice that the CV hold after release still
   behaves as measured (round 1's KBD-hold take: the CV holds through the release). Refit the PORTAMENTO taper
   with the new C6. If the hold degrades measurably, stop that part and report.
4. **R169:** refit it, so the full-sustain level reaches the metered 5.05 V unloaded. It is 4.93 V now, with R181 at
   39 kΩ keeping the attack end at 4.81–4.84 V. Re-check the attack end after the refit, and refit R181 again if it
   moves.
5. **VCO 2 PITCH range:** change R55 from 75 kΩ to 36 kΩ (E24, by hand), so the drawn track reaches the clone's
   range of −26.3 to +27.7 semitones at MIDI 60. Then refit `MeasuredLaw::Vco2Pitch` to all 11 marks.

Also these lead's decisions: R69 stays 19.8 kΩ, and REV 2's depth pots keep their printed letters.

## Out of scope

- PWM IN: the owner approved it as its own later task, so don't start it.
- The FM switch.
- The real-time models, the plug-in, `docs/decisions.md`, `docs/work/STATUS.md` and previews.

## Limits, checks, stopping, delivery

As in `docs/work/reference-2026-11-23-round2.md`. the shared-machine rules is binding.

- Work at nice 19 under ionice with CARGO_BUILD_JOBS=4 and your own small CARGO_TARGET_DIR, deleted at the end.
  /home has about 70 GB free.
- ngspice only through the slots. Kill only your own PIDs. Never push or merge.
- Keep the drawing and 2026-11-06 netlists byte-identical.
- Pin every new part and refit with a test, and show one test failing on a broken fit.
- Report the tests that fail only on the load guard, and pass when run alone.
- Stuck rule: three experiments in a row with no identified cause, or two hours on one failure, means stop that
  part and write it up.
- The worktree's `target/` directory, about 428 MB from 22:01, isn't yours. Leave it.

Append a part "Owner's answers" to `docs/work/reference-2026-11-23-build-report.md`, in the per-item format:

- what changed (part and value);
- the fit at each mark, with residuals;
- what else moved and was re-verified;
- the tests;
- what wasn't done;
- questions.

Finish with the commit hash, the exact check commands and their results, and the machines used.
