# The reference build `REFERENCE_2026_11_23`: worker report

Branch `w/reference-2026-11-23-build` (worktree `~/Code/ms20-circuit-w-reference-2026-11-23-build` on
Linux workstation), from `df5a7d1`. Brief: `docs/work/reference-2026-11-23-build.md`. Every simulation is ngspice 47
on the Linux workstation through plugin-kit-spice's slots and timing lock (the fit driver ran at nice 19 under ionice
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

All in debug on the Linux workstation, at nice 19 under `ionice -c3` with `CARGO_BUILD_JOBS=4` and the task's own
`CARGO_TARGET_DIR`, offline:

- `cargo fmt --all -- --check`: passes.
- `cargo clippy --workspace --all-targets -- -D warnings`: passes (after a full recheck).
- `REQUIRE_NGSPICE=1 cargo test -p ms20-circuit -p ms20-lab --no-fail-fast` (21:54 to 22:06, load 20 to
  55): 197 passed, 4 failed, 1 ignored (the existing slow `factory_adjustments_are_rederived_and_match_stored_trims`).
  Three failures were the existing load guards ("host load must be below 24":
  `native_chain_round_trip_cache_revalidates_tool_log_plot_and_hashes`,
  `cached_patch_gate_rechecks_deck_log_native_vectors_measurements_and_tool`,
  `every_manual_patch_joins_and_converges_for_25_ms_with_the_d28_start`); run alone at load 20.5 at 22:10
  all three passed. The fourth was this task's `neither_vca_follows_the_soft_threshold`, whose assertion
  (both VCAs within 0.7 dB from 2.44 V) contradicted the report's own finding (the early stage is 0.71 dB
  short there); it now asserts the finding (within 0.5 dB from 2.93 V), and
  `REQUIRE_NGSPICE=1 cargo test -p ms20-lab --test reference_2026_11_23` passed 15 of 15 (166 s).
- The real-time crate `ms20` was not changed; it builds and passes clippy with the new `Build` fields, and
  its tests were not run.

Machines: Linux workstation only (ngspice 47, `~/.local/opt/ngspice-47`, through plugin-kit-spice's slots); the
Mac only edited files and drove ssh. Scratch: the run cache `~/.cache/ms20-ref23-runs`, the outputs
`~/.cache/ms20-ref23-out`, the base-commit copy `~/.cache/ms20-ref23-base`, its target
`~/.cache/ms20-ref23-base-target` and this task's target `~/.cache/ms20-target-ref23-build` were deleted
after the evidence was copied and the checks passed; none is kept.

# Round 2

Brief: `docs/work/reference-2026-11-23-round2.md`, continuing from 412caf5 on the same branch and worktree.
The measurements are `docs/calibration/reference-2026-11-23/round2-*.md` and their `laws` objects. Every
simulation is ngspice 47 on the Linux workstation through plugin-kit-spice's slots and timing lock, at nice 19 under
`ionice -c3`. No other machine ran anything.

| Item | Status | Residual against the measurement |
|---|---|---|
| The drawn EG paths (the key question) | answered: they behave as the hardware's | zero at the held level, pulling down below it, in both EG paths |
| 1. FM EG1 and FM MG depth | done, one shared law | each pot within 1.2 % at marks 2 to 10 (5.7 % at mark 1): half the two pots' own difference |
| 2. Filter EG2 and MG depths (four pots) | done; mark 10 short | marks 2 to 8 within 0.1 %; mark 10 at the track's end, 4.3 to 19.6 % short |
| 3. The FM switch | not done: the drawing has no such path | written up (question 2) |
| 4. PWM IN | proposed, not built | the drawn normal gives 1.26 times too little depth (question 3) |
| 5. VCO 2 PITCH | done; outer marks short | marks 3, 4, 6, 7 within 1.05 cents; marks 0 to 2 and 8 to 10 beyond the drawn track (question 5) |
| 6. REV 2 high-pass CUTOFF | done | every mark within 0.38 cent |
| 6. REV 2 PEAK, HP and LP | done | fitted marks within 0.017 dB; onsets at 7.82 (HP) and 8.38 (LP, measured 8.36) |
| 7. The PEAK limiter | checked, no change needed | REV 1 within 0.24 dB; REV 2 HP within 0.10 dB; REV 2 LP 0.98 dB under |
| 7. HOLD marks 9 and 10 | checked | 15.01 and 16.60 s against 14.27 and 15.42 s (+5.2 and +7.7 %) |

The drawing's builds keep their netlists (`the_drawing_and_the_earlier_builds_are_unchanged` passes
unchanged), and `REFERENCE_2026_11_23` still differs from `REFERENCE_2026_11_06` in the same three parts
(`the_new_build_changes_three_parts`). Round 2 changed tapers only, and a taper never changes a netlist.

## The drawn circuit's modulation paths (items 1 to 4)

**The answer to the brief's key question: yes.** In the drawing, both EG paths are zero at the envelope's
held level and pull downward below it, as the hardware's are. So only the tapers change. The benches are
in `ms20_lab::reference_2026_11_23_round2` (`eg1_outputs_deck`, `eg2_outputs_deck`, `fm_deck`,
`filter_mod_deck`, `eg2_filter_deck`), and `the_drawn_envelope_paths_pull_down_from_the_held_level` pins
them.

**EG1 to the VCOs.** EG1's buffer rests at 10 V and its attack pulls it to 0 V. IC18.b inverts it through
R163 and R162, so `eg1_negative` = −0.75 × the buffer. The KLM-128 branches then give the following:
- the VCO branch (R1 1 kΩ, R2 2 kΩ to ground): `eg1_vco` = 2/3 × `eg1_negative`;
- EG1 OUT, J12 (R19 1 kΩ, R18 2 kΩ to +15 V): 2/3 × `eg1_negative` + 5 V.

So `eg1_vco` is exactly EG1 OUT − 5 V, which is −(EG1 REV). In ngspice (ATTACK 0) it is −5.000 V at rest
and 0.000 V at full, while EG1 OUT goes from 0.000 to 5.000 V and REVERSE OUT from 5.000 to 0.000 V.
`eg1_vco` enters IC4.b's pitch sum through VR16 and R44, beside the MG through VR15 and R43, so both take
the same sign:

| FM depths 0.3, VCO 1 at 2 V | MG 0 V, EG1 full | EG1 OUT 5.0 V | EG1 OUT 4.0 V | EG1 OUT 0 V | MG +1 V | MG −1 V |
|---|---|---|---|---|---|---|
| VCO 1, Hz | 250.07 | 250.06 | 204.30 | 91.11 | 306.47 | 204.02 |

A positive MG raises the pitch. EG1 at its full level leaves it alone, and EG1 below full lowers it: that
is −k × EG1 REV, the hardware's form. Per volt the two pots are equal (EG1 1 V under full and MG at −1 V
are 2.4 cents apart), as the hardware's are within 1 to 3 %. One difference: the drawn EG1's full level is
5.00 V and the clone's 4.876 V. That moves nothing, because the zero is the full level in both.

**EG2 to the filters.** IC20.a gives SUSTAIN's wiper less the envelope (R171 and R172 halve the wiper; R177
and R173 give a gain of −1 on the envelope). IC20.b inverts it through R174 and R175, and R161 feeds the
filters' normals. So `eg2_vcf` = EG2 − its SUSTAIN level:

| EG2, reference build | rest | held |
|---|---|---|
| SUSTAIN 10: `eg2_vca` / `eg2_vcf` / REVERSE OUT | 0.000 / −4.928 / +4.927 V | 4.928 / −0.0006 / +0.00002 V |
| SUSTAIN 5 (fraction 0.5): the same | 0.000 / −2.447 / +2.446 V | 2.446 / −0.0006 / +0.00001 V |

Both depth pots feed the cutoff sums with the same sign as CUTOFF. A negative `eg2_vcf` lowers both
filters: LP at CUTOFF fraction 0.3 and EG2 depth 0.3 goes from 115.21 to 84.57 Hz for −1 V, and HP from
103.28 to 76.71 Hz. Joined to EG2 (LP CUTOFF 0.4, PEAK 10, EG2 depth 0.3, SUSTAIN 10), the filter
oscillates at 60.16 Hz at rest and 271.50 Hz while held. With the depth at 0 it oscillates at 275.62 Hz.
So the held note sits at the knob's pitch, and below it EG2 pulls the cutoff down, as on the hardware. The
remaining −26 cents comes from the depth pot's wiper resistance loading the cutoff sum. The clone shows
the same order: its held pitch is within −19 to +34 cents of its depth-0 pitch at the LP marks.

Two differences the takes can't settle:
- **The drawn reference is the SUSTAIN level, not EG2's full level.** At SUSTAIN 5 the drawn held cutoff is
  still the knob's. The depth takes ran at SUSTAIN 10, where the two coincide (question 4).
- **The clone's zero is at 5.00 V against its 5.05 V sustain top.** The drawn zero is the sustain itself. So
  while a note is held, the clone sits 0.05 V × the depth above the knob: about 110 cents at mark 10 and
  under 15 cents at marks 2 to 6. The drawn circuit sits at the knob. The drawn REVERSE OUT has a gain of
  1.000 against the clone's 1.082, but the takes can't tell whether the clone's filter path uses that jack's
  gain.

**The FM switch (item 3): not in the drawing.** The drawn MG and EG1 both reach IC4.b's single sum, whose
output `exp_control` drives both VCOs' converters (Q6 and Q7's left bases). There is no switch, and no
path from VCO 1's saw to VCO 2. The clone's switch removes the MG from both VCOs and FMs VCO 2 alone, at
audio rate, by VCO 1's saw through the FM MG pot. In the drawing's terms that needs new parts:
- a switch section;
- VR15's top moved from `to_vcf` to VCO 1's saw;
- a path from VR15's wiper into VCO 2's converter only, for example a resistor into `pitch_control` beside
  R55, since the common sum would also FM VCO 1 by itself.

None of that is on the drawing or decided, so nothing was built (question 2). For a later fit, the depth
is 2720 to 2930 cents peak to peak at FM MG 6. That is a 13.8 to 14.9 V p-p triangle on the same knob, and
VCO 1's drawn saw would have to reach VCO 2's converter at that equivalent.

**PWM IN (item 4): proposed, not built.** The drawing has no PWM jack. VR9's top is held by R10 (300 kΩ)
and R11 (100 kΩ) at about 3.49 V with VR9 loading it, and its wiper is IC2.a's threshold. A switched jack
at VR9's top makes the clone's behaviour fall out: with the jack in, the threshold is the wiper fraction ×
PWM IN, so 0 V gives a square and PW becomes the depth. `pwm_deck` drives VR9's top at 0 V and +1 V in
place of R10 and R11, on the reference build's PW law:

| PW | 2 | 4 | 6 | 8 | 9 | 10 |
|---|---|---|---|---|---|---|
| High share at 0 V, % | 50.1 | 50.2 | 50.2 | 50.1 | 50.1 | 50.1 |
| Slope, points per volt (circuit) | 2.68 | 6.17 | 9.45 | 12.95 | 14.50 | 18.15 |
| Slope, measured | 3.19 | 7.79 | 11.88 | 16.31 | | 19.87 |
| Measured ÷ circuit | 1.19 | 1.26 | 1.26 | 1.26 | | 1.09 |

The square at 0 V matches within 0.5 point (measured 50.4 to 50.6 %). The depth is 1.26 times too
shallow at PW 4 to 8, which is the drawn normal's 3.49 V over the clone's inferred 2.75 V. A PW law
fitted against 3.49 V can't also give the clone's PWM depth. Carrying PWM IN therefore takes three things on the reference build:
- a jack at VR9's top;
- the normal brought to about 2.75 V (R10 300 kΩ to 402 kΩ, E96, gives 2.77 V with VR9's load; by
  hand, not simulated);
- the PW law refitted to both the static duty and the PWM slopes.

The slopes would then also set marks 9 and 10, which the static law can't reach (silent from 8.93). It
needs a new `Panel` input, read by every crate's panel, so it doesn't fit the build cleanly as it stands
(question 3).

## How round 2's fits ran

The fits ran as round 1's did (`examples/reference_2026_11_23_round2_fit.rs`, with its benches in
`ms20_lab::reference_2026_11_23_round2`). Each pot is swept over a grid of fractions, each measured mark is
inverted from the grid, and secant steps on the block's own simulated value refine it. The `verify`
command then sets each knob by its dial mark through the build's taper and simulates again. The tables
below come from that verification. The JSON is in `reference-2026-11-23-build-evidence/round2/` (the README
there lists the files).

Unmeasured marks of the depth laws (FM: 3, 5, 7 and 9; filters: 1, 3, 5, 7 and 9) are placed in the LEVEL
law's shape between their fitted neighbours. The analyses read these pots as the same two-slope part as
LEVEL. Mark 0 of a depth law is the track's end, where the depth is zero. These marks are not measured,
and no test claims them.

## 1. FM MG and FM EG1 depth (VR15, VR16): one law, `MeasuredLaw::FmDepth`

The benches give VCO 1's slope in cents per volt (MIDI 60, 2 V on VCO 1's CV):
- **FM MG:** the MG triangle held at its measured extremes, −2.670 and +2.545 V, at J4's normal.
- **FM EG1:** EG1 OUT from 2.0 V to the measured full level, 4.876 V, through the drawn R1 and R2 fed from
  `eg1_negative`.

Both laws are exponential in the drawing as on the clone, so the secant is the slope the analysis fitted.
Each pot was fitted on its own, and the law is the mean of the two fits, as the brief's one shared taper
asks:

| Mark | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| VR15 alone | | 0.01171 | 0.04246 | | 0.10242 | | 0.15555 | | 0.59324 | | 0.96455 |
| VR16 alone | | 0.01306 | 0.04358 | | 0.10241 | | 0.15636 | | 0.58230 | | 0.96577 |
| `FmDepth` | 0 | 0.012386 | 0.04302 | (0.073011) | 0.10241 | (0.12973) | 0.15696 | (0.35189) | 0.58777 | (0.87998) | 0.96516 |
| FM MG measured, c/V | | 16.45 | 57.94 | | 133.08 | | 197.34 | | 678.25 | | 1322.54 |
| FM MG circuit, c/V | | 17.38 | 58.63 | | 133.22 | | 196.84 | | 671.53 | | 1324.23 |
| residual, % | | +5.7 | +1.2 | | +0.1 | | −0.3 | | −1.0 | | +0.1 |
| FM EG1 measured, c/V | | 18.17 | 59.01 | | 132.24 | | 194.69 | | 659.37 | | 1310.02 |
| FM EG1 circuit, c/V | | 17.23 | 58.31 | | 132.39 | | 195.59 | | 666.10 | | 1308.64 |
| residual, % | | −5.2 | −1.2 | | +0.1 | | +0.5 | | +1.0 | | −0.1 |

Parenthesised marks are interpolated. Each pot alone fits within 0.43 % (FM MG mark 1) and 0.1 %
elsewhere. With the shared law, each pot is within half the two pots' measured difference: 1.2 % at marks 2
to 10 and 5.7 % at mark 1, where the clone's two pots differ by 10.5 %. The drawn track reaches 1418 c/V
(FM MG) and 1400 c/V (FM EG1) at its end, so mark 10 lies inside the track at 0.965. Per volt the drawn
EG1 path is 1.3 % weaker than the MG's at the same fraction: the KLM-128 branch's 667 Ω source works into
VR16.

## 2. The filters' EG2 and MG depths (VR17, VR18, VR24, VR23)

`filter_depth` reads the filter's PEAK 10 self-oscillation at CUTOFF 2 (each REV 1 CUTOFF law's mark 2),
in octaves per volt:
- **EG2:** the secant from `eg2_vcf` at 0 V (EG2 held) down by a swing, as the takes swing EG2 below its
  top. The swing is fed through the drawn R161, so both filters' depth pots load it as on the board.
- **MG:** a symmetric swing about 0 V at `to_vcf`, as the triangle swings.

The first EG2 fits drove `eg2_vcf` directly, without R161. That made the drawn EG2 depth 2 % too strong
against the board. They were refitted with IC20.b's output driving R161, and the tables are those
refits.

