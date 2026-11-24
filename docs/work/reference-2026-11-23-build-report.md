# The reference build `REFERENCE_2026_11_23`: worker report

Branch `w/reference-2026-11-23-build` (worktree `~/Code/ms20-circuit-w-reference-2026-11-23-build` on
omarchy), from `df5a7d1`. Brief: `docs/work/reference-2026-11-23-build.md`. Every simulation is ngspice 47
on omarchy through plugin-kit-spice's slots and timing lock (the fit driver ran at nice 19 under ionice
idle); no other machine ran anything. The measurements are `docs/calibration/reference-2026-11-23*`.

## What was built

`circuit::Build::REFERENCE_2026_11_23` and `REFERENCE_2026_11_23_REV2` (the KLM-307 filters), paired with
`Trims::REFERENCE_2026_11_23` (D87's VR7 and VR8 and D97's KLM-307 trims, unchanged). Beside
`REFERENCE_2026_11_06` they change:

| Build field | Drawing | `REFERENCE_2026_11_23` | Decision |
|---|---|---|---|
| `tapers` (new) | `Tapers::Drawing`: printed letters | `Tapers::Reference20261123`: measured laws | 1, 2 |
| `eg2_threshold` (new) | R181 43 kΩ | R181 39 kΩ (E24) | 3 (D91 option b) |
| `vco2_pulse` | R69 22 kΩ (D89's option: 20 kΩ) | R69 19.8 kΩ (E192) | 4 |
| `pink` (new) | C2 22 nF | C2 18.7 nF (E48) | 5 |
| `vca` | `Early` | `Early`, unchanged: neither VCA fits (question 1) | 6 |
| `cutoff_sum`, `klm307_cutoff_sum`, `vco2_saw` | drawn | D87's 430 kΩ, D97's 220K and 240K, D90's 100 kΩ, kept | 2 |

The drawing stays the transcription's default build, and `Build::DRAWING`, `KLM307`,
`REFERENCE_2026_11_06` and its REV 2 variant produce netlists identical to the base commit's (pinned by
digest in `the_drawing_and_the_earlier_builds_are_unchanged`). The new build's netlist differs from
`REFERENCE_2026_11_06`'s in exactly three lines, R181, C2 and R69 (`the_new_build_changes_three_parts`):
a taper never changes a netlist.

| Decision | Status | Residual against the measurement |
|---|---|---|
| 1. Measured knob laws | done, with shortfalls where the drawn track can't reach | see each law; EG scale and HP PEAK away from CUTOFF 6 are questions |
| 2. CUTOFF taper, D87 kept | done (REV 1 LP and HP, REV 2 LP) | REV 1 within 0.25 cent at marks 0 to 9 (mark 10 out of band); REV 2 within 0.56 cent at marks 0 to 10 |
| 3. D91 option (b) | done | attack end 4.81 to 4.84 V (measured 4.80 to 4.84); sustain top 4.93 V against 5.05 V (R169 kept) |
| 4. VCO 2's pulse | done, one resistor, no slew | within 0.15 point at five pitches, read as the analysis reads it |
| 5. PINK at 38.6 Hz | done | 38.68 Hz (+0.2 %) |
| 6. The VCA | tested; neither fits | both miss the soft threshold below about 1.5 V; question 1 |

## The taper mechanism

D123's council fix reads a control's taper from the chosen build's part (`patches::Control::taper`), and
`Control::electrical_with` turns a dial mark into the pot's electrical fraction. That mechanism is
extended, not duplicated:

- `part::Taper::Measured(MeasuredLaw)`: a law is a table of the electrical fraction at the printed marks 0 to
  10, interpolated linearly between marks (`MeasuredLaw::fraction`). `Taper::letter` gives `M`.
- `circuit::Tapers` (`Drawing`, `Reference20261123`) is a `Build` field; each section with a measured knob
  takes it (`*_tapered` beside the old functions, which pass `Drawing`) and calls
  `tapers.pick(printed_letter, law)`.
- `Control::electrical_with` maps `Taper::Measured(law)` to `law.fraction(dial)`; the generic two-decade
  curve still serves the printed letters.
- Round 2's knobs (FM MG and EG1 depth, the four filter MG and EG2 depths, PWM depth with the jack in,
  VCO 2 PITCH, REV 2's high-pass CUTOFF and both REV 2 PEAKs) need only a `MeasuredLaw` variant, its table
  and a `tapers.pick` at their pot. REV 2's high-pass CUTOFF and both REV 2 PEAK pots keep their printed
  letters on `REFERENCE_2026_11_23_REV2` until then (pinned by
  `the_reference_build_reads_its_laws_and_the_drawing_its_letters`). VCO 2 PITCH is bipolar; its dial
  conversion already offsets the mark by 5, so a law there is indexed by marks 0 to 10 of the whole travel.

