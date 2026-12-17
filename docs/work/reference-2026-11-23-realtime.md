# Task: the real-time models on `REFERENCE_2026_11_23` (worker brief)

Branch `w/reference-2026-11-23-build`, worktree `~/Code/ms20-circuit-w-reference-2026-11-23-build` on the Linux workstation. This
continues from 071422b. The branch already contains `w/realtime` at 3f158f6, the real-time stage. The lead merges;
you never push or merge.

## Read first

- the shared-machine rules;
- `docs/brief-realtime.md`, the real-time stage's brief and rules. Its rules bind this task: faithful to the
  circuit, scored against ngspice, every calibrated value as data read from `ms20-circuit`, cost first;
- the D100–D123 records of `docs/decisions.md`, especially D100, D108, D117–D123;
- `docs/realtime/` (cost.md, fidelity.md and the HI notes);
- `docs/work/reference-2026-11-23-build-report.md`, all six parts. They describe what the new build changes:
  - measured tapers (`Tapers`, `MeasuredLaw`);
  - PINK's C2, R181, R169, R69;
  - the VCA set to `Vca::Klm307`;
  - the seven EG timing tracks;
  - C6 at 270 nF and R55 at 36 kΩ;
  - the `PwmIn` jack and its 402 kΩ normal;
  - the refitted laws on the loaded filter bench.

## Goal

The real-time crate `ms20` (the HI models) renders `REFERENCE_2026_11_23` and its REV 2 variant as faithfully as it
renders `REFERENCE_2026_11_06` today, with every new part, trim and taper read from `ms20-circuit` as data, never
copied as constants.

1. **Survey.** Find every place in `crates/ms20` that fixes a build, trim, part value or pot law:
   - `hi/rev1.rs`'s `BUILD` and `TRIMS` constants, `hi/filter.rs`, the EG2 models' `Build::DRAWING`;
   - how panel marks become electrical fractions in the real-time path, and whether that reads `Tapers`.

   Record the list in the report before changing anything.
2. **Make the build a parameter where it is a constant.** The HI models should take the build and trims they
   model, through the same `Parts` the circuit uses, so that the new parts flow through. Keep the current default
   behaviour (`REFERENCE_2026_11_06`) unchanged; see "The default" below.
3. **Tapers.** Make the real-time path convert panel marks to fractions through the build's `Tapers`, so the
   reference build's measured laws apply.
4. **Re-verify each existing HI model against ngspice on `REFERENCE_2026_11_23`,** with the same figures and
   tolerances its acceptance used (D117–D120): REV 1 and REV 2 filters, EG2, the VCO cores, and whatever else
   exists. Where a model's structure can't carry a new part, or misses its tolerance on the new build, record it as
   a bounded shortfall with the evidence, and stop that block. Two to expect:
   - **The VCA:** is there an HI model of `Vca::Klm307`? If not, report it.
   - **PWM IN:** the real-time path needs the PW threshold's top voltage, from the normal or the jack. Model the
     normal now. The jack's cable is out of stage 1's scope.
5. **Cost.** If a change touches a costed path (the filters, EG2, the VCA), re-time it under the timing lock as
   `docs/realtime/cost.md` does, with `uptime` before and after, and report any slice it now misses.

## The default

D100 makes the hardware reference's calibration the default. Switching the real-time default from
`REFERENCE_2026_11_06` to `REFERENCE_2026_11_23` is a change to the calibration, so it's the owner's and the lead's
decision. Make the switch a one-line change, prove both builds render, and propose it in the report. Don't flip it.

## Out of scope

The plug-in (stage 2), patch cables, a user-facing PWM IN, the FM switch, new HI models for blocks that have none
yet (report them), `docs/decisions.md`, `docs/work/STATUS.md`, pushing and merging.

## Limits, checks, stopping, delivery

the shared-machine rules and the real-time brief's rules are binding.

- Work at nice 19 under ionice with CARGO_BUILD_JOBS=4 and your own small CARGO_TARGET_DIR, deleted at the end.
  /home is near full, so check `df` first.
- ngspice only through the slots. Run timing under the timing lock. Kill only your own PIDs. Open no audio device.
- Never search `~/Code` broadly, and never read, list or search `~/Code/DAW-v2`, `~/Code/daw-scratch` or
  `~/Code/daw-corpus-*`.
- The worktree's existing `target/` isn't yours.
- Checks: `cargo fmt --all -- --check`, clippy `-D warnings`, and `REQUIRE_NGSPICE=1 cargo test` in debug for every
  crate you touch, now including `ms20`. Report which tests failed only on the load guard.
- Every new check must be seen failing with its feature broken.
- Listening previews (the shared-machine rules: the private local-network listening page through `scripts/publish-listening.sh`) are wanted if
  you can render the new build beside the old one and beside the hardware takes, honestly labelled. If that isn't
  quick, say so and skip it.
- Stuck rule: three experiments in a row with no identified cause, or two hours on one failure, means stop that
  part and write it up.

Write `docs/work/reference-2026-11-23-realtime-report.md`:

- the survey;
- per HI model: what changed, the ngspice figures on both builds, and pass or bounded shortfall;
- cost changes;
- missing models;
- the proposed default switch;
- questions.

Finish with the commit hash, the exact check commands and their results, and the machines used.