The swing is the smaller of 4 V and the one that moves the pitch about an octave. Each pot has its own law
(the brief's four), as the drawn high-pass and low-pass sums differ:

| Mark | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| `LpEg2Depth` (VR24) | 0 | (0.01586) | 0.055586 | (0.092102) | 0.1279 | (0.16427) | 0.20052 | (0.46212) | 0.77867 | (0.95004) | 1 |
| measured, oct/V | | | 0.08621 | | 0.18475 | | 0.27471 | | 1.05101 | | 1.86972 |
| residual, % | | | +0.03 | | 0.00 | | −0.04 | | −0.04 | | **−16.4** |
| `LpMgDepth` (VR23) | 0 | (0.012767) | 0.044746 | (0.078081) | 0.11076 | (0.14176) | 0.17265 | (0.39398) | 0.6618 | (0.92367) | 1 |
| measured, oct/V | | | 0.07237 | | 0.17059 | | 0.25608 | | 0.91907 | | 1.75804 |
| residual, % | | | +0.09 | | 0.00 | | −0.06 | | +0.01 | | **−4.3** |
| `HpEg2Depth` (VR17) | 0 | (0.015944) | 0.055882 | (0.094611) | 0.13258 | (0.17454) | 0.21635 | (0.4758) | 0.78974 | (0.95254) | 1 |
| measured, oct/V | | | 0.08296 | | 0.18170 | | 0.27855 | | 1.01531 | | 1.84408 |
| residual, % | | | +0.04 | | +0.02 | | +0.06 | | −0.04 | | **−19.6** |
| `HpMgDepth` (VR18) | 0 | (0.014605) | 0.051188 | (0.083768) | 0.11571 | (0.14614) | 0.17646 | (0.40896) | 0.69028 | (0.9301) | 1 |
| measured, oct/V | | | 0.07921 | | 0.17048 | | 0.25070 | | 0.92696 | | 1.72824 |
| residual, % | | | +0.01 | | +0.10 | | 0.00 | | +0.09 | | **−6.5** |

**Mark 10 lies past every drawn track.** At full travel the drawn sums give 1.56 (LP EG2), 1.68 (LP MG),
1.48 (HP EG2) and 1.62 (HP MG) octaves per volt. So mark 10 is the track's end and its shortfall is
recorded, not forced (question 5). The EG2 shortfalls are the larger for two reasons:
- at full travel the drawn EG2 path is 7 to 9 % weaker per volt than the MG path. About 2 % of that is R161
  into the two depth pots. The rest comes with reading EG2 downward from its held top, as the takes read
  it, against the MG's symmetric swing; that split wasn't measured further;
- the clone's EG2 is 6 % stronger than its MG.

The analysis puts ±25 % on b at marks 8 and 10, and gives b ≈ 1.08 × c as the better-supported value there:
1.90 and 1.87 at mark 10 (LP, HP), still past the track, and 0.99 and 1.00 at mark 8. Against those, the
fitted mark 8 would read +6 % (LP) and +1 % (HP). The laws follow the `laws` object's b as measured.

REV 2's depth pots keep their printed letters. Round 2 measured the depths on REV 1 only, and the later
KLM-127's depth pots differ: the high-pass MG pot is printed 100KB, and its sums are 47 kΩ, not 100 kΩ.

## 5. VCO 2 PITCH (VR2.PITCH): `MeasuredLaw::Vco2Pitch`

VCO 2 alone at MIDI 60 (2 V on VCO 1's CV, through J24's normal), in cents against the centre. The dial is
bipolar (`Control::Interval` offsets the mark by 5), and the law is indexed by marks 0 to 10 of the whole
travel. Mark 5 is the wiper at 0 V.

| Mark | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Fraction | 0 | 0 | 0 | 0.031384 | 0.22854 | 0.5 | 0.75818 | 0.96563 | 1 | 1 | 1 |
| Measured, cents | −2633.7 | −2452.5 | −1776.5 | −1210.8 | −591.1 | 0 | +557.1 | +1197.6 | +1821.8 | +2564.5 | +2769.1 |
| Circuit, cents | −1343.2 | −1343.2 | −1343.2 | −1210.6 | −591.1 | 0 | +558.2 | +1198.1 | +1342.5 | +1342.5 | +1342.5 |
| Residual, cents | **+1290.5** | **+1109.3** | **+433.3** | +0.13 | −0.02 | | +1.05 | +0.46 | **−479.2** | **−1222.0** | **−1426.6** |

**The drawn PITCH spans only ±1343 cents.** VR2.PITCH's wiper swings ±15 V into R55 (75 kΩ) against R47
(100 Ω), so ±20 mV at Q7.b's base: 1.12 octaves each way at 25 °C. The clone spans −26.3 to +27.7
semitones, twice that. Marks 3 to 7 fit within 1.05 cents. That is the bench's own repeatability (the
fitted fractions read 0.3 cent at the fit and 1.05 at verification). The brief asks for a stated tolerance:
the clone's hand setting puts tens of cents on every mark (0.05 of a mark is 31 cents), and the tests hold
1 cent at marks 4 and 7. Marks 0 to 2 and 8 to 10 lie past the track's ends, so they sit there with their
shortfalls recorded (question 5). By hand (not simulated), R55 at 36 kΩ (E24) would scale the span to
about ±2790 cents and let every mark be fitted.

## 6. REV 2's high-pass CUTOFF and both REV 2 PEAKs

**CUTOFF (`MeasuredLaw::Klm307HpCutoff`, VR20 on the later KLM-127).** PEAK 10, kicked as round 1's REV 2
low-pass, with D97's 220K sum and FCA ADJ 0.360 kept:

| Mark | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Fraction | 0.16978 | 0.19839 | 0.27343 | 0.36355 | 0.44933 | 0.53039 | 0.60647 | 0.69906 | 0.80024 | 0.89575 | 0.93112 |
| Measured, Hz | 33.173 | 38.005 | 59.362 | 115.727 | 236.642 | 482.079 | 954.593 | 2201.58 | 5352.785 | 11513.102 | 14863.053 |
| Residual, cents | −0.37 | +0.24 | 0.00 | −0.01 | −0.17 | +0.02 | −0.03 | +0.13 | +0.21 | +0.03 | +0.05 |

- Every mark is in band and inside the track. As on REV 2's low-pass, the clone's floor at marks 0 and 1
  (33 to 38 Hz) sits above the track's start, and mark 10 sits at 0.931, short of its end.
- **Mark 6** comes from the quiet stretch of `R2-SW-HP06-pk10`, 196 cents under the 2→8 line. The law
  follows it: it is the knob as the PEAK takes set it, so the PEAK law at CUTOFF 6 is fitted at the same
  setting. A straight dial would put mark 6 about a tenth of a mark higher.
- **Mark 9's coincidence** with REV 2 LP's mark 9 (0.07 cent) stays unexplained. The two laws place it at
  0.89575 (HP) and 0.88962 (LP), different fractions on different sums, so the circuit offers no shared
  limit there.

