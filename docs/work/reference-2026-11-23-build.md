# Task: the reference build `REFERENCE_2026_11_23` (worker brief)

Branch `w/reference-2026-11-23-build`, worktree `~/Code/ms20-circuit-w-reference-2026-11-23-build` on the Linux workstation, from
`w/reference-2026-11-23` at 39bf078. The lead merges; you never push or merge.

## Goal

Turn the hardware session of 2026-11-23 into a selectable calibration of the circuit, as D86/D87 did with
`Build::REFERENCE_2026_11_06` and `Trims::REFERENCE_2026_11_06` and D97 with its REV 2 variant: a new
`REFERENCE_2026_11_23` (and its REV 2 variant) whose parts, trims and pot tapers make ngspice match the
measurements. The drawing stays the transcription's default and stays selectable; D100/D122 (the default sound is
the clone's calibration) is the lead's to wire, so propose it, don't change the default.

Read first: the shared-machine rules, `docs/brief.md`, the D86–D123 records of `docs/decisions.md` (D87, D89, D90, D91, D94, D96,
D97, D100, D117–D123 especially), and the measurements:

- `docs/calibration/reference-2026-11-23.md`: the report, and its section "The calibration `REFERENCE_2026_11_23`",
  which lists the owner's answers.
- `docs/calibration/reference-2026-11-23/{oscillators,envelopes,filters}.md` and their `*-results.json`: the
  tables to fit.

## The owner's decisions (2026-11-23): all in scope

1. **Measured knob laws as typed tapers on the reference build.** These are:
   - every EG time pot (EG1: 3, EG2: 4), which share one law;
   - both LEVEL pots;
   - PW;
   - PORTAMENTO;
   - MG FREQ;
   - both PEAK pots: the 1/Q line with onset at mark 8.6, plus the limiter ceiling.

   A taper is a resistance fraction against the dial mark, fitted so that the block, simulated in ngspice, gives
   the measured value at every printed mark. Find how the build reads pot tapers today: `part::Taper`,
   `panel.rs`, and the council's D123 fix. Extend that mechanism rather than adding a second one.
2. **CUTOFF below mark 5: option (b).** Give the CUTOFF pots a measured taper, keep D87's 430 kΩ R91 and R129 and its
   VR7 and VR8 trims, and fit both filters' self-oscillation pitch per mark. This covers REV 1 LP and HP and REV 2 LP.
   Fit REV 2 HP later, from round 2.
3. **D91: option (b), the attack threshold** (R181, R176, R182), with D35's R169 kept. Fit it to the measured EG2
   attack end of 4.80–4.84 V and sustain top of 5.05 V unloaded. The ES-6 loads EG2 OUT by 0.7 %, so the readings
   ×1.0074 give the unloaded level.
4. **VCO 2's pulse (D89, D94).** Refit the option against the measured duty at two pitches or more: duty =
   5.22 % + f × 23.3 µs. If one resistor can't produce the pitch-proportional term, add the comparator's response
   (its slew) to the option, and say so in the report.
5. **PINK's pole** goes from the drawing's 32.9 Hz to the measured 38.6 Hz, by one capacitor value on the reference
   build (`docs/circuit/noise.md`).
6. **The VCA.** Test `circuit::Vca::Early` and `Klm307` against the measured gain against EG2 volts, which is linear
   in volts with a soft threshold below about 1 V and −81.6 dB leakage. Pick the one that fits. If neither fits,
   don't invent a third: write the question in the report.

The knobs measured in round 2 come later as a separate task, once their analysis exists: FM MG and FM EG1
depth, the four filter MG and EG2 depths, PWM depth with the jack in, VCO 2 PITCH, and REV 2 HP's CUTOFF and PEAK.
Leave the taper mechanism able to take them, but don't fit them now.

## Out of scope

- The real-time models: carrying the new build into the HI models is a later task.
- The plug-in, its default sound and its presets.
- `docs/decisions.md` and `docs/work/STATUS.md`: they're the lead's, so put your proposals in your report.
- Listening previews: not needed for this task.

## Limits (from the shared-machine rules; they're binding)

- **Priority:** run heavy work at nice 19 (`nice -n 27` from −8) under `ionice -c3`, with `CARGO_BUILD_JOBS=4` and
  your own `CARGO_TARGET_DIR`.
- **ngspice:** only through `plugin-kit-spice` or `scripts/ngspice.sh`, with its slots and lock.
- **Processes:** kill only your own, by exact PID, after reading the command line.
- **Git:** commit small steps on this branch; leave nothing uncommitted at the end; never push, merge or touch
  another branch or main.
- **Disk:** the Linux workstation's /home has about 100 GB free and is shared, so keep run outputs small and delete your own
  scratch files.
- **Off limits:** don't read `~/Code/DAW-v2`, `~/Code/daw-scratch` or `~/Code/daw-corpus-*`; `~/Code/ms20-reference`
  is read-only; no downloads.
- **When Linux workstation is loaded:** the Mac (`ssh mac`, Homebrew ngspice 47) may run ngspice when idle. Record which
  machine made every file.

## Checks

- `cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets -- -D warnings`.
- `REQUIRE_NGSPICE=1 cargo test` for the crates you touch.
- Add tests that pin the reference build's fitted results:
  - every fitted mark within a stated tolerance of the measurement;
  - the drawing build unchanged.

  Show at least one of these tests failing with a fit deliberately broken before you trust it.

## When you need a decision, or get stuck

Stop that part, write the question with its evidence in your report, and carry on with the rest. Follow the stuck
rule: three experiments in a row with no identified cause, or two hours on one failure, means stop that part and
write it up. Never loosen a tolerance to pass.

## Deliver

`docs/work/reference-2026-11-23-build-report.md`:

- For each of 1–6: what changed (part, value, taper table), the ngspice fit against the measurement at each mark,
  the residual, and the tests that pin it.
- What wasn't done, and why.
- Proposals for the lead.

Finish with: the commit hash, the exact check commands and their results, the machines used, and any scratch you
kept.