## How the fits ran

`examples/reference_2026_11_23_fit.rs` (the `fit-*` commands) and the benches in
`ms20_lab::reference_2026_11_23`: each block isolated as the lab's existing benches isolate it, its pot
swept over a grid of fractions, each measured mark inverted from the grid and then refined by secant steps
on the block's own simulated value until it lands on the measurement. The `verify` command then sets each
knob by its dial mark through the build's taper (`Control::electrical_with` on `REFERENCE_2026_11_23`)
and simulates every mark again; the tables below are that verification, from the committed tables. The
JSON is in `docs/work/reference-2026-11-23-build-evidence/` (its README lists the files).

Where the drawn circuit can't reach a measurement over its whole track the mark sits at the track's end
and the residual is given; the brief's tolerance rule applies (none was loosened to pass).

## 1. Measured knob laws

### The EG time law (VR27 to VR29, VR34, VR33, VR32, VR31.RELEASE)

Every drawn EG time is linear in its rheostat's fraction to within 0.3 % (attack, release, decay) or
2.4 % (DELAY, HOLD) of its range. One law serves all seven, as the measurements show: for each of the six
controls with a measured mark 10 (EG1 ATTACK to 63 %, RELEASE τ, DELAY; EG2 ATTACK to 63 % of its end,
DECAY τ, RELEASE τ) the fraction giving its measured share of its range was found from its ngspice grid,
and the law is the median of the six at each mark.

| Mark | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Fraction | 0 | 0.0161 | 0.0555 | 0.0950 | 0.1303 | 0.1528 | 0.1799 | 0.3524 | 0.6452 | 0.9122 | 1 |

Each control's simulated share of its range under that law, against its measured share (per cent of the
measured share, marks 1 to 9):

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 |
|---|---|---|---|---|---|---|---|---|---|
| EG1 DELAY | −13.3 | −8.8 | −3.9 | −4.2 | −2.9 | −3.7 | −11.1 | −7.0 | −2.1 |
| EG1 ATTACK | −2.5 | −6.6 | −1.0 | −3.5 | −1.3 | −1.0 | −1.2 | +2.6 | +2.8 |
| EG1 RELEASE | +8.5 | +6.6 | +5.1 | +7.4 | +10.4 | +7.0 | +5.1 | +1.5 | +3.9 |
| EG2 ATTACK | +4.1 | −2.0 | −2.3 | −2.6 | −3.2 | −1.8 | +1.2 | −0.9 | −3.3 |
| EG2 DECAY | +7.6 | +9.5 | +14.2 | +13.0 | +10.4 | +11.2 | +3.5 | −1.9 | −0.5 |
| EG2 RELEASE | −6.5 | +2.2 | +1.0 | +2.8 | +1.3 | +1.0 | −1.6 | +0.9 | +0.5 |

That spread is the reference's own: its six controls differ from their median by as much. HOLD, which
the law did not use (its mark 10 outlasted the takes), lands at 0.104, 0.344, 0.935, 1.53, 2.07, 2.41,
2.83, 5.53 and 10.35 s at marks 0 to 8, against 0.103, 0.344, 0.853, 1.406, 1.852, 2.213, 2.621, 6.096 and
10.337 s: within 0.3 % at marks 0, 1 and 8, and 7 to 10 % elsewhere.

**The law cannot set each control's scale.** At mark 10 the drawn circuit gives (circuit / measured):

| EG1 DELAY | EG1 ATTACK | EG1 RELEASE | EG2 HOLD | EG2 ATTACK | EG2 DECAY | EG2 RELEASE |
|---|---|---|---|---|---|---|
| 11.4 / 6.62 s (1.72) | 6.49 / 6.08 s (1.07) | 6.61 / 6.86 s (0.96) | 16.6 s / over 11 s | 5.99 / 4.01 s (1.50) | 6.38 / 9.92 s (0.64) | 6.80 / 9.57 s (0.71) |

So on the reference build every mark of EG1 DELAY and EG2 ATTACK runs about 1.5 to 1.7 times long and
EG2 DECAY and RELEASE about 0.64 and 0.71 times short. A taper is a fraction and can't scale a time; the
fix is a part per control (question 2). The mark-0 floors also differ (EG1 attack 0.86 against 1.48 ms,
release 3.9 against 8.8 ms, EG2 decay 9.9 against 6.7 ms): those are the tracks' end resistances, not the
law.

