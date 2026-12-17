# Task: the KLM-307 VCA in real time, and the default switch (worker brief)

Branch `w/reference-2026-11-23-build`, worktree `~/Code/ms20-circuit-w-reference-2026-11-23-build` on the Linux workstation. This
continues from df136c3: the reference-build line with `w/realtime` and `w/rt-vco-hi-2` merged. The lead merges;
you never push or merge.

## The owner's answers (2026-11-24)

1. **(a) A full HI model of the KLM-307 VCA (`circuit::Vca::Klm307`), solved together with the low-pass,**
   because its input transistor loads LP OUT inside the low-pass's resonance loop. That loading is why the REV 1
   low-pass misses its old ceilings on `REFERENCE_2026_11_23`; with the transistor off, both builds match ngspice
   within 0.0006 dB.
2. **Switch the real-time default to `REFERENCE_2026_11_23` in the same change as the VCA model,** so the default
   always renders the full path to SIGNAL OUT.

## Read first

- the shared-machine rules and `docs/brief-realtime.md` (binding: faithful device-level models where the circuit is nonlinear,
  scored against ngspice, cost first, the four quality modes);
- D97 (the VCA switch), D100, D108, D117–D123;
- `docs/realtime/` (cost.md, fidelity.md);
- `docs/work/reference-2026-11-23-realtime-report.md`, which found the gap and has the low-pass shortfalls with
  their ceilings;
- `docs/work/reference-2026-11-23-vco-merge-report.md`;
- `docs/work/reference-2026-11-23-build-report.md`, the "Owner's answers" part on the VCA: its measured
  gain-versus-EG2 behaviour and the KLM-307's recorded shortfall against the hardware;
- `crates/ms20/src/lm13600.rs` and the REV 2 path, to reuse what the crate already has for LM13600 cores.

## In scope

1. **The model.** A real-time model of the KLM-307 VCA as the circuit draws it, joined to the low-pass block so
   LP OUT carries its load: device-level where the circuit is nonlinear, the exact discrete equivalent where it's
   linear, as the brief requires. It needs analytic Jacobians checked against central differences, and iteration
   caps that are counted, with the tests requiring none.
2. **Fidelity against ngspice on `REFERENCE_2026_11_23`.**
   - The VCA's gain against EG2 volts (0 to 5 V, including below 1.5 V), its harmonics at the takes' drive, and the
     gate-off level.
   - The REV 1 low-pass figures that were bounded shortfalls in the real-time report must come back within their
     old 2026-11-06 ceilings. Restore those ceilings, not looser ones.
   - REV 2: FILTER TYPE REV 2 has no HI model. If the VCA model needs REV 2 to render, say so and stop that part.
     Don't build REV 2's filters here.
   - The VCA's recorded shortfall against the hardware (no soft threshold, no −81.6 dB bleed) belongs to the
     circuit, not the model. The model follows ngspice.
3. **Cost.**
   - Time the joined low-pass and VCA paced, under the exclusive timing lock with `uptime` before and after, in the
     quality modes cost.md uses.
   - Compare against its HI budget slice.
   - If the slice can't be met faithfully, stop with options. That's the owner's decision under the real-time
     brief.
4. **The default switch.** In the same commit series, set `ms20::calibration::DEFAULT` to `REFERENCE_2026_11_23`.
   - Prove the default `Path` constructors render to SIGNAL OUT on it.
   - Keep `REFERENCE_2026_11_06` selectable and its render bit-identical to before, by its existing checksums.
   - Update every test or example that assumed the old default.
5. **A small extra (the lead's decision on the VCO merge's question 2).** Add a VCO 1 C-4 case at PW 0.5 on
   2026-11-23 if the Linux workstation's ngspice runs it. If it stops ("timestep too small"), record that and move on. Don't
   change the reference's solver.

## Out of scope

- REV 2's HI filters.
- The mixer, EG1, MG and noise models.
- The plug-in.
- Publishing the listening page (the lead's decision: wait for a full-voice render).
- Hardware takes on any page: the owner keeps the recordings private.
- `docs/decisions.md` and `docs/work/STATUS.md`, pushing and merging.

## Limits, checks, stopping, delivery

the shared-machine rules and the real-time brief's rules are binding.

- Work at nice 19 under ionice with CARGO_BUILD_JOBS=4 and your own small CARGO_TARGET_DIR, deleted at the end.
- ngspice only through the slots. Run timing under the timing lock. Kill only your own PIDs.
- Open no audio device, and never spin at real-time priority.
- Never search `~/Code` broadly, and never read, list or search `~/Code/DAW-v2`, `~/Code/daw-scratch` or
  `~/Code/daw-corpus-*`.
- The worktree's `target/` isn't yours.
- Don't leave wait loops running when you finish.
- Checks: `cargo fmt --all -- --check`, clippy `-D warnings`, and `REQUIRE_NGSPICE=1 cargo test` in debug for `ms20`,
  `ms20-circuit` and `ms20-lab`. Report which tests failed only on the load guard.
- Every new check must be seen failing with its feature broken.
- Stuck rule: three experiments in a row with no identified cause, or two hours on one failure, means stop that
  part and write it up.

Write `docs/work/reference-2026-11-23-vca-report.md`:

- the model's structure;
- the fidelity figures against ngspice on both builds, with the low-pass ceilings restored or not;
- cost against the budget;
- the default switch and its proof;
- the VCO 1 C-4 case;
- questions.

Finish with the commit hash, the exact check commands and their results, and the machines used.