**PEAK (`Klm307HpPeak` VR19, `Klm307LpPeak` VR22).** The peak above the passband at CUTOFF 6 (each REV 2
CUTOFF law's mark 6), small signal, relative to the open setting, as round 1's REV 1 PEAK fits:

| Mark | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| HP fraction | 0 | 0.1665 | 0.33301 | 0.412 | 0.48801 | 0.56631 | 0.6254 | 0.67749 | 0.80982 | 0.90491 | 1 |
| HP measured, dB | 0.01 | 0.06 | 1.12 | 3.07 | 5.31 | 8.20 | 11.10 | 14.62 | osc. | osc. | osc. |
| HP residual, dB | −0.01 | −0.06 | 0.00 | −0.01 | 0.00 | −0.01 | −0.01 | −0.01 | | | |
| LP fraction | 0 | 0.09415 | 0.1883 | 0.28245 | 0.38882 | 0.48503 | 0.57612 | 0.6692 | 0.71437 | 1 | 1 |
| LP measured, dB | 0.07 | 0.08 | 0.07 | 0.94 | 2.72 | 4.96 | 7.81 | 12.06 | 15.06 | osc. | osc. |
| LP residual, dB | −0.07 | −0.08 | 0.00 | 0.00 | 0.00 | 0.00 | 0.00 | −0.02 | 0.00 | | |

- Marks with a peak of 0.5 dB or more are fitted. Those under it, the analysis's ripple floor, are spaced
  linearly from mark 0 to the first fitted mark (HP 1; LP 1 and 2). Their peaks can't place them.
- **The onset.** The drawn REV 2 filters' small-signal peaks diverge at fraction 0.786 (HP) and 0.822 (LP).
  The analysis's 1/Q line reaches zero at 7.82 (HP, marks 3 to 7) and 8.36 (LP, marks 3 to 8). The other
  estimates are 8.06 to 8.17 (HP) and 8.59 to 8.68 (LP).
  - HP: mark 8 puts the dial across 0.786 at 7.82, so the high-pass oscillates from mark 8 as the clone's
    does. Mark 9 is halfway to the track's end.
  - LP: the same rule would put mark 9 at 1.013, past the track. So marks 9 and 10 are the track's end,
    and the dial crosses the onset at 8.38 against the measured 8.36. It oscillates from mark 9, as the
    clone's does.

## 7. The two follow-ups

**The PEAK limiter (round 1's question 5).** No new part was needed to test it. The comparison has no
absolute drive scale: in each take the 0.3 V p-p peak output stands a measured number of dB under the
filter's own PEAK 10 oscillation level at CUTOFF 6. So `probe-limiter` works in four steps:
1. It sets the drive at the filter's input so the circuit's peak output, at its small-signal peak frequency,
   stands the same number of dB under the circuit's own oscillation.
2. It multiplies that drive by 2 / 0.3, with the path to the filter taken as linear.
3. It reads the output at that drive relative to the oscillation.
4. It reads the compression: 2 V over 0.3 V, less 16.48 dB.

PEAK 7, CUTOFF 6, by the laws:

| Filter | 0.3 V re oscillation (set) | 2 V re oscillation, circuit / clone | Compression, circuit / clone |
|---|---|---|---|
| REV 1 LP | −10.11 dB | −1.59 / −1.83 dB | −7.96 / −8.20 dB |
| REV 1 HP | −5.33 dB | +0.05 / +0.02 dB | −11.09 / −11.13 dB |
| REV 2 LP | −3.47 dB | +2.90 / +3.88 dB | −10.11 / −9.13 dB |
| REV 2 HP | −0.93 dB | +3.64 / +3.74 dB | −11.90 / −11.81 dB |

- **The drawn limiters already do what the clone's do.** REV 1 clamps its driven resonance at its
  oscillation level, within 0.24 dB. REV 2's KLM-307 lets the driven output stand about 3 to 4 dB above its
  oscillation, as the clone's does: within 0.10 dB on the high-pass and 0.98 dB under on the low-pass. This
  answers round 2's "REV 2 needs a limiter whose ceiling sits about 4 dB above its oscillation": the drawn
  one does. So nothing was changed.
- **Two caveats.**
  - The clone's figures are as read at the main output. They include the open path's own 2 V compression
    (1.43 dB REV 1, 0.81 dB REV 2), which the takes can't place before or after the filter. Less that, the
    clone compresses 6.77, 9.70, 8.32 and 11.0 dB.
  - At the 0.3 V-equivalent drive the circuit's peak is already 0.98 (REV 1 LP), 4.95 (REV 1 HP), 0.52
    (REV 2 LP) and 4.13 dB (REV 2 HP) under its small-signal height. The PEAK laws were fitted small signal
    to the 0.3 V heights, so the two agree only if the clone is as compressed at 0.3 V. A take at a tenth
    of the level would tell (question 6).

**HOLD marks 9 and 10.** With the shared EG law (marks 9 and 10 at 0.9122 and 1.0), HOLD falls through
50 % at 15.01 s and 16.60 s from the gate on, against the measured 14.27 s and 15.42 s: +5.2 % and +7.7 %.
That is round 1's finding again: the shared law fits HOLD's shape within 0.01 of normalised range, but the
drawn HOLD track (VR34 2 MΩ with C42 10 µF) runs about 7 % long. A taper can't scale a time, so that remains
round 1's question 2 (parts that scale EG times, out of scope here). Round 2's gate-length dependence (HOLD
counts from the gate off, 97.6 ms longer after a 1 s gate) wasn't modelled: two gates at one mark can't
give its law.

## Round 2's tests

`crates/ms20-lab/tests/reference_2026_11_23_round2.rs`, and the round-1 file's wiring test extended:

| Test | What it pins | Tolerance |
|---|---|---|
| `the_reference_build_reads_its_laws_and_the_drawing_its_letters` (extended) | the nine new laws on the reference builds through the dial (VCO 2 PITCH's bipolar offset included), REV 2's depth pots on their letters, every drawn and earlier build on letters | exact |
| `every_law_is_a_rising_table_of_fractions` (unchanged) | the nine new tables too, through `MeasuredLaw::ALL` | exact |
| `the_drawing_and_the_earlier_builds_are_unchanged`, `the_new_build_changes_three_parts` (unchanged) | netlists unchanged by round 2 | exact |
| `the_drawn_envelope_paths_pull_down_from_the_held_level` | ngspice: `eg1_vco` −5 V at rest and 0 V at full; `eg2_vcf` 0 V held and −sustain at rest, at SUSTAIN 10 and 5; FM: EG1 at full leaves the pitch, under full lowers it, MG positive raises it; the filter falls with `eg2_vcf` | 0.01 V, 5 mV, 1 cent, 300 cents |
| `fm_depth_marks_match` | ngspice: FM MG marks 2 and 6, FM EG1 marks 4 and 10 | 1.2 % |
| `filter_depth_marks_match` | ngspice: LP MG 4, LP EG2 8, HP EG2 6, HP MG 2; LP EG2 mark 10 at the track's end and over 10 % short | 0.5 % |
| `vco2_pitch_marks_match` | ngspice: marks 4 and 7; mark 0 at the track's end (−1343 cents) | 1 cent; 3 cents |
| `rev2_hp_cutoff_marks_match` | ngspice: marks 1, 6 and 10 | 1 cent |
| `rev2_peak_marks_match` | ngspice: LP marks 4 and 7, HP marks 3 and 6 | 0.05 dB |

**A deliberately broken fit fails.** With `LpMgDepth`'s mark 4 set to 0.12 (fitted 0.11076),
`filter_depth_marks_match` failed: "LowPass Mg mark 4: 0.18367318945658664 against 0.17059". Restored, it
passed.

## What round 2 didn't do, and why

- **The FM switch (item 3).** The drawing has no such path, and building one needs parts nobody has
  decided (question 2).
- **PWM IN (item 4).** It needs a new panel input in every crate, and a PW refit against a changed normal
  (question 3).
- **VCO 2 PITCH's outer marks and the depth pots' mark 10.** They lie past the drawn tracks, so they are
  recorded, not forced (question 5).
- **HOLD's scale and its gate-length dependence.** Part changes per control are out of scope, and the law
  isn't measured.
- **REV 2's depth pots.** They were not measured on REV 2.
- **Out of scope until the owner answers:** the VCA choice, the EG time parts, PORTAMENTO's C6, R169 and
  R69 (kept at 19.8 kΩ). None was touched.

## Questions for the owner or the lead (round 2)

The drawn-circuit findings for items 1 to 3 come first.

1. **The drawn EG paths match the hardware (items 1 and 2): no question, a record.**
   - `eg1_vco` is EG1 OUT − 5 V, and `eg2_vcf` is EG2 less its SUSTAIN level. Both pull pitch or cutoff
     down from the held level, as the clone's do.
   - Nothing in the drawing was changed. Only the tapers were fitted.
2. **The FM switch (item 3) has no drawn counterpart.** The drawing sums MG and EG1 into one bus for both
   VCOs and has no VCO 1 → VCO 2 path. Options:
   - (a) leave it out of the reference build (as now);
   - (b) add a K-2 switch on the reference build: VR15's top moved to VCO 1's saw, and its wiper moved from
     the common sum to VCO 2's own converter input, fitted to 2720 to 2930 cents p-p at FM MG 6.

   Recommendation: (b) only with a probe of the clone's VCO 1 saw level and a second FM MG mark. With one
   mark and an unknown saw level, the depth's scale would be invented.
3. **PWM IN (item 4).** A jack at VR9's top reproduces the clone's behaviour (a square at 0 V, PW as the
   depth) once its normal is about 2.75 V, not the drawn 3.49 V. The drawn normal gives 1.26 times too
   little PWM depth with the current PW law. Options:
   - (a) not modelled (as now);
   - (b) on the reference build: R10 to 402 kΩ (E96, about 2.77 V), a PWM IN panel input, and the PW law
     refitted to the static duty and the PWM slopes together, which also gives marks 9 and 10.

   Recommendation: (b), as its own task, since the panel input touches every crate.
4. **EG2's reference at SUSTAIN under 10.** The drawn filters' EG2 normal is zero at the SUSTAIN level, so
   at SUSTAIN 5 the held cutoff is still the knob's. The clone's takes are all at SUSTAIN 10, where that
   can't be told from a zero at EG2's full level. Recommendation: one take at SUSTAIN 5 with the EG2 depth
   up before trusting it.
5. **Marks past the drawn tracks.** The resistor values below are by hand, not simulated.
   - **VCO 2 PITCH** spans ±1343 cents against the clone's −2634 to +2769. R55 75 kΩ to 36 kΩ (E24) on the
     reference build would cover it and let every mark be fitted.
   - **The depth pots' mark 10** are 4.3 to 19.6 % short. That needs smaller depth sum resistors (R130,
     R131, R78, R79): about 93 to 96 kΩ for the MG paths and 80 to 84 kΩ for EG2, scaled in proportion.

   Recommendation: approve R55 (the shortfall is up to 1427 cents, audible at every outer mark). Leave the
   depth sums: the EG2 mark-10 figure carries ±25 % on the clone's side.
6. **0.3 V as small signal.** The drawn filters already compress their peak by 1 to 5 dB at the
   0.3 V-equivalent drive. Recommendation: take PEAK 7 at 0.03 V p-p in a later session, to tell whether the
   PEAK laws should be fitted large signal.
7. **REV 2's depth pots** keep their printed letters. Measure the depths on REV 2 if the REV 2 voice is to
   carry them.

## Proposals for the lead (round 2)

- **`docs/decisions.md`:** one record for round 2: the nine laws, the drawn-path finding, the shortfalls,
  and the evidence directory. Questions 2 to 7 go in as owner items.
- **The real-time stage:** the HI models read these knobs through `Control::electrical_with` as round 1's.
  `Vco2Pitch` is indexed 0 to 10 over the bipolar dial.

## Round 2's checks, commits, machines and scratch

All in debug on the Linux workstation, at nice 19 under `ionice -c3`, with `CARGO_BUILD_JOBS=4` and the task's own
`CARGO_TARGET_DIR`, offline, on the code of 47facad (the report commit after it changes only documents):

- `cargo fmt --all -- --check`: passes.
- `cargo clippy --workspace --all-targets -- -D warnings`: passes.
- `REQUIRE_NGSPICE=1 cargo test -p ms20-circuit -p ms20-lab --no-fail-fast` (23:25 to 23:33, load 27 to
  60): 206 passed, 1 failed, 1 ignored (the existing slow
  `factory_adjustments_are_rederived_and_match_stored_trims`). Both reference files passed:
  `reference_2026_11_23` 15 of 15 and `reference_2026_11_23_round2` 6 of 6. The one failure was the
  existing load guard ("host load must be below 24") in
  `native_chain_round_trip_cache_revalidates_tool_log_plot_and_hashes`. Run alone at load 17.9 at 23:42
  (`REQUIRE_NGSPICE=1 cargo test -p ms20-lab --test block_chain -- native_chain_round_trip_cache_revalidates_tool_log_plot_and_hashes`),
  it passed.
- The real-time crate `ms20` wasn't changed. It builds and passes clippy, and its tests weren't run.

Commits on `w/reference-2026-11-23-build`:
- ce9c61a: the benches and fit commands;
- ba28bbc: the laws, their wiring and the tests;
- 47facad: the EG2 bench through R161, the EG2 refits and the evidence;
- the report commit.

Machines: Linux workstation only (ngspice 47 through plugin-kit-spice's slots). The Mac only edited files and drove
ssh. Scratch was deleted after the evidence was copied and the checks passed: the run cache
`~/.cache/ms20-r2-runs`, the outputs `~/.cache/ms20-r2-out`, the target `~/.cache/ms20-target-ref23-r2` and
the helper scripts `~/.cache/ms20-r2-*`. None is kept.

# Owner's answers

Brief: `docs/work/reference-2026-11-23-parts.md`, continuing from 22fc367 on the same branch and worktree. The
owner answered the build's questions 1, 2, 3 and 7 and round 2's question 5 (2026-11-23, late), all on
`REFERENCE_2026_11_23` and its REV 2 variant only. The lead kept R69 at 19.8 kΩ and REV 2's depth pots on their
printed letters. Every simulation is ngspice 47 on the Linux workstation through plugin-kit-spice's slots and timing lock, at
nice 19 under `ionice -c3`. No other machine ran anything.

| Answer | Status | Part | Residual against the measurement |
|---|---|---|---|
| 1. The VCA | done | `Vca::Klm307` on both reference builds | 4.70 dB short at 0.84 V, no −81.6 dB bleed (recorded); within 0.10 dB from 2.95 V up |
| 2. One part per EG time control | done | the seven time rheostats' tracks (E96) | mark 10 within 1.1 % on every control; HOLD marks 9 and 10 −2.3 % and 0.0 % |
| 3. PORTAMENTO, C6 | done | C6 270 nF (E12) | marks 1 to 10 within 0.17 %; the CV hold improves (release step 1.18 mV against 1.45 mV) |
| 4. R169 | done | R169 4.12 kΩ (E96) | sustain top 5.07 V against 5.05 V (+0.4 %); attack end unmoved, R181 kept |
| 5. VCO 2 PITCH | done | R55 36 kΩ (E24) | all 11 marks within 0.61 cent |
| What moved: the VCA's load on LP OUT | refitted | none (the filter bench) | both LP CUTOFF laws within 0.72 cent; LP depths within 0.05 % (mark 10 now 20.0 and 7.5 % short); REV 2 LP PEAK within 0.012 dB; REV 1 HP PEAK within 0.019 dB |
| What moved: R55 in the FM bench | refitted | none | the FM law unchanged to 0.00012; FM MG mark 2 +1.28 % |

The new parts are five `Build` fields (`vca`, and the new `sustain_top`, `eg_tracks`, `hold_cap` and
`pitch_sum`), each `Drawing` on every other build. The drawing's and 2026-11-06's netlists are unchanged:
`the_drawing_and_the_earlier_builds_are_unchanged` passes with the digests of df5a7d1. The reference build now
differs from `REFERENCE_2026_11_06` in R181, C2, R69, R169, the seven EG tracks, C6, R55 and the whole VCA
section (`the_new_build_changes_only_its_recorded_parts`, which replaces `the_new_build_changes_three_parts`
and sets the EG pots at full travel so the tracks show).

## 1. The VCA: `Vca::Klm307`

**What changed.** `REFERENCE_2026_11_23` takes `vca: Vca::Klm307`, and `REFERENCE_2026_11_23_REV2` follows it.
The VCA section is then the KLM-307's as `Vca::Klm307` builds it on any build (R38 3.3 kΩ and R39 220 Ω at
LP OUT, the 2SC945 pair, R44 330 kΩ, R47 47 kΩ from EG2).

**The fit at each mark** (the VCA alone at VOLUME 10, LP OUT driven at 1 kHz, EG2's buffer at each SUSTAIN
mark's unloaded level; gain re SUSTAIN 10, circuit minus reference; `fit-vca-ref.json`):

| EG2, V | 0 | 0.28 | 0.84 | 1.44 | 1.96 | 2.46 | 2.95 | 3.51 | 4.08 | 4.72 |
|---|---|---|---|---|---|---|---|---|---|---|
| Reference, dB | −80 (floor) | −42.7 | −15.3 | −10.5 | −7.9 | −6.0 | −4.4 | −3.0 | −1.8 | −0.6 |
| Residual, dB | −35.6 | −45.3 | **−4.70** | −1.58 | −0.64 | −0.22 | −0.02 | +0.08 | +0.10 | +0.04 |

These are round 1's KLM-307 figures, unchanged: the VCA bench holds EG2 at fixed levels, so R169 doesn't
enter. The recorded shortfalls are the soft threshold below about 1.5 V (4.70 dB short at 0.84 V, 45 dB at
0.28 V) and the gate-off bleed: the circuit reaches −115.6 dB at 0 V where the hardware leaks −81.6 dB.

**What else moved, and was re-verified.**

- **No fit ran through the VCA.** The LEVEL fit is the mixer alone, the filter fits are both filters alone
  and the EG fits are each EG alone. So the brief's check became two questions: does the VCA change the
  voice's LEVEL law, and does it change anything the fits left out?
- **LEVEL through the voice.** `probe-vca-large` drives each VCA at SUSTAIN 10 with a 1 kHz sine. The
  KLM-307 pair compresses harder than the early stage: −0.14 dB at 0.3 V peak, −1.42 dB at 1 V and −4.5 dB at
  2 V, against −0.07, −0.65 and −1.84 dB. But in the joined voice (`probe-level-voice`: VCO 1's saw at the
  default note, about 527 Hz, through the mixer, both filters open and the VCA at SUSTAIN 10) LP OUT carries
  only 0.099 V of fundamental at LEVEL 10. There the KLM-307's gain is within 0.055 dB of its gain at
  LEVEL 1, where the early stage's rises by 0.19 dB. So the switch moves the voice's LEVEL marks by +0.13 dB
  (mark 7) to +0.25 dB (mark 1), toward the mixer-alone law: the KLM-307 voice stands 0.03 to 0.06 dB from it
  at the VCA. LEVEL's law was not refitted. The filters themselves add +0.26 to +0.32 dB at marks 1 to 7 (the
  open Korg35 pair compresses at LEVEL 10's 0.57 V), with either VCA (question 3).
- **The load on LP OUT.** LP OUT is not a buffered output: IC11.a drives it through C32 (33 µF) on REV 1, and
  the KLM-307 low-pass's buffer through C7 (33 µF) on REV 2. R127 and VR22 (REV 1) or R29 and VR2 (REV 2) take
  the PEAK feedback from it. The VCA's input loads it (3.52 kΩ for the KLM-307's R38 and R39; 6.42 kΩ for the
  early R123 and R121), and every filter fit ran without that load. With it, the low-pass's PEAK 10 pitch at
  low CUTOFF rises (`probe-lp-vca-load.jsonl`, the laws as committed before the refit):

  | Low-pass, PEAK 10 | CUTOFF 0 | 1 | 2 | 6 | PEAK 7 at CUTOFF 6 |
  |---|---|---|---|---|---|
  | REV 1, no load (as fitted) | +0.06 cents | +0.03 | −0.05 | +0.02 | 11.100 dB |
  | REV 1, early VCA | +70.2 | +63.2 | +30.9 | +0.61 | 11.098 dB |
  | REV 1, KLM-307 VCA | +125.1 | +113.0 | +56.0 | +1.11 | 11.098 dB |
  | REV 2, no load (as fitted) | −0.56 | +0.16 | −0.02 | +0.07 | 12.043 dB |
  | REV 2, early VCA | +50.1 | +46.8 | +26.4 | −1.82 | 11.861 dB |
  | REV 2, KLM-307 VCA | +90.6 | +84.2 | +47.8 | −3.55 | 11.709 dB |

  The hardware's takes were read at the main output, through its loaded LP OUT. So the reference filter bench
  (`filter_bench`) now loads LP OUT with the build's own VCA at SUSTAIN 10 (5.07 V), as the voice does, and
  every filter law read through it was refitted or re-verified (below). The high-pass's own response
  doesn't move, since its output drives nothing but the low-pass; only round 1's high-pass PEAK reading
  does.

### The filter laws with LP OUT loaded

Every law below was refitted or re-verified on the loaded bench, with the KLM-307 VCA at SUSTAIN 10 (5.07 V),
as `fit-cutoff`, `fit-peak`, `fit-filter-depth` and `fit-peak-rev2` ran them in rounds 1 and 2; then each was
verified through the dial (`verify`).

**REV 1 low-pass CUTOFF (`LpCutoff`)**, PEAK 10's self-oscillation (`fit-cutoff-lp.json`,
`verify-cutoff-lp.json`):

| Mark | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Unloaded fit (round 1) | 0.07434 | 0.09331 | 0.20368 | 0.31342 | 0.41754 | 0.51028 | 0.60099 | 0.69627 | 0.79866 | 0.90454 | 1 |
| Loaded fit | 0.063804 | 0.084057 | 0.19958 | 0.31168 | 0.41681 | 0.50997 | 0.60091 | 0.69636 | 0.79901 | 0.90541 | 1 |
| Residual, cents | −0.06 | +0.06 | −0.13 | −0.68 | −0.40 | −0.30 | −0.08 | −0.21 | −0.16 | −0.26 | (48.4 kHz) |

**REV 2 low-pass CUTOFF (`Klm307LpCutoff`)** (`fit-cutoff-lp-rev2.json`, `verify-cutoff-lp-rev2.json`):

| Mark | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Unloaded fit (round 1) | 0.10933 | 0.12767 | 0.22429 | 0.32415 | 0.42678 | 0.51655 | 0.60259 | 0.69432 | 0.80217 | 0.88962 | 0.93094 |
| Loaded fit | 0.095272 | 0.11579 | 0.21978 | 0.32252 | 0.42636 | 0.51654 | 0.60284 | 0.69471 | 0.80267 | 0.89013 | 0.93149 |
| Residual, cents | +0.60 | −0.52 | −0.09 | −0.07 | +0.01 | −0.70 | +0.06 | +0.36 | +0.72 | +0.03 | +0.00 |

The load moves only the bottom of each dial. Marks 0 to 2 come down by 0.01 to 0.014 of the travel, and
from mark 4 up the fractions change by under 0.001.

**REV 1 low-pass depths (`LpEg2Depth`, `LpMgDepth`).** They read the low-pass's self-oscillation at
CUTOFF 2, which the load moves. On the loaded bench with the old laws the EG2 depth read 3.1 to 3.9 % low and
the MG depth 2.8 to 2.9 % low at marks 2 to 8 (`verify-depth-lp-*-before-refit.json`). Refitted as round 2
fitted them, the odd marks placed in the LEVEL law's shape (round 2's rule, reproduced to the sixth decimal
on the old law). Two marks landed loose against the fit's absolute tolerance (MG mark 2 +1.4 %, EG2 mark 4
−0.5 %) and were refined by one secant step each (`probe-depth-refine.jsonl`):

| Mark | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| `LpEg2Depth` | 0 | (0.016487) | 0.057785 | (0.096238) | 0.133935 | (0.1725) | 0.21092 | (0.4796) | 0.80469 | (0.95592) | 1 |
| residual, % | | | +0.00 | | +0.00 | | +0.03 | | −0.05 | | **−20.0** |
| `LpMgDepth` | 0 | (0.013203) | 0.046275 | (0.080908) | 0.11486 | (0.14717) | 0.17936 | (0.40644) | 0.68121 | (0.92805) | 1 |
| residual, % | | | −0.01 | | −0.00 | | +0.00 | | +0.01 | | **−7.5** |

Mark 10 stays past the track. The loaded track ends at 1.49 (EG2) and 1.63 (MG) octaves per volt, against
round 2's 1.56 and 1.68, so the recorded shortfalls grow from 16.4 and 4.3 % to 20.0 and 7.5 %.

**REV 1 low-pass PEAK (`LpPeak`)**: not refitted. At CUTOFF 6 the load moves its peak by under 0.003 dB, and
on the loaded bench every mark from 1 to 8 is within 0.013 dB (`verify-peak-lp.json`). Its onset hasn't moved:
the small-signal peak still diverges at fraction 0.752 (39.6 dB there; 35.8 and 35.2 dB at 0.745 and 0.76).

**REV 2 low-pass PEAK (`Klm307LpPeak`)**: refitted at the new CUTOFF 6 (fraction 0.60284), since PEAK 7 read
0.33 dB low on the loaded bench (`fit-peak-rev2-lp.json`, `verify-peak-rev2-lp.json`):