### LEVEL (VR13, VR14)

The mixer with each saw driven at the VCO's buffer side, so VCO 1's R4 and the reference build's 100 kΩ on
VCO 2 sit between the source and the pot as on the board; the gain at 1 kHz re mark 10. Both pots were
fitted; the law is the mean of the two fits (they differ by the measured pots' own 0.3 dB).

| Mark | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Fraction | 0 | 0.01256 | 0.04402 | 0.07813 | 0.11157 | 0.14228 | 0.17288 | 0.38820 | 0.64874 | 0.92072 | 1 |
| VR13 residual, dB | (−50.5) | −0.09 | +0.13 | +0.11 | +0.06 | +0.07 | +0.07 | −0.11 | −0.07 | −0.13 | 0 |
| VR14 residual, dB | (−50.5) | +0.10 | −0.12 | −0.10 | −0.06 | −0.06 | −0.07 | +0.11 | +0.07 | +0.13 | 0 |

Mark 0 is the track's end: the reference's −66.6 dB there is its own noise and gate floor, the circuit's
−117 dB is the pot's 0.1 Ω end.

### PW (VR9)

VCO 1's comparator output at about MIDI 48 (1 V on VCO 1's CV: 124.8 Hz), the narrow share of each period
at the midpoint of its swing.

| Mark | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Fraction | 0.00278 | 0.0429 | 0.14503 | 0.23519 | 0.33369 | 0.42063 | 0.51334 | 0.6069 | 0.70455 | 0.7897 | 1 |
| Measured narrow % | 49.8 | 47.2 | 40.6 | 34.8 | 28.5 | 23.0 | 17.2 | 11.4 | 5.4 | none | none |
| Circuit narrow % | 49.84 | 47.22 | 40.58 | 34.78 | 28.49 | 23.00 | 17.20 | 11.41 | 5.39 | none | none |

The drawn pulse ends at fraction 0.7837 (1.34 % at 0.77, 0.36 % at 0.78, none at 0.79); mark 9 is placed
so the dial reaches that point at the measured 8.93. The fit reads the comparator directly; the session read
the duty from the main output's harmonics, which at 130 Hz and PW's 30 harmonics differs by under 0.1 point
(see decision 4 for where it doesn't).

### PORTAMENTO (VR10)

The keyboard alone, key 24 pressed from rest; the glide's time constant fitted to 10 to 95 % of the step
on KBD CV, as the session's analysis fitted it.

| Mark | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Fraction | 0 | 0.01963 | 0.05749 | 0.09109 | 0.12575 | 0.14262 | 0.17207 | 0.42049 | 0.75693 | 1 | 1 |
| Measured τ, ms | (1.2 ms slew) | 8.8 | 25.3 | 39.8 | 54.6 | 61.7 | 74.2 | 175.2 | 302.3 | 432.6 | 473.6 |
| Residual, % | (a slew) | +0.18 | +0.02 | 0.00 | +0.02 | +0.11 | −0.01 | +0.01 | −0.01 | **−10.3** | **−18.1** |

The drawn track ends at τ 388 ms (VR10 2 MΩ with C6 220 nF), short of marks 9 and 10, so both sit at the
track's end (question 3). Mark 0 on the reference is a 1.2 ms slew, not a lag; the circuit's step at the
track's end has no comparable time constant.

### MG FREQ (VR25)

The MG alone at WAVE 5, the triangle's frequency from its crossings.

| Mark | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Fraction | 0 | 0.04339 | 0.1583 | 0.2825 | 0.39018 | 0.49938 | 0.59938 | 0.70919 | 0.8252 | 0.93951 | 1 |
| Measured, Hz | 0.0930 | 0.9694 | 3.277 | 5.757 | 7.911 | 10.077 | 12.084 | 14.262 | 16.608 | 18.901 | 20.505 |
| Residual, % | +0.13 | −0.08 | −0.15 | −0.02 | −0.08 | +0.08 | −0.08 | +0.11 | +0.02 | +0.12 | **−1.74** |

The drawn MG is linear in its pot (0.093 Hz to 20.15 Hz); the reference's mark 10 lies 1.7 % past the
track's end.

### PEAK, REV 1 (VR19, VR22)

Both filters' small-signal response at CUTOFF 6 (the fitted CUTOFF law's mark 6), relative to the open
setting as each take is relative to its open take; the peak above the passband taken an octave and more
from the filter's measured oscillation at that mark (the analysis's convention).

