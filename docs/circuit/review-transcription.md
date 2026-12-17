# The independent review of the transcription

Three independent reviewers with fresh context, on 2026-10-07, before any long render (the brief's
deliverable 12). The transcription under review was written by earlier workers (the archive's), so
the review is cross-vendor; the archive's own three reviews had all been by the builder's model.
Each reviewer was given only the scans, the data sheets, the transcription at a commit and the
writer's notes, never an earlier review or the carry-over audit:

- the ported builders at `2c66ae6` (`w/voice-first-run`), unchanged from the archive but for
  R169, and the whole voice's netlist they generate (from `ee34482`, noise data removed);
- the archive's external signal processor builder and notes;
- the typed supply at `a6f8d57`.

Their reports, with a crop's coordinates for every finding:

| Region | Report |
|---|---|
| Keyboard, VCO1, VCO2, waveform selectors, ring modulator, mixer, pitch modulation | `review/transcription-r1-pitch.md` |
| Korg35 internals, high-pass and low-pass filters, VCA and output, EG1, EG2, modulation generator | `review/transcription-r2-filters-vca-eg.md` |
| KLM-128 (noise, sample-and-hold, modulation VCA, EG1 distribution, wheel, headphone inputs), KLM-129, the supply | `review/transcription-r3-aux-esp-power.md` |

## Findings and what is done with each

"Checked" means the lead read the same crop and agrees. Every fix is made in the typed
transcription of its section, which is tested against the reviewed netlist with each of these
differences named.

| # | Finding | Severity | Disposition |
|---|---|---|---|
| T1 | **The VCOs' cascode JFETs Q5 and Q8 have their gates on the summing node; the drawing grounds them** (the gate wire crosses the summing line without a dot). | wrong node | Checked. Fix: gates to ground. |
| T2 | **KLM-128 modulation VCA: the photocell lands directly on IC3 pin 6; R14 2.2k runs from pin 6 to a junction, and VR2 22KB in parallel with R12 10k from there to the output.** The transcription put R14 in series with the photocell. | wrong node | Checked. Fix: as drawn. |
| T3 | **KLM-128 sample-and-hold: R4 is printed 470 ohm**, transcribed 4.7k. | wrong value | Checked. Fix: 470 ohm. |
| T4 | **The headphone amplifier's inputs (R42 and R47, 4.7k each into virtual grounds) are missing from the voice**; the volume wiper feeds SIGNAL OUT and TO PHONES on the drawing. Both r2 and r3. | missing parts | Fix: kept as the output's load in the voice (D17). |
| T5 | **KLM-129 VR7 (SIG LEVEL) upper end goes to the C15/C16 midpoint**, not to IC7a's output; the 1e15 ohm anchor added for that midpoint is then unneeded. | wrong node | Fix: as drawn; remove the anchor. |
| T6 | **KLM-129 C5 is printed 0.15** where C7, C8 and C9 are .015; transcribed 15 nF without saying so. | reading | Transcribe as printed; settle by functional analysis in the section's page (an erratum needs its evidence). |
| T7 | **J15 (KLM-128), J9 (KLM-129) and J22 (KLM-127) have no normal contact drawn**; the transcription added switched normals. | switch wiring | Fix: no normals where none is drawn (D18). |
| T8 | **Mixer resistor is R77**, not a duplicated R72. | designator | Fix. |
| T9 | **The PITCH pot is printed "VR2 100KB"**, a second VR2; transcribed as VR12 without saying so. | designator | Keep the printed designator with a stated alias. |
| T10 | **C43 is named C45** (EG). | designator | Fix. |
| T11 | KLM-128 noise op-amp halves swapped in name (white stage is IC4b); KLM-129 C15 and C16 swapped in name. | designator | Fix. |
| T12 | An extra 1 mOhm self-loop at the 32' and 16' range contacts; undisclosed 1 mOhm wires (`Rp3_ground`, `Rp3_signal`); active parts named by function, not designator. | helper parts, traceability | Fix: no self-loops; every helper named and explained; every active part by its designator. |
| T13 | Pin-label errata confirmed as printed: CA3140 output "1" (pin 6), uPC339 last output "3" (pin 13), CD4069 third output "3" (pin 6), IC23 hold inverter input "9" (pin 3). | reading | Recorded as errata in their sections. |

## Readings left open

- **R169**, printed 43K in both scans, against the manual's 0 to 5 V sustain figure (D13).
- **The keyboard divider's undrawn middle** (D14).
- **C23**, 1000 uF on the drawing, 10000 uF in the parts list (`assumptions.md` A12).
- **R127**, most likely 2.2K (its K hidden under C32); **R148**, printed 48 ohm, not a standard value,
  kept as printed.
- **KLM-128 VR2**, printed 22KB, while the parts list has no 22k trimmer.
- **D40 and D41**: the annotation "1S-1885 x 6" may make them rectifier types rather than 1S-1555.
- **TR3 (the noise transistor)**: its emitter read from a thickened arrow, moderate confidence.

## What the reviewers found sound

Every value and node in the keyboard, both VCOs (but T1), the selectors, ring modulator and
mixer; the Korg35 pin by pin against Mori's drawing; both filters, the shared R110/C25 rail and
the high-pass filter's load into the low-pass; Q19 and its rank table; EG1, EG2 and their
trigger normals; the modulation generator; the noise generator, sample-and-hold (but T3), EG1
distribution, wheel and button; the external signal processor (but T5, T6); the supply. Parts
counts agree block by block; the parts list agrees where it covers a part.

None of the reviewers checked device-model parameters (`components.md`, D15), op-amp power
pins, or ran a simulation.