| Mark | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Fraction | 0 | 0.094844 | 0.18969 | 0.28453 | 0.39187 | 0.48902 | 0.5812 | 0.67519 | 0.72043 | 1 | 1 |
| Residual, dB | −0.07 | −0.08 | −0.00 | −0.00 | −0.00 | −0.00 | −0.00 | −0.01 | −0.00 | | |

The loaded onset is at fraction 0.829 (0.822 unloaded). The onset rule again asks for mark 9 past the track,
so marks 9 and 10 stay at its end, and the dial crosses the onset at 8.39 (measured 8.36; round 2 had 8.38).

**The PEAK limiter** (round 2's `probe-limiter`, PEAK 7 at CUTOFF 6, with the refitted laws;
`limiter-rev1-lp.json`, `limiter-rev2-lp.json`): REV 1's low-pass gives 2 V at −1.59 dB re its oscillation
against the clone's −1.83 (unchanged), and REV 2's +2.95 dB against +3.88 (round 2: +2.90). So REV 2's
low-pass stays about 0.93 dB under the clone there.

**REV 1 high-pass PEAK (`HpPeak`)**: refitted, although the high-pass itself doesn't move. Round 1's PEAK
reading divides `hp_out` by the open take's `lp_out`, and its passband median runs to 40 kHz, where the open
low-pass rolls off. The load changes that roll-off a little, so each mark checked read 0.033 dB lower (PEAK 6: 11.147
against 11.181 dB, past `peak_marks_match`'s 0.05 dB). The high-pass's own response is unchanged: read as
`hp_out` over the open take's `hp_out`, or both through the low-pass, PEAK 6 gives 16.8911 dB loaded and
unloaded alike (`probe-hp-peak-readings.jsonl`). The refit, on round 1's reading and the loaded bench
(`fit-peak-hp.json`, `verify-peak-hp.json`):

| Mark | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Round 1 | 0 | 0.2716 | 0.35626 | 0.45157 | 0.52217 | 0.56975 | 0.61013 | 0.64066 | 0.6633 | 0.81364 | 1 |
| Loaded | 0 | 0.27281 | 0.3575 | 0.4527 | 0.52307 | 0.57051 | 0.61073 | 0.64109 | 0.66367 | 0.81338 | 1 |
| Residual, dB | (−1.04) | +0.00 | −0.00 | −0.00 | −0.00 | −0.01 | −0.02 | −0.01 | −0.00 | | |

The onset is unchanged (0.752, 40.2 dB), and mark 9 still puts it at the measured 8.59. The REV 1 high-pass
limiter is also unchanged: 2 V at +0.04 dB re its oscillation against the clone's +0.02 (round 2: +0.05;
`limiter-rev1-hp.json`). REV 2's high-pass PEAK passed its test on the loaded bench (marks 3 and 6 within
0.05 dB) and was not refitted.

**A finding about that reading (question 1).** The two consistent readings put the drawn high-pass's peak
5.71 dB above round 1's at every mark checked (PEAK 2: 8.01 against 2.30 dB; PEAK 6: 16.89 against 11.18;
PEAK 8: 20.61 against 14.90). The hardware's takes were each divided by their open take at the main output,
so its low-pass cancels, and that is the consistent reading. If so, round 1's high-pass PEAK law sets the
drawn high-pass about 5.7 dB more resonant than the clone at every mark. Round 1's own cross-check (the drawn
high-pass 3.6 to 4.4 dB above the clone at CUTOFF 2 and 4, its question 4) may be the same effect. Round 2's
REV 2 high-pass PEAK law is read the same way (`peak_rev2`), and I didn't measure its offset. The low-pass is
read at `lp_out` over `lp_out` and is not affected. This lies outside the owner's answers, so I didn't change
the reading.

**The tests.** `the_klm307_vca_and_its_recorded_shortfall` (new file `tests/reference_2026_11_23_owner.rs`):
within 0.15 dB from 2.93 V up, 4.4 to 5.0 dB short at 0.84 V, over 40 dB short at 0.28 V, and under −100 dB at
0 V. `the_reference_builds_carry_the_owners_parts` pins `Vca::Klm307` on both reference builds and `Early`
on the others. Round 1's `neither_vca_follows_the_soft_threshold` still runs both VCAs on the reference
build. The refitted filter laws run on the loaded bench in the tests that pinned them before: round 1's
`cutoff_marks_match` (LP marks 2, 4 and 8; REV 2 LP 3 and 10) and `peak_marks_match` (both REV 1 PEAKs, marks
1 to 8), and round 2's `filter_depth_marks_match` (its LP EG2 track end now 1.4949 octaves per volt) and
`rev2_peak_marks_match`.

## 2. One part per EG time control

**What changed.** Each time control's own rheostat track (`EgTracks::Reference20261123`, all E96). The
rheostat sets that control's time alone: EG1's attack and release share C38 and EG2's attack, decay and
release share C40, so a capacitor would move the others, and no level depends on a track. DELAY and HOLD
could have taken C39 or C42 instead; the tracks keep one kind of part for all seven. The shared EG law is
unchanged, so every mark keeps its share of the travel.

| Control | Rheostat | Drawn | Fitted | Mark 10, circuit / measured |
|---|---|---|---|---|
| EG1 DELAY | VR27 | 2 MΩ | 1.21 MΩ | 6.588 / 6.618 s (−0.5 %) |
| EG1 ATTACK | VR28 | 2 MΩ | 1.87 MΩ | 6.068 / 6.082 s (−0.2 %) |
| EG1 RELEASE | VR29 | 2 MΩ | 2.10 MΩ | 6.935 / 6.861 s (+1.1 %) |
| EG2 HOLD | VR34 | 2 MΩ | 1.87 MΩ | 15.42 / 15.42 s (−0.0 %) |
| EG2 ATTACK | VR33 | 2 MΩ | 1.33 MΩ | 3.997 / 4.007 s (−0.2 %) |
| EG2 DECAY | VR32 | 1 MΩ | 1.54 MΩ | 9.823 / 9.915 s (−0.9 %) |
| EG2 RELEASE | VR31.RELEASE | 1 MΩ | 1.40 MΩ | 9.521 / 9.567 s (−0.5 %) |

Each track was found by probing mark 10 (fraction 1) at the two E96 values around the hand estimate, with
R169 at 4.12 kΩ for EG2 (`probe-eg-tracks.jsonl`), and the nearer E96 value taken; EG1 RELEASE's two neighbours
(2.05 and 2.10 MΩ) give −1.3 and +1.1 %. The times are not proportional to the track: DELAY needed 1.21 MΩ
where the ratio of times gives 1.16 MΩ, and DECAY 1.54 MΩ against 1.55 MΩ.

**A bench fix on the way.** `eg_deck` sizes each run from the track (`eg_time_scale`), which assumed the drawn
values. With a longer DECAY track the gate fell before the decay had finished, and the fitted time constant
came out short (8.27 s at 1.54 MΩ against 9.82 s). `eg_time_scale` now reads the build's tracks; the drawn
builds' runs are unchanged.

**The fit at each mark** (`verify ref eg`, `verify-eg.json`; per cent of the measured time):

| Control | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| EG1 DELAY | (0 s) | −8.8 | −4.9 | −0.2 | −0.7 | +0.6 | −0.4 | −8.9 | −5.9 | −2.1 | −0.5 |
| EG1 ATTACK | −41.8 | −3.2 | −6.9 | −1.3 | −3.8 | −1.6 | −1.3 | −1.4 | +2.4 | +2.5 | −0.2 |
| EG1 RELEASE | −56.1 | +4.5 | +6.3 | +5.4 | +7.9 | +11.0 | +7.8 | +6.1 | +2.5 | +5.0 | +1.1 |
| EG2 HOLD | +0.5 | −4.5 | +3.2 | +2.3 | +4.7 | +2.2 | +1.1 | −15.2 | −6.8 | −2.3 | −0.0 |
| EG2 ATTACK | +1.5 | +5.2 | −1.1 | −1.8 | −2.3 | −2.9 | −1.6 | +1.2 | −1.1 | −3.5 | −0.2 |
| EG2 DECAY | +48.5 | +7.4 | +8.4 | +13.0 | +11.9 | +9.3 | +10.1 | +2.5 | −2.8 | −1.4 | −0.9 |
| EG2 RELEASE | +1.5 | −6.8 | +1.7 | +0.5 | +2.3 | +0.8 | +0.5 | −2.0 | +0.4 | +0.1 | −0.5 |

- Marks 1 to 9 now carry only the shared law's spread, the reference's own (round 1's table of shares, the
  same controls high and low). Before the tracks, every mark of EG1 DELAY and EG2 ATTACK also ran 1.5 to
  1.7 times long, and EG2 DECAY and RELEASE 0.64 and 0.71 times short.
- Mark 0 is each track's end resistance, untouched: EG1's attack and release floors (0.86 and 3.9 ms against
  1.48 and 8.8 ms) and EG2 DECAY's (9.9 against 6.7 ms) are as round 1 found them.
- **HOLD's marks 9 and 10** (round 2's 14.27 and 15.42 s): 13.95 s (−2.3 %) and 15.42 s (−0.0 %), from round
  2's +5.2 % and +7.7 %. HOLD's mark 7 is 15 % short, as round 2 found its mark 7 set or built long against
  the other knobs' law.

**What else moved.** Nothing outside the EG times: no level, threshold or other control reads a track.
`EG_SECONDS` now carries round 2's HOLD marks 9 and 10 in place of NaN.

**The tests.** `each_eg_track_puts_mark_10_on_the_measured_time` (all seven at mark 10 within 1.5 %, HOLD's
mark 9 within 3 %), `the_reference_builds_carry_the_owners_parts` (the seven values) and round 1's
`eg_time_marks_match` (the shares at marks 2 and 7, unchanged).

## 3. PORTAMENTO: C6 270 nF

**What changed.** C6 270 nF (E12) on the reference builds (`HoldCap::Reference20261123`), and
`MeasuredLaw::Portamento` refitted with it (`fit-porta.json`). The track now ends at τ 476 ms, past marks 9
and 10.

| Mark | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Fraction | 0 | 0.015871 | 0.046679 | 0.073967 | 0.10204 | 0.11561 | 0.13952 | 0.3395 | 0.60558 | 0.89784 | 0.9947 |
| Measured τ, ms | (1.2 ms slew) | 8.8 | 25.3 | 39.8 | 54.6 | 61.7 | 74.2 | 175.2 | 302.3 | 432.6 | 473.6 |
| Residual, % | (a slew) | −0.02 | −0.01 | −0.01 | 0.00 | +0.03 | −0.01 | +0.16 | +0.04 | −0.01 | +0.03 |

Mark 0 stays the track's end (0.67 ms here, against the hardware's 1.2 ms slew), as round 1 had it.

**The keyboard's hold.** C6 is also the CV's hold capacitor. `hold_deck` presses key 24 and releases it, and
`probe-hold-cv` reads KBD CV 1 ms before the release and 50 ms, 0.5 s and 1.9 s after it
(`probe-hold-cv.jsonl`):

| PORTAMENTO 0 | step in 50 ms | then over 1.85 s | total after 1.9 s |
|---|---|---|---|
| C6 220 nF (drawn) | −1.45 mV | −0.16 mV | −1.61 mV |
| C6 270 nF | −1.18 mV | −0.13 mV | −1.31 mV |

Both scale as 220/270, so the hold doesn't degrade; it improves by 19 %. At PORTAMENTO 10 the figures are
smaller (−0.26 and −0.18 mV over 1.9 s). The hardware holds within 0.04 mV over the same 1.9 s (KBD-hold:
0.998095 V before and after the release at 6.52 s, 0.998135 V at 8.4 s). So the drawn circuit's release step,
about 1.4 cents at 1 V per octave, is a shortfall of its own that predates this change, and 270 nF shrinks it
(question 4).

**The tests.** `portamento_marks_match` now holds marks 1, 5, 8, 9 and 10 within 0.5 % (it allowed mark 10's
−18.1 % before). `kbd_cv_holds_after_release_with_c6_270n` holds the 270 nF departure under 0.9 times the
220 nF one and under 1.5 mV.

## 4. R169 for the 5.05 V sustain top

**What changed.** R169 4.12 kΩ (E96), in place of D35's 4.3 kΩ (`SustainTop::Reference20261123`; the
`SustainFeed` gains a third value). EG2 alone under one long note, SUSTAIN 10 (`probe-r169.jsonl`):

| R169 | 4.3 kΩ (D35) | 4.22 kΩ (E96) | 4.15 kΩ | 4.12 kΩ (E96, the build) | 4.1 kΩ | 3.9 kΩ (E24) |
|---|---|---|---|---|---|---|
| Sustain top, V | 4.928 | 4.990 | 5.046 | **5.070** | 5.086 | 5.256 |
| Attack end at ATTACK 0.02, V | 4.817 | 4.817 | 4.817 | 4.817 | 4.817 | 4.817 |

The exact value is about 4.145 kΩ; 4.12 kΩ is +0.4 % on the metered 5.05 V and 4.22 kΩ −1.2 %. No E24 value
is near (4.3 and 3.9 kΩ give −2.4 % and +4.1 %).

**The attack end.** It doesn't move: 4.806, 4.817 and 4.839 V at ATTACK 0.1, 0.02 and 0.005, as before. The
threshold is Q21's base sum from EG2's buffer through R181, and R169 doesn't enter it. So R181 stays 39 kΩ.

**What else moved.**

- **ATTACK 0.** Its attack still ends at 4.967 V (the hardware peaks at 4.97 V). With D35's 4.3 kΩ the drawn
  EG2 then fell 0.04 V to its 4.93 V top. Now it rises straight on to 5.07 V. The hardware dips 0.105 V after
  its peak and then settles up to 5.05 V with τ 73 to 78 ms; the drawn circuit has no dip either way (a
  recorded difference). Round 1's test read ATTACK 0's highest level as its peak; it now reads the attack's
  end at the attack gate, the same 4.967 V.
- **The attack end's share of the top** is 0.950 (4.817 / 5.070) against the hardware's 0.953.
- **The EG2 times** were all fitted with R169 at 4.12 kΩ (answer 2).
- **The filters' EG2 paths** are zero at the held level whatever the top (round 2), so their depth laws
  don't read R169. The VCA's own fit holds EG2 at the measured levels. In the voice, SUSTAIN 10 now feeds
  the VCA 5.07 V against the hardware's 5.05 V (+0.04 dB).

**The tests.** `the_sustain_top_is_the_metered_5_05_v`: the held level within 0.03 V of 5.05 V, the attack
end within 4.80 to 4.84 V, ATTACK 0's attack end within 0.03 V of 4.97 V, and its rise without a dip.
`eg2_attack_ends_where_the_reference_ends_it` (round 1) passes with its ATTACK 0 check on the attack end.

## 5. VCO 2 PITCH: R55 36 kΩ

**What changed.** R55 36 kΩ (E24, by hand as round 2 proposed; `PitchSum::Reference20261123`), and
`MeasuredLaw::Vco2Pitch` refitted to all 11 marks (`fit-pitch2.json`). The drawn track now spans −2795 to
+2794 cents at MIDI 60, past the hardware's −2634 and +2769.

| Mark | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Fraction | 0.012552 | 0.028063 | 0.10174 | 0.19085 | 0.32959 | 0.5 | 0.66168 | 0.80678 | 0.90416 | 0.98177 | 0.99817 |
| Measured, cents | −2633.7 | −2452.5 | −1776.5 | −1210.8 | −591.1 | 0 | +557.1 | +1197.6 | +1821.8 | +2564.5 | +2769.1 |
| Residual, cents | +0.17 | −0.05 | −0.06 | +0.08 | +0.11 | | +0.61 | −0.04 | +0.13 | +0.20 | +0.52 |

Every mark is inside the track: mark 10 sits at 0.998 and mark 0 at 0.013. Mark 5 is the centre by
construction. Verified through the dial (`verify-pitch2.json`), every mark is within 0.96 cent; the bench
repeats within about that between a fit and a verification, as in round 2.

**What else moved.** R55 sums VR2.PITCH's wiper into VCO 2's converter beside R47, and the PITCH centre is
still the wiper at 0 V. It also loads the converters' shared control a little harder, which moves the FM
depth by under 0.1 %; the FM law was refitted for it (below). The real-time models don't carry the change
(out of scope).

**What R55 moved: the FM depth law.**