| Mark | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| LP fraction | 0 | 0.13485 | 0.14935 | 0.23561 | 0.31652 | 0.38831 | 0.47087 | 0.55998 | 0.64633 | 0.83172 | 1 |
| LP measured dB | 0.1 | 0.1 | 0.3 | 2.0 | 3.9 | 5.7 | 8.0 | 11.1 | 15.7 | osc. | osc. |
| LP residual dB | −0.09 | +0.01 | −0.01 | 0.00 | 0.00 | 0.00 | 0.00 | 0.00 | 0.00 | | |
| HP fraction | 0 | 0.2716 | 0.35626 | 0.45157 | 0.52217 | 0.56975 | 0.61013 | 0.64066 | 0.6633 | 0.81364 | 1 |
| HP measured dB | −0.1 | 0.0 | 2.3 | 5.0 | 7.3 | 9.2 | 11.2 | 13.1 | 14.9 | osc. | osc. |
| HP residual dB | **−1.03** | 0.00 | 0.00 | 0.00 | 0.00 | −0.01 | −0.02 | 0.00 | 0.00 | | |

The **onset**: both drawn filters' small-signal peak diverges at PEAK fraction 0.752 (40 dB on the finest
grid), where their poles cross the axis. Mark 9 is placed so the dial crosses 0.752 at the measured 1/Q zero,
8.57 (LP) and 8.59 (HP), between the fitted mark 8 and mark 9; mark 10 is the track's end. So the reference
build's filters start to oscillate at 8.6 as the clone's do, and not between 7 and 8 as the drawn dial does.

Shortfalls: the drawn high-pass at PEAK 0 sits 1.0 dB under its passband near its corner where the clone's
is flat (the skirt's shape, not the taper). And outside the fit, at PEAK 7 and other CUTOFF marks
(`verify ref peak7`): the low-pass is within 0.21 dB at CUTOFF 4 and 0.44 dB at CUTOFF 8, but the drawn
high-pass peaks 3.6 dB (CUTOFF 2) and 4.4 dB (CUTOFF 4) above the clone's 14.9 and 13.0 dB. Its Q depends on
its cutoff more than the clone's does, and one PEAK taper can't follow the CUTOFF (question 4). The
peak's frequency at PEAK 7 also differs by up to 104 cents (LP, CUTOFF 6: 1558 against 1467 Hz), the AC
grid's resolution being 24 cents.

**The limiter ceiling** (the brief's "plus the limiter ceiling"): not fitted. A taper sets the small-signal
1/Q; the ceiling is the clipping in the PEAK loop (D9 and D10, D20 and D21), a part of the circuit and not
of the pot. Comparing the drawn ceiling with the clone's 2 V p-p compression needs large-signal transients
at the takes' drive, which this task didn't run (question 5).

## 2. CUTOFF below mark 5: option (b), D87 kept

PEAK 10 (the PEAK track's end), each filter kicked by 10 mV for 10 µs with nothing driving, the pitch from
the rising crossings over at least 20 periods after 0.25 s or 30 periods. R91 and R129 stay 430 kΩ, VR7
0.4115 and VR8 0.4491 (D87); REV 2 keeps D97's 240K sum and FCA ADJ 0.484.

| Mark | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| REV 1 LP fraction | 0.07434 | 0.09331 | 0.20368 | 0.31342 | 0.41754 | 0.51028 | 0.60099 | 0.69627 | 0.79866 | 0.90454 | 1 |
| measured Hz | 19.45 | 22.37 | 53.16 | 132.4 | 319.9 | 705.3 | 1535.9 | 3510.9 | 8696 | 22995 | (out of band) |
| residual, cents | +0.06 | +0.03 | −0.05 | +0.03 | +0.05 | −0.02 | +0.02 | 0.00 | −0.07 | −0.24 | (48.9 kHz) |
| REV 1 HP fraction | 0.07595 | 0.11349 | 0.22283 | 0.32851 | 0.42019 | 0.50711 | 0.59462 | 0.69612 | 0.80769 | 0.91957 | 1 |
| measured Hz | 19.87 | 25.59 | 57.36 | 134.0 | 287.3 | 598.7 | 1264.3 | 3046.9 | 8202.4 | 23050 | (out of band) |
| residual, cents | 0.00 | −0.02 | −0.06 | −0.01 | −0.02 | −0.05 | −0.02 | −0.04 | +0.06 | −0.14 | (44.4 kHz) |
| REV 2 LP fraction | 0.10933 | 0.12767 | 0.22429 | 0.32415 | 0.42678 | 0.51655 | 0.60259 | 0.69432 | 0.80217 | 0.88962 | 0.93094 |
| measured Hz | 32.43 | 35.06 | 59.47 | 119.9 | 268.6 | 560.8 | 1147.8 | 2465.1 | 5922.9 | 11512.6 | 15417.8 |
| residual, cents | −0.56 | +0.16 | −0.02 | +0.05 | +0.06 | +0.03 | +0.07 | −0.04 | −0.07 | +0.09 | +0.09 |

- From mark 5 up the REV 1 fractions are within 0.011 of D87's linear dial (0.51, 0.60, 0.70, 0.80), as
  the session found D87 holds there; below 5 they bend away (mark 4 at 0.418, mark 2 at 0.204), which is the
  252 to 300 cents D87 left flat.
- Marks 0 and 1 rest on the reference's floor (19 to 26 Hz REV 1, 32 to 35 Hz REV 2); the drawn track
  reaches lower (11.6 and 12.4 Hz at its end, 23.5 Hz REV 2), so the floor is a taper that starts above
  the track's end.
- REV 1's mark 9 is the converter's ambiguous reading; 23.0 kHz (not 25.0 kHz aliased) was taken. Mark 10
  is out of the converter's band on the reference and is the track's end here; the drawn filters then
  oscillate at 48.9 and 44.4 kHz, consistent with the reference's "above 24 kHz or not at all".
- REV 2's mark 10 sits at fraction 0.931, inside the track: the clone's dial ends at 15.4 kHz, below the
  drawn track's 24.2 kHz end.
- REV 2's high-pass is round 2's (not fitted, not touched).

## 3. D91: option (b), the attack threshold

EG2 alone under one long note, SUSTAIN 10, the attack's end read where IC23.e's attack gate first changes
while EG2 is above 2 V. The drawn R181 43 kΩ ends a slow attack at 5.25 V (5.24 V at ATTACK 0.1) and peaks
5.40 V at ATTACK 0; the sustain top is 4.93 V. The threshold is Q21's base sum, about
V_BE + R181 (15.6 V / R176 + V_BE / R182), so R181 scales it; R181 39 kΩ (E24) gives:

| ATTACK fraction | 0.005 | 0.02 | 0.1 | 0 (peak) |
|---|---|---|---|---|
| Attack end, V | 4.839 | 4.817 | 4.806 | 4.967 |
| Reference (unloaded), V | 4.80 to 4.84 (marks 1 to 10) | | | 4.97 |

R181 38.3 kΩ (E96) gives 4.74 V, under the window. R176 and R182 are left drawn: R182's term is small, and
R176's E24 neighbours give 4.6 and 5.05 V. D35's R169 4.3 kΩ is kept, so the sustain top stays 4.93 V
against the reference's 5.05 V unloaded (−2.4 %), and the attack end is 0.976 of the top against the
reference's 0.953. EG2's held level and the threshold are now within 2.4 % and 0.5 % of the reference.
The EG2 ATTACK times above already use R181 39 kΩ.

## 4. VCO 2's pulse (D89, D94)

**The finding.** The pitch-proportional term (duty = 5.22 % + f × 23.3 µs) is the session's reading of the
duty, not the comparator. The analysis (`osc/vco.py`, `pulse_duty_from_harmonics`) fits an ideal pulse to
the main output's harmonics up to 6 kHz (at least 8): at 1283 Hz that is harmonics to 10.3 kHz, where the
open path is 3.3 dB down (`filters-results.json`, `sweeps.open_path`), and a rolled-off spectrum fits a
wider pulse. The reference's own table shows it: the duty is flat from MIDI 48 to 60 (5.72, 5.68 %) and
rises only from MIDI 72, where the harmonics reach the roll-off; a constant 23 µs would add 0.3 point
already between 48 and 60.

`pulse_duty_as_measured` reads the circuit the same way: the comparator's harmonics to 6000 / f (at least
8), through the open path's measured gain (REV 1 at 0.3 V p-p, interpolated in log frequency), fitted by a
port of the session's function. At the comparator itself the duty is flat or falls slightly with pitch
(R69 19.8 kΩ: 5.67, 5.66, 5.60, 5.51 and 5.42 %); read as measured it rises as the reference's does. So one
resistor does it and no slew is added:

| MIDI (Hz) | 48 (127) | 60 (254) | 72 (509) | 84 (1017) | 88 (1281) |
|---|---|---|---|---|---|
| Reference, % | 5.72 | 5.68 | 6.25 | 7.61 | 8.25 |
| R69 20 kΩ (D89), as measured | 5.24 | 5.17 | 5.74 | 7.20 | 7.99 |
| R69 19.8 kΩ, as measured | 5.65 | 5.63 | 6.10 | 7.47 | 8.15 |
| residual, points | −0.07 | −0.05 | −0.15 | −0.14 | −0.10 |
| R69 19.6 kΩ (E96), as measured | 5.96 | | 6.33 | | 8.35 |

R69 19.8 kΩ is an E192 value: the nearest E96 (19.6 kΩ) is 0.08 to 0.24 point wide and D89's E24 20 kΩ 0.26
to 0.51 point narrow (question 6). The open path used is REV 1's; the VCO takes were recorded through it.

## 5. PINK's pole

C2 across R28 (220 kΩ) at IC4.a. The noise section with an AC source in place of the lab's seeded noise
source, PINK over WHITE fitted as the session fitted it, g / (1 + (f / fc)²) from 5 Hz to 20 kHz:

| C2 | 22 nF (drawing) | 18 nF (E12) | 18.7 nF (E48, the build) | reference |
|---|---|---|---|---|
| fc | 32.89 Hz | 40.19 Hz | 38.68 Hz | 38.6 Hz |

The fit's rms is 0.002 dB. The gain below fc is 30.2 dB against the reference's 29.6 dB (R35 and R28, not in
the brief).

## 6. The VCA

The VCA alone at VOLUME 10, LP OUT driven at 1 kHz and EG2's buffer held at each SUSTAIN mark's unloaded
level (the ES-6's reading × 1.0074); gain re SUSTAIN 10, in dB, circuit minus reference:

| EG2, V | 0 | 0.28 | 0.84 | 1.44 | 1.96 | 2.46 | 2.95 | 3.51 | 4.08 | 4.72 |
|---|---|---|---|---|---|---|---|---|---|---|
| Reference, dB | −80 (floor) | −42.7 | −15.3 | −10.5 | −7.9 | −6.0 | −4.4 | −3.0 | −1.8 | −0.6 |
| `Vca::Early` | −27.2 | −47.2 | −5.7 | −2.3 | −1.2 | −0.7 | −0.4 | −0.2 | −0.1 | 0.0 |
| `Vca::Early`, Q19 orange/yellow rank (R126 680K) | −32.8 | −49.3 | −5.5 | −2.0 | −1.0 | −0.5 | −0.2 | −0.1 | 0.0 | 0.0 |
| `Vca::Klm307` | −35.6 | −45.3 | −4.7 | −1.6 | −0.6 | −0.2 | 0.0 | +0.1 | +0.1 | 0.0 |

Both are linear in volts from about 2 V, as the reference is, and the KLM-307 pair is the closer (within
0.6 dB from 1.96 V up, the early stage from 2.95 V). Neither has the reference's soft threshold: both cut
off near 0.45 V where the reference still passes −42.7 dB at 0.28 V and −15.3 dB at 0.84 V, and both are
4.7 to 5.7 dB short at 0.84 V. Neither shows the −81.6 dB gate-off bleed (they reach −107 and −116 dB at
0 V; the bleed may pass around the VCA, which the takes can't tell). The early stage's other colour rank
(the drawing's own option) moves it by 0.2 to 0.4 dB, not enough. By the brief, no third VCA was invented
and `REFERENCE_2026_11_23` keeps `Vca::Early` as `REFERENCE_2026_11_06` has it (question 1).

## The tests

`crates/ms20-lab/tests/reference_2026_11_23.rs`:

| Test | What it pins | Tolerance |
|---|---|---|
| `every_law_is_a_rising_table_of_fractions` | each table in 0 to 1, rising, its marks and interpolation | exact |
| `the_reference_build_reads_its_laws_and_the_drawing_its_letters` | each control's taper on both new builds, the dial at every mark equals the table; the drawn and earlier builds print letters | exact |
| `the_drawing_and_the_earlier_builds_are_unchanged` | every section's netlist of `DRAWING`, `KLM307`, `REFERENCE_2026_11_06` and its REV 2, by SHA-256 against the base commit's (computed at `df5a7d1` from a scratch copy) | exact |
| `the_new_build_changes_three_parts` | R181 39 kΩ, C2 18.7 nF, R69 19.8 kΩ, nothing else | exact |
| `pink_pole_is_the_references` | ngspice: 38.6 Hz, and the drawing's 32.9 Hz | 0.5 % |
| `eg2_attack_ends_where_the_reference_ends_it` | ngspice: attack end at ATTACK 0.02 and 0.1; ATTACK 0's peak | 4.80 to 4.84 V; 0.03 V |
| `level_marks_match` | ngspice: both pots, marks 1 to 10 | 0.35 dB |
| `peak_marks_match` | ngspice: both filters, marks 1 to 8; mark 0's recorded shortfall | 0.05 dB |
| `cutoff_marks_match` | ngspice: LP marks 2, 4, 8; HP 0, 4; REV 2 LP 3, 10 | 1 cent |
| `mg_marks_match` | ngspice: marks 1, 5, 9; mark 10's −1.7 % | 0.3 % (0.2 at 10) |
| `portamento_marks_match` | ngspice: marks 1, 5, 8; mark 10's −18.1 % | 0.5 % |
| `pw_marks_match` | ngspice: marks 1, 5, 7; no pulse at mark 10 | 0.1 point |
| `eg_time_marks_match` | ngspice: EG1 ATTACK and EG2 RELEASE's shares at marks 2 and 7 | 7 % (the law's stated spread) |
| `vco2_pulse_matches_at_two_pitches` | ngspice: as measured at 127 and 1283 Hz | 0.15 point |
| `neither_vca_follows_the_soft_threshold` | ngspice: both VCAs within 0.5 dB from 2.93 V up and over 4 dB short at 0.84 V | as stated |

**A deliberately broken fit fails.** With LEVEL's mark 5 set to 0.16 (fitted 0.14228), `level_marks_match`
failed: "VCO 1 mark 5: 0.9699578339082213 dB" against 0.35 dB; restored, it passed. The digest test also
caught a real change while this was built: PINK's drawn C2 written as `22e-9` instead of the
transcription's `22.0 * N` prints differently in the netlist; it was put back.

## What wasn't done, and why

- **Round 2's knobs**, REV 2's high-pass CUTOFF and both REV 2 PEAKs: later, by the brief. The mechanism
  takes them as a law each.
- **The PEAK limiter ceiling**: a circuit part, not a taper; needs large-signal transients (question 5).
- **EG time scales, PORTAMENTO's and MG FREQ's top marks, the HP PEAK away from CUTOFF 6**: part changes
  outside the owner's decisions (questions 2 to 4).
- **The VCA**: neither fits; no change (question 1).
- **The real-time models, the plug-in, its default sound and presets**: out of scope. D100/D122 (the
  default sound is the clone's calibration): proposed below, not wired.

## Questions for the owner or the lead

1. **The VCA (decision 6).** Neither `Vca::Early` nor `Vca::Klm307` follows the reference's soft threshold
   below about 1.5 V (both 4.7 to 5.7 dB short at 0.84 V and 45 dB at 0.28 V), nor its −81.6 dB bleed. The
   KLM-307 pair is the closer from 1.4 V up. Options: (a) keep `Early` (as now); (b) put `Klm307` on the
   reference build as the closer of the two, the threshold left as a recorded shortfall; (c) a measurement
   inside the clone (its VCA's control voltage) before choosing. Recommendation: (b), with the shortfall
   recorded, since the reference build is the default sound (D122) and it is closer at every level from
   0.84 V up.
2. **EG time scales (decision 1).** The shared law fits each control's shape, but the drawn parts set
   mark 10 at 1.72 (EG1 DELAY), 1.07, 0.96 (EG1 ATTACK, RELEASE), 1.50 (EG2 ATTACK), 0.64 and 0.71 (EG2
   DECAY, RELEASE) times the clone's. Matching them needs a part per control on the reference build, for
   example EG1's C39 6.8 µF to 3.9 µF (0.57), and for EG2, whose three times share C40, the tracks
   (VR33 2 MΩ to about 1.3 MΩ, VR32 and VR31.RELEASE 1 MΩ to about 1.5 and 1.4 MΩ) or their reference
   voltages. Recommendation: approve fitting one part per control on the reference build, as D87 did for
   the filters.
3. **PORTAMENTO's marks 9 and 10** (433 and 474 ms) lie past the drawn track's 388 ms. C6 220 nF to
   270 nF (E12) would put the track's end near 476 ms, but C6 is also the keyboard's hold capacitor.
   Recommendation: accept the shortfall (marks 9 and 10 both at the track's end) unless the owner wants the
   long glide exact; then refit the taper with C6 changed. MG FREQ's mark 10 (−1.7 %) is minor; leave it.
4. **The high-pass PEAK away from CUTOFF 6.** The law fits CUTOFF 6 within 0.02 dB, but at PEAK 7 the
   drawn high-pass peaks 3.6 and 4.4 dB above the clone at CUTOFF 2 and 4 (the low-pass is within 0.44 dB
   everywhere checked). The drawn high-pass's Q rises as its cutoff falls; the clone's doesn't. That is in
   the Korg35 high-pass's core, not the pot. Recommendation: record it, and take PEAK sweeps at CUTOFF 2
   and 4 in round 2 before deciding on a circuit change.
5. **The PEAK limiter ceiling.** Approve a short large-signal check (the takes' 2 V p-p sweeps at PEAK 0
   to 10, CUTOFF 6) against the clone's 6.4 to 10.5 dB compression? It would be the next task's work.
6. **R69's value.** 19.8 kΩ (E192) fits within 0.15 point; 19.6 kΩ (E96) is 0.08 to 0.24 point wide; D89's
   20 kΩ (E24) is 0.26 to 0.51 point narrow. Recommendation: 19.8 kΩ, as built (D87's E24 rule was for
   a value fitted to noisy data; here the fit is within the takes' repeatability).
7. **D91's sustain top.** With R169 kept, EG2 holds 4.93 V against 5.05 V (−2.4 %). R169 3.9 kΩ would
   raise it; option (a)'s 3.6 kΩ was rejected for overshooting. Should the reference build also refit R169
   to the 5.05 V top? Recommendation: yes, as a small follow-up (the threshold then needs a recheck).

## Proposals for the lead

- **`docs/decisions.md`**: one record for the build (its fields above, the evidence directory), and the
  questions above as owner items.
- **D100/D122**: the plug-in's default sound becomes `Build::REFERENCE_2026_11_23` with
  `Trims::REFERENCE_2026_11_23` once the real-time models carry the new tapers and parts; the transcription's
  default stays `DRAWING`.
- **The real-time stage**: the HI models read dial marks through `Control::electrical_with`; with the new
  build they need the laws (a table per knob, linear between marks), R181, C2 and R69.
- **EG2 benches**: a maximum step much over 100 µs can make EG2 skip its attack (seen at 1 ms with ATTACK
  0.1528 and 0.1799 and DECAY 0.35); any long-envelope bench should cap its step.
- **The evidence directory** holds JSON only (about 90 kB); the run cache was deleted.

## Checks, commit, machines and scratch

All in debug on omarchy, at nice 19 under `ionice -c3` with `CARGO_BUILD_JOBS=4` and the task's own
`CARGO_TARGET_DIR`, offline:

- `cargo fmt --all -- --check`: passes.
- `cargo clippy --workspace --all-targets -- -D warnings`: passes (after a full recheck).
- `REQUIRE_NGSPICE=1 cargo test -p ms20-circuit -p ms20-lab --no-fail-fast` (21:54 to 22:06, load 20 to
  55): 197 passed, 4 failed, 1 ignored (the existing slow `factory_adjustments_are_rederived_and_match_stored_trims`).
  Three failures were the existing load guards ("omarchy load must be below 24":
  `native_chain_round_trip_cache_revalidates_tool_log_plot_and_hashes`,
  `cached_patch_gate_rechecks_deck_log_native_vectors_measurements_and_tool`,
  `every_manual_patch_joins_and_converges_for_25_ms_with_the_d28_start`); run alone at load 20.5 at 22:10
  all three passed. The fourth was this task's `neither_vca_follows_the_soft_threshold`, whose assertion
  (both VCAs within 0.7 dB from 2.44 V) contradicted the report's own finding (the early stage is 0.71 dB
  short there); it now asserts the finding (within 0.5 dB from 2.93 V), and
  `REQUIRE_NGSPICE=1 cargo test -p ms20-lab --test reference_2026_11_23` passed 15 of 15 (166 s).
- The real-time crate `ms20` was not changed; it builds and passes clippy with the new `Build` fields, and
  its tests were not run.

Machines: omarchy only (ngspice 47, `~/.local/opt/ngspice-47`, through plugin-kit-spice's slots); the
Mac only edited files and drove ssh. Scratch: the run cache `~/.cache/ms20-ref23-runs`, the outputs
`~/.cache/ms20-ref23-out`, the base-commit copy `~/.cache/ms20-ref23-base`, its target
`~/.cache/ms20-ref23-base-target` and this task's target `~/.cache/ms20-target-ref23-build` were deleted
after the evidence was copied and the checks passed; none is kept.