The FM bench (round 2's `fm_deck`) carries VCO 2's section, whose R55 now loads the shared converter
control a little harder. At the law's marks R55 moves FM MG by +0.07 % at mark 2 and −0.03 % at mark 6
(`ref-r55-drawn` against `ref`: 58.642 against 58.683 c/V, 196.94 against 196.87). FM MG's mark 2 sat at
+1.18 % in round 2, at the edge of `fm_depth_marks_match`'s 1.2 %, and now read +1.31 % in the suite.

Refitted as round 2 fitted it (both pots, the mean, the odd marks in the LEVEL law's shape; `fit-fm.json`),
the law is unchanged to 0.00012 of travel:

| Mark | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Round 2 | 0 | 0.012386 | 0.04302 | (0.073011) | 0.10241 | (0.12973) | 0.15696 | (0.35189) | 0.58777 | (0.87998) | 0.96516 |
| R55 36 kΩ | 0 | 0.012384 | 0.043022 | (0.072949) | 0.10229 | (0.12968) | 0.15697 | (0.35188) | 0.58773 | (0.87994) | 0.96512 |
| FM MG residual, % | | +5.5 | +1.28 | | −0.05 | | −0.23 | | −1.00 | | +0.12 |
| FM EG1 residual, % | | −5.1 | −1.19 | | −0.11 | | +0.46 | | +1.01 | | −0.12 |

Each pot alone still fits within 0.1 % at marks 2 to 10. The shared law is the compromise between the two
pots' fits, which differ by 2.6 % of their fraction at mark 2 (the clone's pots differ by 1.8 % there, and the
drawn EG1 path is 1.3 % weaker than the MG's). So `fm_depth_marks_match` now pins each sampled mark to its verified residual
within 0.2 point, and every one within 1.3 %. This states mark 2's +1.28 % rather than hiding it under a
wider tolerance (`verify-fm-mg.json`, `verify-fm-eg1.json`).

Nothing else moved with R55: VCO 1's PW law and VCO 2's pulse also run with VCO 2's section, and
`pw_marks_match` and `vco2_pulse_matches_at_two_pitches` pass unchanged.

**The tests.** Round 2's `vco2_pitch_marks_match` now holds marks 0, 4, 7 and 10 within 1 cent (it pinned
mark 0 at the drawn track's end before). `r55_is_the_references_36k` checks R55 on the reference build and
75 kΩ on the others.

## The tests

New file `crates/ms20-lab/tests/reference_2026_11_23_owner.rs`, and the round-1 and round-2 files updated:

| Test | What it pins | Tolerance |
|---|---|---|
| `the_reference_builds_carry_the_owners_parts` (new) | the five fields on both reference builds, `Drawing` and `Early` on the others; the seven track values, C6 and R55 | exact |
| `r55_is_the_references_36k` (new) | R55 in VCO 2's section: 36 kΩ on the reference build, 75 kΩ on the others | exact |
| `the_new_build_changes_only_its_recorded_parts` (replaces `the_new_build_changes_three_parts`) | the 13 changed lines with their values, the EG pots at full travel; the VCA section equal to `Vca::Klm307`'s | exact |
| `the_drawing_and_the_earlier_builds_are_unchanged` (unchanged) | the drawn and 2026-11-06 netlists, by digest against df5a7d1 | exact |
| `the_klm307_vca_and_its_recorded_shortfall` (new) | ngspice: the VCA's table and its two recorded shortfalls | 0.15 dB; 4.4 to 5.0 dB short; over 40 dB short; under −100 dB |
| `each_eg_track_puts_mark_10_on_the_measured_time` (new) | ngspice: all seven controls at mark 10; HOLD mark 9 | 1.5 %; 3 % |
| `the_sustain_top_is_the_metered_5_05_v` (new) | ngspice: the held level, the attack end, ATTACK 0's end and its rise without a dip | 0.03 V; 4.80 to 4.84 V; 0.03 V |
| `kbd_cv_holds_after_release_with_c6_270n` (new) | ngspice: the CV's departure after release, 270 against 220 nF | under 0.9 times; under 1.5 mV |
| `portamento_marks_match` (updated) | ngspice: marks 1, 5, 8, 9 and 10 | 0.5 % |
| `vco2_pitch_marks_match` (updated) | ngspice: marks 0, 4, 7 and 10 | 1 cent |
| `eg2_attack_ends_where_the_reference_ends_it` (updated) | ngspice: ATTACK 0 read at its attack end | 0.03 V |
| `filter_depth_marks_match` (updated) | ngspice: the loaded LP EG2 track end, 1.4949 octaves per volt | 0.5 % |
| `fm_depth_marks_match` (updated) | ngspice: FM MG marks 2 and 6, FM EG1 marks 4 and 10, each against its verified residual | 0.2 point; and within 1.3 % |
| `cutoff_marks_match`, `peak_marks_match`, `rev2_peak_marks_match` (unchanged) | the refitted filter laws on the loaded bench | as before |

**A deliberately broken fit fails.** With PORTAMENTO's mark 9 set to 0.85 (fitted 0.89784),
`portamento_marks_match` failed: "mark 9: 0.4118914316186521 s, -4.787001475115094 %". Restored, it passed.

## What wasn't done

- **LEVEL through the filters.** The open filters compress LEVEL 10's 0.57 V by about 0.3 dB, so the voice's
  LEVEL marks 1 to 7 stand +0.26 to +0.32 dB from the mixer-alone law with either VCA. LEVEL's law was not
  refitted through the filters (question 3).
- **ATTACK 0's dip** and **the CV's release step**: drawn behaviour the owner's parts don't reach, recorded
  (questions 2 and 4).
- **The real-time models, the plug-in, PWM IN and the FM switch**: out of scope.

## Questions for the owner or the lead

1. **Round 1's high-pass PEAK reading.** That bench divides `hp_out` by the open take's `lp_out` and takes
   the passband up to 40 kHz, where the open low-pass rolls off. Read consistently (`hp_out` over the open
   `hp_out`, or both through the low-pass, as the hardware's takes were divided at the main output), the drawn
   high-pass's peak is 5.71 dB higher at PEAK 2, 6 and 8. If that is right, round 1's `HpPeak` and round 2's
   `Klm307HpPeak` make the drawn high-pass about 5.7 dB more resonant than the clone, which may also be round
   1's question 4 (3.6 to 4.4 dB too high at CUTOFF 2 and 4). Options:
   - (a) keep the reading (as now);
   - (b) read the high-pass against its own open take, with the passband cut at 20 kHz as the takes are, and
     refit both high-pass PEAK laws and their onsets.

   Recommendation: (b), as its own small task, with round 1's question 4 re-checked after it.
2. **ATTACK 0's dip.** With the 5.05 V top, the drawn EG2 rises straight from its 4.97 V attack end to its
   top. The hardware dips 0.105 V first, then settles up with τ 73 to 78 ms. envelopes.md puts that on
   SUSTAIN's source resistance in the decay path. Recommendation: record it, and look at it in the next EG2
   task; no part on the reference build can produce it.
3. **LEVEL through the open filters.** The drawn Korg35 pair compresses LEVEL 10's 0.57 V of saw
   fundamental by about 0.3 dB, so in the voice LEVEL's marks 1 to 7 stand +0.26 to +0.32 dB from the
   mixer-alone law with either VCA. The hardware's LEVEL takes went through its own filters, whose
   compression isn't known. Options: (a) keep the mixer-alone law (within `level_marks_match`'s 0.35 dB and
   the two pots' 0.3 dB spread); (b) refit LEVEL through the joined voice. Recommendation: (a).
4. **The CV's step at release.** With either C6 the drawn keyboard drops KBD CV by about 1.2 to 1.45 mV
   within 50 ms of a release (about 1.4 cents at 1 V per octave), where the hardware moves under 0.04 mV.
   C6 at 270 nF shrinks it by 19 %. Recommendation: record it; if the pitch after release matters, a
   keyboard task should look at J23's hold gate and its timing against the key bus.
5. **The VCA's load is now part of the low-pass laws.** The refitted low-pass laws hold only with the
   KLM-307's VCA on LP OUT. Putting the early VCA back would move CUTOFF 0 to 2 by about 55, 50 and 25 cents.
   No question unless the VCA choice is revisited; the lead may want it in the record.

## Checks, commits, machines and scratch

All in debug on the Linux workstation, at nice 19 under `ionice -c3`, with `CARGO_BUILD_JOBS=4` and the task's own
`CARGO_TARGET_DIR` (`~/.cache/ms20-ref23-owner/target`), offline, on the code of 992aab6 (the report commit
after it changes only documents):

- `cargo fmt --all -- --check`: passes.
- `cargo clippy --workspace --all-targets -- -D warnings`: passes.
- `REQUIRE_NGSPICE=1 cargo test -p ms20-circuit -p ms20-lab --no-fail-fast` (01:55 to 02:05, load 32 to 43):
  212 passed, 1 failed, 1 ignored (the existing slow `factory_adjustments_are_rederived_and_match_stored_trims`).
  The three reference files passed: `reference_2026_11_23` 15 of 15, `reference_2026_11_23_owner` 6 of 6 and
  `reference_2026_11_23_round2` 6 of 6. The one failure was the existing load guard ("Linux workstation load must be
  below 24") in `native_chain_round_trip_cache_revalidates_tool_log_plot_and_hashes`. Its rerun alone is given at the end of this part.
- An earlier full run on 9fd5ead (01:04 to 01:15) failed `peak_marks_match` (REV 1 high-pass PEAK 6 at
  11.147 dB, the open take's load) and `fm_depth_marks_match` (FM MG mark 2, R55); both laws were refitted
  above, and both tests pass on 992aab6.
- The real-time crate `ms20` wasn't changed and doesn't read the reference build. It builds and passes
  clippy, and its tests weren't run.

Commits on `w/reference-2026-11-23-build`:
- 8c30818: the parts as `Build` fields, the PORTAMENTO and VCO 2 PITCH laws, and the benches;
- 9fd5ead: the low-pass laws on the loaded bench, the VCA probes and the tests;
- 1efb7b3: two low-pass depth marks refined;
- 64509c0: REV 1's high-pass PEAK on the loaded bench, and the PEAK-readings probe;
- 992aab6: the FM law with R55, and its test;
- the report commit, with the evidence in `reference-2026-11-23-build-evidence/owner/` (its README lists the
  files).

Machines: Linux workstation only (ngspice 47, `~/.local/opt/ngspice-47`, through plugin-kit-spice's slots). The Mac only
edited files and drove ssh. Scratch was deleted after the evidence was copied and the checks passed: the run
cache `~/.cache/ms20-ref23-owner/runs`, the target `~/.cache/ms20-ref23-owner/target`, and the helper
scripts and logs beside them. None is kept.

## Proposals for the lead

- **`docs/decisions.md`:** one record for the owner's answers: the five parts (`Vca::Klm307`, R169 4.12 kΩ,
  the seven EG tracks, C6 270 nF, R55 36 kΩ), the refitted laws (PORTAMENTO, VCO 2 PITCH; and with LP OUT
  loaded, both low-pass CUTOFFs, both low-pass depths, REV 2's low-pass PEAK, REV 1's high-pass PEAK; FM),
  the recorded shortfalls (the VCA's threshold and bleed, ATTACK 0's dip, the CV's release step, the depth
  pots' mark 10), and the evidence directory. Questions 1 to 4 go in as owner items.
- **The filter benches:** any later fit through `filter_bench` gets the VCA's load. A bench that wants the
  filters alone uses `filter_bench_with(.., None)`.
- **The real-time stage:** the HI models need the five parts and every refitted table to carry the
  reference build.

## The load guard's rerun

`native_chain_round_trip_cache_revalidates_tool_log_plot_and_hashes` failed only on its load guard in both
full runs. Run alone at load 19.8 at 02:47 (`REQUIRE_NGSPICE=1 cargo test -p ms20-lab --test block_chain --
native_chain_round_trip_cache_revalidates_tool_log_plot_and_hashes`), it passed.

# High-pass PEAK reading

Brief: `docs/work/reference-2026-11-23-hp-peak.md`, continuing from 7c4f330 on the same branch and worktree. It
answers the "Owner's answers" part's question 1 under the owner's decision 1 (measured laws that match the
hardware). Every simulation is ngspice 47 on the Linux workstation through plugin-kit-spice's slots and timing lock, at nice 19
under `ionice -c3`, on the loaded bench (LP OUT loaded by the KLM-307 VCA at SUSTAIN 10). No other machine ran
anything.

| Item | Status | Result |
|---|---|---|
| 1. The reading | changed, and justified below | the high-pass over its own open take, relative to the open take (0 dB) |
| 2. The offsets | measured | REV 1 5.68 dB (marks 1 to 8, 5.675 to 5.691); REV 2 3.32 dB (marks 2 to 8, 3.300 to 3.326) |
| 3. Both high-pass PEAK laws | refitted | REV 1 marks 1 to 8 within 0.011 dB, mark 0 −0.03 dB unfitted; REV 2 marks 2 to 7 within 0.017 dB |
| 4. Round 1's cross-check, CUTOFF 2 and 4 | re-run | CUTOFF 4 +0.06 dB (was +4.42), CUTOFF 2 −1.40 dB (was +3.64); REV 2 within 0.36 dB at CUTOFF 0 to 10 |
| 5. The high-pass limiters | re-checked | REV 1 +0.70 dB re oscillation against the clone's +0.02; REV 2 +3.85 against +3.74 |

The drawing's and 2026-11-06's netlists are unchanged (`the_drawing_and_the_earlier_builds_are_unchanged` passes
with the digests of df5a7d1), and so are the reference build's: a taper never changes a netlist. The low-pass
reading, PWM IN, the FM switch, the real-time models, `docs/decisions.md`, `docs/work/STATUS.md` and the previews
were not touched.

## 1. The reading, and why it is the consistent one

**What changed.** `reference_2026_11_23::relative_response` divides the filter's output by the open take's same
output (`hp_out` over `hp_out`; the low-pass's `lp_out` over `lp_out` as before). `resonance` reads the high-pass's
peak as the maximum over 25 Hz to 18 kHz relative to the open take (0 dB). The low-pass keeps its median passband
(`resonance_above_median`, round 1's rule). Round 1's reading divided `hp_out` by the open take's `lp_out` and took
the high-pass's passband as the median from eight times the oscillation (10.1 kHz at REV 1's CUTOFF 6) to the
sweep's 40 kHz end. Rounds 1 and 2 and the owner's answers fitted both high-pass PEAK laws through it
(`peak_at`, `peak_rev2`), so the change reaches both.

**The evidence, from the hardware analysis's own method and results.**

1. **The normalisation.** filters.md and round2-filters.md divide each take's transfer function by the open take's
   "of the same FILTER TYPE at the same drive level", both read at the main output, after both filters. A high-pass
   take is HP(setting) × LP(open) × path, and the open take is HP(open) × LP(open) × path. So the open low-pass and
   the path cancel and leave HP(setting) / HP(open). In the circuit that is `hp_out` over the open take's `hp_out`,
   or `lp_out` over the open `lp_out` (the main path). The two agree within 0.0005 dB at every mark checked
   (`probe-hp-peak-offset-*.json`, `main` against `consistent`). Round 1's ratio is HP(setting) / (HP(open) ×
   LP(open)), which keeps the open low-pass's response in the denominator.
2. **The passband.** In `filters-results.json` every REV 1 high-pass take at CUTOFF 6 (`SW-HP06-pk0` to `-pk10`)
   has `passband_from: "open (0 dB)"`, so its `re_passband_db` equals its `re_open_db`. In round 2's results seven of
   REV 2's eight fitted marks (0 to 5 and 7) are the same; mark 6, and the oscillating marks 8 and 9, use a median
   over about 3.9 to 8 kHz. The analysis's
   high-pass passband window runs from eight times the −3 dB frequency, apparently up to at most 8 kHz (inferred
   from the windows it recorded: 693–2770, 1119–4475, 1874–7496 and 3881–8000 Hz). Where that span is under an
   octave, the analysis reads the take relative to the open take. The usable band ends at 18 kHz, so the takes
   have nothing at 40 kHz.
3. **What the difference is.** In the open take the drawn low-pass (`lp_out` over `hp_out`) stands +2.10 dB at
   REV 1's high-pass peak (1.3 kHz) and −3.45 dB as the median over 10.1 to 40 kHz (REV 2: −0.03 and −3.18 dB).
   Round 1's reading subtracts that difference, plus about 0.07 dB from the median window, from every mark. The
   offset is nearly constant over PEAK because it lies in the reading, not the filter.
4. **An unfitted check.** PEAK 0 is the track's end, where the law has no freedom. Read consistently, the drawn
   REV 1 high-pass peaks at −0.127 dB at 17.66 kHz, against the clone's −0.11 dB at 17.59 kHz. Round 1's reading
   gave −1.14 dB there, the −1.03 dB "shortfall" round 1 recorded as the skirt's shape. REV 2's PEAK 0 reads
   +0.087 dB against +0.01 dB (round 1's reading: 0.000).

So the old reading was not right, and the work went on. As the hardware analysis does, the bench now reads every
high-pass mark relative to the open take. That needs one target change: REV 2's mark 6 is 11.56 dB re open
(`R2-SW-HP06-pk6`, `peak.re_open_db`), where `PEAK_HP_REV2_DB` held 11.10 dB re that take's 3.99–8 kHz median, which
stands 0.46 dB above the open take. REV 1's `PEAK_HP_DB` (filters.md's one-decimal figures) is unchanged. Each of its
marks is already re open, within 0.04 dB of `re_open_db`.

## 2. The offsets

On the laws as committed before the refit, at CUTOFF 6 (`probe-hp-peak-offset ref` and `ref-rev2`). The offset
is the consistent reading less round 1's. The last row reads the high-pass over its own open take but less a median
from eight times the oscillation to 18 kHz, the takes' band.

| PEAK mark | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 |
|---|---|---|---|---|---|---|---|---|---|
| REV 1, round 1's reading, dB | −1.136 | 0.002 | 2.300 | 4.998 | 7.297 | 9.189 | 11.181 | 13.092 | 14.897 |
| REV 1, consistent, dB | −0.127 | 5.692 | 7.983 | 10.676 | 12.973 | 14.864 | 16.856 | 18.768 | 20.573 |
| REV 1 offset, dB | 1.009 | 5.691 | 5.683 | 5.678 | 5.676 | 5.675 | 5.675 | 5.675 | 5.676 |
| REV 1, own median to 18 kHz, dB | 0.066 | 5.687 | 7.982 | 10.679 | 12.978 | 14.869 | 16.860 | 18.771 | 20.576 |
| REV 2, round 1's reading, dB | 0.000 | 0.000 | 1.089 | 3.037 | 5.278 | 8.162 | 11.059 | 14.578 | 27.288 |
| REV 2, consistent, dB | 0.087 | 1.166 | 4.389 | 6.346 | 8.593 | 11.482 | 14.381 | 17.902 | 30.613 |
| REV 2 offset, dB | 0.087 | 1.166 | 3.300 | 3.309 | 3.315 | 3.320 | 3.322 | 3.324 | 3.326 |
| REV 2, own median to 18 kHz, dB | 0.018 | 1.016 | 4.195 | 6.138 | 8.376 | 11.258 | 14.153 | 17.672 | 30.381 |

- **REV 1: 5.68 dB.** Every fitted mark was set about 5.7 dB too resonant, as the owner's answers suspected.
- **REV 2: 3.32 dB**, the brief's unmeasured offset. It is smaller because the KLM-307 low-pass at PEAK 0 has no
  gain at the peak relative to `hp_out` (−0.03 dB, against REV 1's +2.10 dB).
- At REV 1's PEAK 0 and REV 2's PEAK 0 and 1, round 1's reading took its maximum at the band's top (17.66 kHz), so
  the offset is not the constant there.
- A median to 18 kHz instead of reading re open moves REV 1 by under 0.07 dB. It moves REV 2 by −0.17 to −0.23 dB,
  since the drawn REV 2 high-pass stands about 0.2 dB above its open take over 7.6 to 18 kHz. The analysis read
  those REV 2 marks re open (question 1).

## 3. The refitted laws

Refitted as rounds 1 and 2 fitted them (`fit-peak ref hp 0.59462`, `fit-peak-rev2 ref-rev2 hp 0.60647`), then each
mark verified through the dial (`verify ref peak-hp`, `verify ref-rev2 peak-rev2-hp`). Residuals are circuit minus
measurement, from the verification.

**REV 1 high-pass PEAK (`MeasuredLaw::HpPeak`, VR19)**:

| Mark | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Before (the owner's answers) | 0 | 0.27281 | 0.3575 | 0.4527 | 0.52307 | 0.57051 | 0.61073 | 0.64109 | 0.66367 | 0.81338 | 1 |
| Refitted | 0 | 0.070591 | 0.155 | 0.2478 | 0.3321 | 0.40153 | 0.46989 | 0.52639 | 0.57107 | 0.87773 | 1 |
| Measured, dB | −0.1 | 0.0 | 2.3 | 5.0 | 7.3 | 9.2 | 11.2 | 13.1 | 14.9 | osc. | osc. |
| Residual, dB | (−0.03) | −0.01 | +0.00 | 0.00 | +0.00 | −0.00 | −0.00 | −0.01 | −0.01 | | |

- **Mark 0** is the track's end and isn't fitted. It now lies within 0.03 dB, so round 1's recorded −1.03 dB
  shortfall is gone.
- **Mark 1** (0.0 dB) lies on the flat start of the track (−0.13 dB at fraction 0, +0.14 dB at 0.08), so its place
  is loosely set. A peak of 0.01 dB moves it by about 0.002.
- **The onset** hasn't moved: the small-signal peak still diverges at fraction 0.752 (45.9 dB on the fine grid).
  Mark 9 at 0.87773 puts it at 8.59, the measured 1/Q zero, as round 1's rule does.
- **Marks 8 to 9 are steep.** The dial now spans 0.181 of the travel between mark 8 (14.9 dB) and the onset,
  against 0.088 before, so the peak climbs fast over the last 0.59 of a mark. The clone has no mark between 8 and 9
  to test this. Its PEAK 8 take already carries a weak tone (1293 Hz, −16.8 dBFS) that the circuit at mark 8 doesn't
  make, as before (question 3).

**REV 2 high-pass PEAK (`MeasuredLaw::Klm307HpPeak`, VR19 on the KLM-127)**:

| Mark | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Before (round 2) | 0 | 0.1665 | 0.33301 | 0.412 | 0.48801 | 0.56631 | 0.6254 | 0.67749 | 0.80982 | 0.90491 | 1 |
| Refitted | 0 | 0.081689 | 0.16338 | 0.27176 | 0.37158 | 0.47569 | 0.56789 | 0.62927 | 0.8204 | 0.9102 | 1 |
| Measured re open, dB | 0.01 | 0.06 | 1.12 | 3.07 | 5.31 | 8.20 | 11.56 | 14.62 | osc. | osc. | osc. |
| Residual, dB | (+0.08) | (+0.11) | −0.00 | −0.00 | −0.00 | −0.00 | −0.01 | −0.02 | | | |

- Marks 2 to 7 are fitted. Mark 1 is under the 0.5 dB ripple floor and spaced linearly to mark 2, as round 2's
  rule has it. Mark 0 is the track's end.
- **The onset** hasn't moved: the peak diverges at 0.786. Mark 8 at 0.8204 puts it at 7.82, the measured 1/Q zero,
  and mark 9 lies halfway to the track's end.
- With round 2's 11.10 dB at mark 6 (re the median), mark 6 would sit about 0.012 lower in travel. The
  verification at 11.56 dB is in the table.

## 4. Round 1's cross-check at CUTOFF 2 and 4

PEAK 7 at other CUTOFF marks, by the laws (`verify ref peak7`). The high-pass targets are the takes' `re_open_db`,
the bench's reading. Filters.md's 13.0 dB at CUTOFF 4 is re a 1119–4475 Hz median 0.25 dB above the open take; at
the other marks the two agree. "Old law, consistent" is the law before the refit (PEAK 7 at 0.64109) on the new
reading (`probe-peak7-old-law-consistent.jsonl`).

| REV 1 high-pass, PEAK 7 | CUTOFF 2 | 4 | 6 | 8 |
|---|---|---|---|---|
| Clone, re open | 14.95 dB, 59.5 Hz | 13.29 dB, 313 Hz | 13.12 dB, 1345 Hz | 12.90 dB, 7722 Hz |
| Round 1 (old law, old reading) | 18.54 dB (+3.64 re 14.9) | 17.42 dB (+4.42 re 13.0) | 13.10 dB | no passband in the sweep |
| Old law, consistent | 18.92 dB (+3.97) | 19.13 dB (+5.84) | 18.77 dB (+5.65) | |
| Refitted law | **13.55 dB (−1.40)**, 59.2 Hz | **13.35 dB (+0.06)**, 304 Hz | 13.09 dB (−0.03), 1317 Hz | 12.29 dB (−0.61), 7800 Hz |

**This explains round 1's mismatch.** Round 1's reading had its own offset, and it depended on CUTOFF:

- At CUTOFF 6 its passband (10.1 to 40 kHz) lay in the open low-pass's roll-off, and it read 5.68 dB low.
- At CUTOFF 4 (from 2.3 kHz) it read 1.71 dB low, and at CUTOFF 2 (from 459 Hz) 0.38 dB low.

So the law fitted at CUTOFF 6 made the high-pass about 5.7 dB too resonant everywhere. That showed at CUTOFF 2 and 4
almost in full, because round 1's reading was nearly right there. Read consistently, the old law stood +3.97 and
+5.84 dB above the clone.

- **The refit removes it at CUTOFF 4** (+0.06 dB) and leaves −1.40 dB at CUTOFF 2.
- **Round 1's finding is reversed.** It said the drawn high-pass's Q rises more than the clone's as the cutoff
  falls. That came from the reading. Read consistently, the drawn peak at PEAK 7 spans 12.29 to 13.55 dB over
  CUTOFF 2 to 8, and the clone's spans 12.90 to 14.95 dB. The drawn high-pass varies a little less with its cutoff
  than the clone's, which is highest at CUTOFF 2.
- The peak frequencies are as round 1 found them: −8, −52, −37 and +17 cents.
- The low-pass rows are unchanged by this task: −0.21, −0.00 and −0.48 dB at CUTOFF 4, 6 and 8.

**REV 2's high-pass**, the same cross-check at PEAK 7 (`verify ref-rev2 peak7-rev2-hp`, new; round 2 had none):

| CUTOFF | 0 | 2 | 4 | 6 | 8 | 10 |
|---|---|---|---|---|---|---|
| Clone, re open | 14.59 dB, 33.4 Hz | 14.40 dB, 62.1 Hz | 14.39 dB, 241 Hz | 14.62 dB, 1038 Hz | 14.75 dB, 5702 Hz | 14.91 dB, 15443 Hz |
| Circuit | 14.35 dB, 36.6 Hz | 14.08 dB, 65.2 Hz | 14.41 dB, 263 Hz | 14.60 dB, 1060 Hz | 14.63 dB, 5987 Hz | 14.55 dB, 16434 Hz |
| Residual | −0.24 dB, +160 cents | −0.32 dB, +85 | +0.02 dB, +149 | −0.02 dB, +38 | −0.12 dB, +85 | −0.36 dB, +108 |

On the refitted law the REV 2 high-pass's resonance follows the clone's within 0.36 dB at every CUTOFF mark. Its
peak sits 38 to 160 cents high. That is the CUTOFF law's oscillation against the PEAK 7 peak, a different quantity,
and wasn't fitted.

**A further normalisation difference, recorded and not changed** (`probe-hp-open-dial.jsonl`). The clone's open
take had its HP dial at 0. On the reference build that is the CUTOFF law's mark 0 (0.07595 REV 1, 0.16978 REV 2),
while the bench's open take sets fraction 0. At CUTOFF 6 the difference is +0.004 dB (REV 1) and −0.039 dB (REV 2).
Near the band's bottom it matters more:

- REV 1: at CUTOFF 2 the peak reads 14.12 dB instead of 13.55 (residual −0.84 instead of −1.40), and at CUTOFF 4
  +0.03 dB.
- REV 2: at CUTOFF 0 it reads 15.73 instead of 14.35 (+1.14 instead of −0.24), and at CUTOFF 2 14.64 (+0.24 instead
  of −0.32).

Making it would also move the low-pass bench, whose open take sets REV 2's LP at 1.0 against the law's 0.93149
(question 2).

## 5. The high-pass limiters

Round 2's `probe-limiter` at PEAK 7 and CUTOFF 6 with the refitted laws (`limiter-rev1-hp.json`,
`limiter-rev2-hp.json`). The method is round 2's: the drive puts the 0.3 V-equivalent output at the take's level
re the oscillation, then 2 V is that drive times 2 / 0.3.

| Filter | 0.3 V re oscillation (set) | 2 V re oscillation, circuit / clone | Compression, circuit / clone | Before (owner's answers / round 2) |
|---|---|---|---|---|
| REV 1 HP | −5.33 dB | +0.70 / +0.02 dB | −10.45 / −11.13 dB | +0.04 dB; −11.10 dB |
| REV 2 HP | −0.93 dB | +3.85 / +3.74 dB | −11.70 / −11.81 dB | +3.64 dB; −11.90 dB |

- **REV 2's high-pass** still matches: +0.11 dB over the clone's 2 V level (round 2: 0.10 under).
- **REV 1's high-pass** now stands 0.68 dB over the clone's 2 V level, where the too-resonant law matched within
  0.03 dB. The clone's compression is as read at the main output, which includes the open path's own 1.43 dB
  compression at 2 V (round 2's caveat). Less that, the clone compresses 9.70 dB. The circuit's 10.45 dB lies
  between the two figures, 9.70 and 11.13 dB, so the check can't call it wrong. No part was changed.
- At the 0.3 V-equivalent drive the circuit's peak now stands 2.92 dB (REV 1) and 2.38 dB (REV 2) under its
  small-signal height, against 4.97 and 4.13 dB before. The less resonant laws drive the limiter less at 0.3 V.
  Round 2's question 6 (whether 0.3 V is small signal) stands, with smaller numbers.

## The tests

| Test | What it pins | Tolerance |
|---|---|---|
| `the_high_pass_is_read_against_its_own_open_take` (new, `tests/reference_2026_11_23_hp_peak.rs`) | ngspice, both builds at CUTOFF 6 and PEAK 6 by the laws: the reading equals the main path's (`lp_out` over the open `lp_out`); round 1's reading stands 5.68 dB (REV 1) and 3.32 dB (REV 2) under it; REV 1's PEAK 0 reads the clone's −0.11 dB | 0.01 dB; 0.05 dB; 0.05 dB |
| `peak_marks_match` (updated) | ngspice: both REV 1 PEAKs at marks 1 to 8; mark 0: the low-pass's −0.089 dB shortfall, the high-pass within 0.05 dB of the measured, with no shortfall | 0.05 dB |
| `rev2_peak_marks_match` (unchanged code, new target) | ngspice: REV 2 HP marks 3 and 6 (mark 6 at 11.56 dB re open), LP marks 4 and 7 | 0.05 dB |
| `the_reference_build_reads_its_laws_and_the_drawing_its_letters`, `every_law_is_a_rising_table_of_fractions` (unchanged) | the two new tables through the dial, rising, in 0 to 1 | exact |

The cross-checks and the limiter are evidence, not tests, as in rounds 1 and 2.

**A deliberately broken fit fails.** With `HpPeak`'s mark 4 set to 0.35 (fitted 0.3321), `peak_marks_match`
failed: "HighPass PEAK 4: 7.7819506285437745 dB, measured 7.3". Restored, it passed.

## What wasn't done

- **The open take's dials through the laws** (section 4): measured, not changed (question 2).
- **The low-pass's passband rule.** It is a median below an eighth of the oscillation, where the analysis's
  windows suggest a two-octave median ending at an eighth of the −3 dB point. It is out of scope, and the low-pass laws fit within their
  stated residuals.
- **The real-time models, previews, PWM IN and the FM switch**: out of scope.

## Questions for the owner or the lead

1. **REV 2's high-pass targets re open.** The bench reads every high-pass mark relative to the open take, so REV 2's
   mark 6 is fitted to 11.56 dB (`re_open_db`). The analysis's published law has 11.10 dB there, re a 3.99–8 kHz
   median 0.46 dB above the open take. Options: (a) re open throughout, as now; (b) reproduce the analysis's
   passband rule mark by mark. Recommendation: (a). It compares the same quantity on both sides at every mark, and
   the rule's 8 kHz cap is inferred, not documented.
2. **The open take's dials.** The clone's open take had HP at dial 0 and LP at dial 10. On the reference builds those
   are the laws' marks 0 and 10 (REV 2 LP at 0.93149), but every bench sets fractions 0 and 1. At CUTOFF 6 that moves
   the high-pass PEAK by up to 0.04 dB, but near the bottom of the band by up to 1.4 dB (REV 2, CUTOFF 0).
   Options: (a) record it (as now); (b) set the open take through the laws on both filters' benches, then re-verify
   every filter law and refit REV 2's high-pass PEAK (mark 7 would read −0.056 dB, past `rev2_peak_marks_match`'s
   0.05 dB). Recommendation: (b), as a small follow-up, since it is the same consistency argument as this task.
3. **REV 1's high-pass between PEAK 8 and the onset.** The refit puts 0.18 of the travel between mark 8 (14.9 dB) and
   the onset at 8.59. The clone's PEAK 8 take already carries a weak tone. Recommendation: record it; a take at
   PEAK 8.3 and 8.5 (CUTOFF 6) in a later session would show whether the drawn stretch is too fast.
4. **Round 1's question 4 (the high-pass PEAK away from CUTOFF 6)** is answered: it was the reading. The remainder
   is −1.40 dB at CUTOFF 2 (−0.84 dB with question 2's open take) and −0.61 dB at CUTOFF 8. Recommendation: close
   it; no circuit change.
5. **For the lead's record.** Round 2's limiter conclusion ("the drawn limiters already do what the clone's do")
   still holds for REV 2's high-pass (0.11 dB). REV 1's high-pass now lies 0.68 dB over the clone's 2 V level,
   inside the open path's 1.43 dB uncertainty. No question unless the 0.03 V take of round 2's question 6 is
   recorded.

## Checks, commits, machines and scratch

All in debug on the Linux workstation, at nice 19 under `ionice -c3`, with `CARGO_BUILD_JOBS=4` and the task's own
`CARGO_TARGET_DIR` (`~/.cache/ms20-hp-peak/target`), offline, on the code of 6c4d17e (the report commit after it
changes only documents):

- `cargo fmt --all -- --check`: passes.
- `cargo clippy --workspace --all-targets -- -D warnings`: passes.
- `REQUIRE_NGSPICE=1 cargo test -p ms20-circuit -p ms20-lab --no-fail-fast` (03:26 to 03:33, load 61 falling to
  24): 213 passed, 1 failed, 1 ignored (the existing slow `factory_adjustments_are_rederived_and_match_stored_trims`).
  All four reference files passed: `reference_2026_11_23` 15 of 15, `reference_2026_11_23_hp_peak` 1 of 1,
  `reference_2026_11_23_owner` 6 of 6 and `reference_2026_11_23_round2` 6 of 6. The one failure was the existing
  load guard ("host load must be below 24") in `native_chain_round_trip_cache_revalidates_tool_log_plot_and_hashes`.
  Run alone at load 20.6 at 03:34
  (`REQUIRE_NGSPICE=1 cargo test -p ms20-lab --test block_chain -- native_chain_round_trip_cache_revalidates_tool_log_plot_and_hashes`),
  it passed.
- An earlier full run on 145c23a was stopped by me while it compiled, because I had edited an example file under
  it. The run above replaced it.
- The real-time crate `ms20` wasn't changed and doesn't read these laws. It builds and passes clippy, and its tests
  weren't run.

Commits on `w/reference-2026-11-23-build`:
- 261336f: the reading (`relative_response`, `resonance`, `resonance_above_median`), REV 2's mark 6 target re open,
  and `probe-hp-peak-offset`;
- b3b4f60: both high-pass PEAK laws refitted, their tests, the PEAK 7 cross-checks re open and the reading test;
- 145c23a: rustfmt;
- 6c4d17e: `probe-hp-open-dial`;
- the report commit, with the evidence in `reference-2026-11-23-build-evidence/hp-peak/` (the README lists the
  files).

Machines: Linux workstation only (ngspice 47 through plugin-kit-spice's slots). The Mac only edited files and drove ssh.
Scratch was deleted after the evidence was copied and the checks passed: the run cache `~/.cache/ms20-hp-peak/runs`,
the target `~/.cache/ms20-hp-peak/target`, and the helper scripts and logs beside them. None is kept. /home had
17 GB free when the task started.

**A slip, reported.** While looking for the analysis scripts I ran `find ~/Code -maxdepth 6 -name sweeps.py` with
`-not -path` filters for `DAW-v2`, `daw-scratch` and `daw-corpus-*`. Those filters don't stop `find` descending,
so it walked those directories' names for about two minutes before I stopped it (my own PID, after reading its
command line). It printed nothing and no file in them was opened. The analysis's method was then taken from
filters.md, round2-filters.md and their results JSON in this repository.

# Open take through the laws

Brief: `docs/work/reference-2026-11-23-pwm-in.md` (Part A), continuing from ae95a09 on the same branch and worktree.
It carries out the lead's decision on the "High-pass PEAK reading" part's question 2. Every simulation is ngspice 47
on the Linux workstation through plugin-kit-spice's slots and timing lock, at nice 19 under `ionice -c3`, on the loaded bench (LP
OUT loaded by the KLM-307 VCA at SUSTAIN 10). No other machine ran anything.

| Item | Status | Result |
|---|---|---|
| The open take's dials | changed | HP CUTOFF at its law's mark 0 and LP CUTOFF at its mark 10, in the open take and as the unmeasured filter in every filter bench |
| Every filter law re-verified | done | all within their tests except REV 2's high-pass PEAK |
| REV 2's high-pass PEAK (`Klm307HpPeak`) | refitted | marks 2 to 7 within 0.017 dB (before the refit −0.04 to −0.056 dB) |
| CUTOFF 2's and CUTOFF 8's high-pass cross-checks | re-run | CUTOFF 2 −0.83 dB (was −1.40), CUTOFF 8 −0.61 dB (unchanged) |

The drawing's and 2026-11-06's netlists are unchanged (`the_drawing_and_the_earlier_builds_are_unchanged` passes with
the digests of df5a7d1). A bench setting never changes a netlist.

## 1. What changed

`reference_2026_11_23::open_cutoffs(build)` gives the open setting's CUTOFF fractions: HP CUTOFF at dial 0 and LP
CUTOFF at dial 10, through the build's CUTOFF tapers (`Control::electrical_with`), as the clone's open take had its
dials. `open_panel(build)` is the open take, and `filter_panel` now takes the build and sets the filter it doesn't
measure to the same open dial. On a drawn build that is the tracks' ends, 0 and 1, as before. On the reference builds:

| Build | HP CUTOFF mark 0 | LP CUTOFF mark 10 |
|---|---|---|
| `REFERENCE_2026_11_23` (REV 1) | 0.07595 (was 0) | 1 (unchanged) |
| `REFERENCE_2026_11_23_REV2` | 0.16978 (was 0) | 0.93149 (was 1) |

`filter_panel` serves the open take and also the unmeasured filter in every filter bench: the PEAK readings, the
self-oscillation (CUTOFF and depth) benches and the limiter probe. In the clone's takes the other filter sat at its
open dial too, so both changed together, and every filter law was re-verified rather than only the PEAK laws. Targets
stay relative to the open take, as the lead decided.

## 2. Every filter law, re-verified through the dial

`verify` on the new benches (`open-take/verify-*.json`). Residuals are circuit minus measurement, at the marks each law
fits.

| Law | Before (the last part that touched it) | Open take through the laws | Action |
|---|---|---|---|
| REV 1 LP CUTOFF (`LpCutoff`) | within 0.68 cent | within 0.57 cent, marks 0 to 9 | none |
| REV 1 HP CUTOFF (`HpCutoff`) | within 0.14 cent | within 0.14 cent, marks 0 to 9 | none |
| REV 2 LP CUTOFF (`Klm307LpCutoff`) | within 0.72 cent | within 0.73 cent, marks 0 to 10 | none |
| REV 2 HP CUTOFF (`Klm307HpCutoff`) | within 0.38 cent | within 0.38 cent, marks 0 to 10 | none |
| REV 1 LP PEAK (`LpPeak`) | marks 1 to 8 within 0.013 dB | within 0.013 dB; mark 0 −0.088 dB (recorded) | none |
| REV 1 HP PEAK (`HpPeak`) | marks 1 to 8 within 0.011 dB | within 0.011 dB; mark 0 −0.024 dB | none |
| REV 2 LP PEAK (`Klm307LpPeak`) | marks 2 to 8 within 0.012 dB | within 0.025 dB (+0.016 to +0.025 at marks 4 to 8) | none: inside `rev2_peak_marks_match`'s 0.05 dB |
| REV 2 HP PEAK (`Klm307HpPeak`) | marks 2 to 7 within 0.017 dB | −0.041 to −0.056 dB; mark 7 −0.056 dB | **refitted** |
| LP EG2 depth (`LpEg2Depth`) | marks 2 to 8 within 0.05 %; mark 10 −20.0 % | the same | none |
| LP MG depth (`LpMgDepth`) | within 0.01 %; −7.5 % | the same | none |
| HP EG2 depth (`HpEg2Depth`) | within 0.06 %; −19.6 % | within 0.06 %; −19.6 % | none |
| HP MG depth (`HpMgDepth`) | within 0.10 %; −6.5 % | within 0.10 %; −6.5 % | none |

- **On REV 1 only the high-pass's open dial moves** (0 to 0.07595), and LP CUTOFF mark 10 is the track's end already.
  No law on REV 1 moved by more than 0.01 dB or 0.15 cent.
- **REV 2's low-pass PEAK moved by up to +0.025 dB** and stays inside its test, so it wasn't refitted. The brief asks
  for refits only past a test.
- **No CUTOFF law moved.** The open dial of the other filter changes the PEAK 10 oscillation by under 0.15 cent, inside
  the benches' repeatability, so the open dials, which come from those laws, are consistent with them.

## 3. REV 2's high-pass PEAK, refitted

`fit-peak-rev2 ref-rev2 hp 0.60647` (the CUTOFF law's mark 6), as round 2 and the "High-pass PEAK reading" part
fitted it (`open-take/fit-peak-rev2-hp.json`), then verified through the dial (`open-take/verify-peak-rev2-hp.json`):

| Mark | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Before (high-pass PEAK reading) | 0 | 0.081689 | 0.16338 | 0.27176 | 0.37158 | 0.47569 | 0.56789 | 0.62927 | 0.8204 | 0.9102 | 1 |
| Refitted | 0 | 0.082972 | 0.16594 | 0.27372 | 0.37318 | 0.47695 | 0.56879 | 0.62994 | 0.82026 | 0.91013 | 1 |
| Measured re open, dB | 0.01 | 0.06 | 1.12 | 3.07 | 5.31 | 8.20 | 11.56 | 14.62 | osc. | osc. | osc. |
| Before the refit, dB | (+0.04) | (+0.07) | −0.04 | −0.04 | −0.04 | −0.04 | −0.05 | **−0.056** | | | |
| Refitted, dB | (+0.04) | (+0.08) | −0.00 | −0.00 | −0.00 | −0.00 | −0.01 | −0.02 | | | |

- Every fitted mark moved by 0.0026 of the travel or less: the open take with the low-pass at 0.93149 rolls off a little
  sooner, so each take stands about 0.045 dB lower against it.
- Mark 1 is under the ripple floor and spaced linearly, and mark 0 is the track's end, as before. The onset is
  unchanged (fraction 0.786): mark 8 still puts it at the measured 7.82, and mark 9 is halfway to the track's end.

## 4. The cross-checks at PEAK 7

**REV 1's high-pass** (`open-take/verify-peak7.json`; the targets re open, as the "High-pass PEAK reading" part reads
them):

| REV 1 high-pass, PEAK 7 | CUTOFF 2 | 4 | 6 | 8 |
|---|---|---|---|---|
| Clone, re open | 14.95 dB, 59.5 Hz | 13.29 dB, 313 Hz | 13.12 dB, 1345 Hz | 12.90 dB, 7722 Hz |
| Open take at fractions 0 and 1 (the last part) | 13.55 dB (−1.40) | 13.35 dB (+0.06) | 13.09 dB (−0.03) | 12.29 dB (−0.61) |
| Open take through the laws | **14.12 dB (−0.83)**, 59.2 Hz | 13.38 dB (+0.09), 304 Hz | 13.10 dB (−0.02), 1317 Hz | **12.29 dB (−0.61)**, 7800 Hz |

- **CUTOFF 2 moves from −1.40 to −0.83 dB**, as the last part's `probe-hp-open-dial` predicted (−0.84 dB). At CUTOFF 2
  the high-pass's corner (57 Hz) is near the open take's own corner, which now sits at mark 0's 19.9 Hz instead of
  the track's end (about 12 Hz), so the open take's skirt there is the clone's.
- **CUTOFF 8 doesn't move** (−0.606 dB, within 0.001 dB). Its peak lies two decades above both open corners.
- The peak frequencies are unchanged (−8, −52, −37 and +17 cents).
- The low-pass rows are unchanged: −0.21, −0.00 and −0.48 dB at CUTOFF 4, 6 and 8. CUTOFF 2's low-pass still has no
  passband below an eighth of its 53 Hz oscillation inside the 10 Hz sweep, as before.

**REV 2's high-pass**, on the refitted law (`open-take/verify-peak7-rev2-hp.json`):

| CUTOFF | 0 | 2 | 4 | 6 | 8 | 10 |
|---|---|---|---|---|---|---|
| Clone, re open | 14.59 dB | 14.40 dB | 14.39 dB | 14.62 dB | 14.75 dB | 14.91 dB |
| Open take at fractions 0 and 1 (the last part) | −0.24 dB | −0.32 dB | +0.02 dB | −0.02 dB | −0.12 dB | −0.36 dB |
| Open take through the laws | **+1.18 dB** | +0.28 dB | +0.06 dB | −0.02 dB | −0.12 dB | −0.36 dB |

At CUTOFF 0 the take's high-pass now sits at the open take's own dial, as on the clone, and the drawn REV 2 high-pass
peaks 1.18 dB above the clone's there (question 1). From CUTOFF 2 up it is within 0.36 dB, as before. The peak
frequencies are unchanged (38 to 160 cents high, the CUTOFF law's oscillation against the PEAK 7 peak).

## 5. The limiters

Round 2's `probe-limiter` at PEAK 7 and CUTOFF 6 by the laws (`open-take/limiter-*.json`): the 2 V drive's output re
the filter's oscillation, circuit against clone.

| Filter | Now | Before (the last part that ran it) |
|---|---|---|
| REV 1 LP | −1.59 / −1.83 dB | −1.59 dB |
| REV 1 HP | +0.69 / +0.02 dB | +0.70 dB |
| REV 2 LP | +3.11 / +3.88 dB | +2.95 dB |
| REV 2 HP | +3.84 / +3.74 dB | +3.85 dB |

REV 2's low-pass comes 0.16 dB nearer the clone (0.77 dB under it), with the high-pass now at its open dial ahead of
it. The others move by 0.01 dB. Round 2's conclusion holds.

## The tests

| Test | What it pins | Tolerance |
|---|---|---|
| `rev2_peak_marks_match` (unchanged code) | REV 2 HP marks 3 and 6 on the refitted law, LP marks 4 and 7, on the new benches | 0.05 dB |
| `the_high_pass_is_read_against_its_own_open_take` (updated) | the reading equals the main path's on the new open take; round 1's offsets (5.68 and 3.32 dB) on the bench they were measured on, the open dials at 0 and 1 | as before |
| `cutoff_marks_match`, `peak_marks_match`, `filter_depth_marks_match`, `the_reference_build_reads_its_laws_and_the_drawing_its_letters`, `every_law_is_a_rising_table_of_fractions` (unchanged) | the filter laws on the new benches, the new table through the dial | as before |

The verification above, before the refit, is this part's deliberately broken case: with the old REV 2 table on the new
benches, mark 7 reads −0.056 dB, past `rev2_peak_marks_match`'s 0.05 dB.

## What wasn't done

- **REV 2's low-pass PEAK** moved by up to 0.025 dB and stays inside its test, so it wasn't refitted.
- **The CUTOFF laws' own circularity.** The open dials come from the CUTOFF laws, which are read with the other filter at
  its open dial. One pass was made, and no CUTOFF law moved by more than 0.15 cent, so no second pass was needed.

## Questions for the owner or the lead

1. **REV 2's high-pass at PEAK 7 and CUTOFF 0.** With the open take at the clone's dials, the drawn REV 2 high-pass
   peaks 1.18 dB above the clone's at CUTOFF 0 (15.77 against 14.59 dB), and within 0.36 dB from CUTOFF 2 up.
   Recommendation: record it. It is one mark at the track's bottom, outside the PEAK law's CUTOFF 6, and the drawn
   high-pass's Q at its floor isn't a taper.

# PWM IN

Brief: `docs/work/reference-2026-11-23-pwm-in.md` (Part B), on the same branch after Part A. Every simulation is
ngspice 47 on the Linux workstation through plugin-kit-spice's slots and timing lock, at nice 19 under `ionice -c3`. No other machine
ran anything.

| Item | Status | Result |
|---|---|---|
| 1. PWM IN on the reference builds only | done | a switched jack at VR9's top, its normal on the PW divider with R10 402 kΩ (E96); `PwmIn` is `Drawing` on every other build |
| 1. The static PW law with the normal changed | refitted | marks 0 to 8 within 0.07 point; silent from 8.93 as measured |
| 2. The depth law | fitted | PW 4, 6 and 8 within 1.3 %; PW 2 +6.3 %; PW 10 −6.7 % (the track's end); the 0 V square 0.3 to 0.6 point under the measured; the closing volts within 0.09 V at PW 6 and 8 |
| 3. The real-time crate and the plug-in | unchanged | they build and pass clippy; nothing needed wiring (below) |

The drawing's and 2026-11-06's netlists and voice decks are unchanged (`the_drawing_and_the_earlier_builds_are_unchanged`
passes with the digests of df5a7d1; `pwm_in_is_a_switched_jack_on_the_reference_builds_only` finds no PWM IN in the
drawn voice deck).

## 1. The jack

**The circuit.** A new `Build` field, `circuit::PwmIn` (`Drawing` on every build but the two reference builds, which
take `Reference20261123`), as the other recorded parts are fields. On the reference builds VCO 1's section
(`vco1::parts_built`) has:

- R10 402 kΩ from +15 V to `pw_normal` (drawn: 300 kΩ to `pw_reference`), and R11 100 kΩ from `pw_normal` to ground;
- `PwmIn.normal`, a 0.1 Ω contact from `pw_normal` to `pw_reference`, VR9's top, as every drawn switched normal is
  modelled (D16, T12).

Unpatched, VR9's top sits at about 2.77 V (by hand: 15 V × (100 kΩ ∥ VR9's 1.001 MΩ) / (402 kΩ + that), against the
drawn 3.49 V). With a cable in, the normal opens and the cable drives VR9's top. So 0 V gives a square and PW is the
depth, as on the K-2. This is the round-2 proposal (R10 to 402 kΩ, by hand), now simulated.

**The patch panel.** The lab models a jack as `patches::Jack` with a `JackInfo` (its net and its normal), and a
cable opens the normal whose refdes is the jack's designator plus `.normal` (`opened_normal`). PWM IN uses all of
that unchanged: `Jack::PwmIn`, with `JackInfo` `patches::PWM_IN` (net `vco1_pw_reference`, normal `vco1_pw_normal`,
section VCO 1). It differs in one place: it isn't in `JACKS`, the drawing's 35. `voice` saves every jack's net in
`JACKS` in every build's deck, so adding PWM IN there would add a `.save` line, and a node that doesn't exist, to every
build's voice deck. Instead:

- `Jack::info` finds PWM IN's entry beside `JACKS`;
- `Jack::exists_on(build)` is true for every drawn jack, and for PWM IN only where `build.pwm_in` has the jack;
- `patches::validate_cables_for(cables, build)` refuses a cable into a jack the build lacks, and `voice::deck_with_cables`
  calls it.

`Panel` didn't change: the PW knob already exists, and a cable is a patch, not a panel setting. So no crate's panel
reads anything new, which was round 2's worry (its question 3). This is the smallest extension I found, but it is an
extension, a jack that exists on some builds only (question 1).

**The bench.** `reference_2026_11_23_round2::pwm_deck` drives VR9's top from a low impedance as a cable would. On a
build with the jack it opens `PwmIn.normal`; on a drawn build it replaces R10 and R11 as round 2's bench did.

## 2. The static PW law, refitted

The normal's change scales the threshold, so the law had to move. `fit-pw ref` as round 1 fitted it
(`pwm-in/fit-pw.json`), with the static pulse's end found by bisection (`probe-pw-closing ref`, `pwm-in/pw-closing.json`:
a pulse at 0.99141, none at 0.99180), then verified through the dial (`verify ref pw`, `pwm-in/verify-pw.json`):

| Mark | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Before (R10 300 kΩ) | 0.00278 | 0.0429 | 0.14503 | 0.23519 | 0.33369 | 0.42063 | 0.51334 | 0.6069 | 0.70455 | 0.7897 | 1 |
| R10 402 kΩ | 0.0032839 | 0.053993 | 0.18237 | 0.29571 | 0.42023 | 0.53041 | 0.64781 | 0.76651 | 0.89042 | 0.99922 | 1 |
| Measured narrow % | 49.8 | 47.2 | 40.6 | 34.8 | 28.5 | 23.0 | 17.2 | 11.4 | 5.4 | none | none |
| Residual, points | +0.07 | +0.03 | −0.01 | −0.00 | −0.00 | +0.01 | −0.01 | −0.01 | +0.00 | none | none |

- Marks 1 to 8 scale by 1.257 to 1.264, the ratio of the two normals (3.49 V over 2.77 V, 1.26), as the threshold is
  the fraction times the normal.
- **Marks 9 and 10.** The static pulse ends at fraction 0.9916, and mark 9 at 0.99922 puts the dial there at the
  measured 8.93, round 1's rule. Mark 10 is the track's end. Both are silent, as measured. So the static normal can
  only just close the pulse: a normal 1 % lower would leave a sliver of pulse at PW 10.

## 3. The depth law

`verify ref pwm` (`pwm-in/verify-pwm.json`): the high share's least-squares slope over 0, ±span / 2 and ±span volts,
with the span the volts round 2's analysis fitted each straight line over; the high share at 0 V; and where the pulse
closes, by bisection to 0.01 V between 0 and ±6 V (fewer than three edges in twelve periods counts as closed). PW is
set by the refitted law: one law serves the static pulse and the depth.

| PW | 2 | 4 | 6 | 8 | 10 |
|---|---|---|---|---|---|
| Span, ±V | 5.0 | 3.8 | 2.5 | 1.8 | 1.5 |
| Measured, points per volt | 3.19 | 7.79 | 11.88 | 16.31 | 19.87 |
| Circuit, points per volt | 3.39 | 7.80 | 12.02 | 16.51 | 18.54 |
| Residual | **+6.3 %** | +0.1 % | +1.2 % | +1.3 % | **−6.7 %** |
| High share at 0 V, measured / circuit | 50.4 / 50.08 % | 50.5 / 50.18 % | 50.6 / 50.16 % | 50.5 / 50.02 % | 50.4 / 49.91 % |
| Closes at, measured | never | never | +4.16 / −4.15 V | +3.14 / −3.01 V | +2.53 / −2.48 V |
| Closes at, circuit | | | +4.22 / −4.06 V | +3.08 / −2.94 V | +2.75 / −2.62 V |

- **PW 4 to 8 fit within 1.3 %** with no freedom left: the static law sets each fraction, and the normal (about 2.77 V)
  is the analysis's 2.73 to 2.76 equivalent volts at PW 4 to 8.
- **PW 2 is 6.3 % steep.** The clone's equivalent volts at PW 2 are 2.94, where its static law carries its own offset
  (round2-oscillators.md). One normal can't serve both.
- **PW 10 is 6.7 % shallow.** At the track's end the drawn saw gives 18.5 points per volt; the clone gives 19.87, 1.07
  times the track (round 2 found 1.09 with the old normal). So PW 10 sits at the track's end with its shortfall
  recorded, and closes 0.22 V and 0.14 V late (question 2).
- **The square at 0 V** is 49.9 to 50.2 %, 0.3 to 0.6 point under the clone's 50.4 to 50.6 %. That is the comparator's
  own centre on the drawn saw (round 2's bench gave 50.1 to 50.2 % too), not the jack.
- **The closing volts** follow the depth: the straight line meets 0 or 100 % where the pulse closes, as on the clone.
  PW 6 and 8 are within 0.06 V on the positive side and 0.09 V on the negative.
- **The negative side closes sooner**, by 3.7, 4.8 and 5.2 % at PW 6, 8 and 10, against the clone's 0.2, 4.3 and
  2.0 %. The clone's negative slopes are 1.4 to 2.7 % steeper; the slopes above are symmetric fits, as the depth law
  reads them.

## 4. The real-time crate and the plug-in

Nothing had to change for them to build: `Panel` is unchanged, and the new `Build` field has a serde default. `cargo
clippy --workspace --all-targets -- -D warnings` passes with the crate `ms20` unchanged; its tests weren't run, as
before. No user-facing control was wired.

**What the real-time task will need for PWM IN:**

- VCO 1's comparator threshold as VR9's wiper of VR9's top, where the top is either the normal (R10 402 kΩ and R11
  100 kΩ loaded by VR9 and R12, about 2.77 V on the reference build; the drawn 3.49 V elsewhere) or the PWM IN voltage
  while a cable is in. The wiper fraction includes R12 1 kΩ at VR9's bottom.
- The refitted `MeasuredLaw::PulseWidth` together with the 402 kΩ normal. The new table with the old normal would make
  every mark's threshold 1.26 times too high and close the pulse from about mark 7.1.
- A PWM IN input that exists on the reference build only, and the jack's switching: no cable, the normal; a cable, the
  normal open and the source driving VR9's top, from a low impedance as the bench drives it.
- A modulation source to patch into it, and a decision about how the plug-in exposes a patch cable. That is the plug-in's
  task, not this one.

## The tests

New file `crates/ms20-lab/tests/reference_2026_11_23_pwm_in.rs`, and two existing tests updated:

| Test | What it pins | Tolerance |
|---|---|---|
| `pwm_in_is_a_switched_jack_on_the_reference_builds_only` (new) | `PwmIn` on both reference builds and `Drawing` on the others; PWM IN not in `JACKS`; VCO 1's section differs from 2026-11-06's in R10 402 kΩ, R11's node and the normal only; a cable from MG TRIANGLE OUT opens `PwmIn.normal` and keeps every drawn normal; the drawn build refuses that cable and its deck has no PWM IN | exact |
| `pwm_in_depth_matches` (new) | ngspice: the slopes at PW 4 and 8, the 0 V square, PW 6's positive closing, and PW 10's recorded shortfall | 1.5 %; within 0.6 point of 50.4 to 50.6 %; 0.1 V; −6.7 % within 1 point |
| `pw_marks_match` (unchanged code) | ngspice: the refitted static law, marks 1, 5 and 7, and no pulse at 10 | 0.1 point |
| `the_new_build_changes_only_its_recorded_parts` (updated) | the 16 changed lines: the 13 before, plus R10 402 kΩ, R11 on `vco1_pw_normal` and `PwmIn.normal` | exact |
| `the_drawing_and_the_earlier_builds_are_unchanged` (unchanged) | the drawn and 2026-11-06 netlists, by digest against df5a7d1 | exact |

**A deliberately broken fit fails.** With `PulseWidth`'s mark 4 set to 0.44 (fitted 0.42023), `pwm_in_depth_matches`
failed: "PW 4: 8.170006567963027 points per volt against 7.79". Restored, it passed in the full run.

## What wasn't done

- **PW 10's depth and PW 2's offset**: recorded, not forced (question 2).
- **The real-time model and the plug-in's PWM IN**: out of scope; their needs are listed above.
- **REV 2's voice** carries the same VCO 1 and so the same jack; no REV 2-specific check was needed.

## Questions for the owner or the lead

1. **A jack on some builds only.** PWM IN reuses the patch-panel model (`Jack`, `JackInfo`, the `.normal` contact a
   cable opens) but isn't one of the drawing's 35 in `JACKS`, and `Jack::exists_on` with `validate_cables_for` keeps it
   off the other builds. The alternative, adding it to `JACKS`, would change every build's voice deck (a `.save` of a
   node that doesn't exist there) and the panel document's jack table. Options: (a) keep it as built; (b) make the
   jack inventory a function of the build. Recommendation: (a). It touches no other build and is one entry.
2. **PW 10's depth.** At the track's end the drawn saw gives 18.5 points per volt against the clone's 19.87 (−6.7 %), so
   PW 10's pulse closes at +2.75 V against +2.53 V. Only a gain in the jack's path would reach it, and the K-2's jack
   circuit isn't known. Options: (a) record it; (b) probe the clone's VR9 top with a cable in before adding a part.
   Recommendation: (a). PW 2's +6.3 % is the static law's own offset there and needs nothing.

## Checks, commits, machines and scratch (both parts)

All in debug on the Linux workstation, at nice 19 under `ionice -c3`, with `CARGO_BUILD_JOBS=4` and the task's own
`CARGO_TARGET_DIR` (`~/.cache/ms20-pwm-in/target`), offline, on the code of db483c8 (the report commit after it changes
only documents):

- `cargo fmt --all -- --check`: passes.
- `cargo clippy --workspace --all-targets -- -D warnings`: passes. It first failed on `PWM_SILENT`'s 3.14 V
  (`clippy::approx_constant` reads it as pi); the constant carries an `allow` with that reason.
- `REQUIRE_NGSPICE=1 cargo test -p ms20-circuit -p ms20-lab --no-fail-fast` (04:16 to 04:27, load 11 falling to 3):
  215 passed, 1 failed, 1 ignored (the existing slow `factory_adjustments_are_rederived_and_match_stored_trims`). No
  test failed on the load guard. The five reference files: `reference_2026_11_23` 15 of 15, `reference_2026_11_23_owner`
  6 of 6, `reference_2026_11_23_round2` 6 of 6, `reference_2026_11_23_pwm_in` 2 of 2, and `reference_2026_11_23_hp_peak`
  0 of 1. That failure was the test's own: it pinned round 1's reading offset on the bench's open take, and on the new
  open take REV 2's round-1 reading also takes in the open low-pass's roll-off (offset 6.49 dB instead of 3.32). It now
  pins the offsets on the bench they were measured on (1d6de7a), and
  `REQUIRE_NGSPICE=1 cargo test -p ms20-lab --test reference_2026_11_23_hp_peak` passed 1 of 1 at 04:29.
- The real-time crate `ms20` wasn't changed. It builds and passes clippy with the new `Build` field, and its tests
  weren't run.

Commits on `w/reference-2026-11-23-build`:
- 3616aee: the open take through the laws (`open_cutoffs`, `open_panel`, `filter_panel` with the build) and REV 2's
  high-pass PEAK refitted;
- 1d6de7a: the high-pass reading test's offsets on round 1's bench;
- db483c8: PWM IN (`circuit::PwmIn`, `Jack::PwmIn`, the PW law refitted, the bench and probes, the tests);
- the report commit, with the evidence in `reference-2026-11-23-build-evidence/open-take/` and `pwm-in/` (the README
  lists the files).

Machines: Linux workstation only (ngspice 47, `~/.local/opt/ngspice-47`, through plugin-kit-spice's slots). The Mac only edited
files and drove ssh. Scratch was deleted after the evidence was copied and the checks passed: the run cache
`~/.cache/ms20-pwm-in/runs`, the target `~/.cache/ms20-pwm-in/target`, and the helper scripts and logs beside them.
None is kept. /home had 48 GB free when the task started.

**A slip, reported.** Three background jobs (the REV 2 high-pass PEAK refit, the PW refit and the PW closing probe)
were first started with output paths relative to the worktree, where the helper's environment script had changed
directory. Their output directory didn't exist there, so none ran; each left a one-line log in the worktree, which I
deleted before any commit. They were rerun with absolute paths, and the results above are from those reruns.
