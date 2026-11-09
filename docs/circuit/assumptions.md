# Assumptions

Everything the transcription and the lab take for granted, numbered, each with when to revisit
it. Decisions are in `docs/decisions.md`; the open readings of the drawings are in
`carryover.md` and each section's page.

| # | Assumption | Revisit |
|---|---|---|
| A1 | **The voice runs from ideal +15 V and -15 V rails** (D4). The supply block holds them at +15.002 V and -15.003 V under the voice's draw at 50 and 60 Hz and with C23 at either reading (`power.md`). | If the voice's draw changes much (A10), or a recording shows mains hum or sag in the voice. |
| A2 | **The raw +18 V node is an ideal +18 V source in the voice** (D11). In the supply block it carries 0.68 to 0.81 V of ripple peak to peak with C23 at the drawn 1000 uF (0.07 to 0.08 V at 10000 uF); its effect through the VCO buffers is not measured. | When the VCOs are calibrated: measure the pitch's sensitivity to the +18 V node. |
| A3 | **The key contacts are ideal switches**, ramped over a few microseconds. | If a key's contact bounce or resistance matters to the trigger. |
| A4 | **Every part at 25 C**, no thermal drift. | If tuning stability is ever modelled. |
| A5 | **Panel and trimmer positions are electrical wiper fractions** (0 at terminal 1, 1 at terminal 3); a drawing's taper letter is kept as a label, and no logarithmic curve is invented for an "A" pot. End positions keep 0.1 ohm per segment. Trim defaults are midpoints until the adjustments are run. | When the reference set's control positions are chosen: a knob's mid position on an "A" pot needs a stated law, from a source or a recording. |
| A6 | **The Korg35's 2SC1623 and 2SA812 cards are derived from the cached NEC sheets** (D48, D49), with proposed L5 and M5 ranks containing nominal hFE 200; Korg's selection is unknown. Reverse beta 4 remains generic. Its 2SK94 uses the family sheet and an assumed rank (`components.md`). | With selected-device or original-unit evidence for rank and reverse operation; against early-unit filter recordings. |
| A7 | **The supply's secondary is 13.5 V RMS per half**, inferred from the reservoir's +18 V label, in ideal opposed phases at 50 or 60 Hz. | With a transformer specification or a unit's measured rails. |
| A8 | **The fuse, switch and transformer are boundary records**, excluded electrically from the supply block. | Before any protection, power-on or mains model is claimed. |
| A9 | **The supply's load is the voice's first operating point**, as resistors (84 mA on +15 V, 12 mA on -15 V, 3 mA on +18 V). | After the voice's final device cards (A1). |
| A10 | **The regulators are behavioural proxies** from the LM340 (7815) and LM79 (7915) sheets for the drawing's parts; constant dropout, line relaxation, quiescent current and current limiting inferred. | With the original regulators' sheets or a unit's measurements. |
| A11 | **The rectifiers are generic diodes**; their identity is unresolved. | When the annotation is certified. |
| A12 | **C23 is the drawing's 1000 uF**; the parts list's 10000 uF is a named alternative (`carryover.md`, question 3). | With independent evidence; never by tuning. |
| A13 | **The supply block is ideal apart from its parts**: 25 C, ideal capacitors, no winding loss, thermal, noise or leakage. | Before ripple or regulation in a real unit is claimed. |
| A14 | **The keyboard divider is the archive's expansion to eighteen shunts** (D14). | With per-key pitches from recordings of real units. |
| A15 | **The VCOs' timing capacitors carry an added 10 ohm series resistance**, not printed on the drawing (the archive's, kept and disclosed in `vco1.md` and `vco2.md`). | Against the resets' shape in recordings, or drop it if nothing needs it. |
| A16 | **The keyboard's IC1 is powered from +15 V and ground** (pins 14 and 7); the drawing doesn't show its supply. | With board evidence. |
| A17 | **Q23 in the keyboard's hold circuit has its drain on the key channel and its source on the storage node.** | With its physical pins. |
| A18 | **The sections' short tests start from 1 ms of settling, with 1 uA current kicks into the timing capacitors after t = 0 and no `.ic`**; the modulation generator and EG1 are absent from the pitch side's bench. These are test conditions, not the reference's. | Replace them with the note's and the calibration's conditions before a reference is claimed. |
| A19 | **The volume track is 10kA**, inferred from the parts list's single "printed 10KA" entry; the drawing prints no value. | With original-unit or board evidence. |
| A20 | **Q19 (the VCA) takes the reviewed Green/Blue branch (R124 1M) by default**; its 2SC945 card is not fitted to that colour rank. | At calibration, or with selected-device measurements. |
| A21 | **The modulation generator's Q17 and Q18 are 2SK30A O**, with inferred drain and source; the rank is inferred from counts. | With board evidence and a real unit's rate and shape ranges. |
| A22 | **R42 and R47 end at ideal virtual grounds** (D17), without IC5's finite input impedance. | When the output's impedance or loading is checked. |
| A23 | **IC23 (EG) is powered from +15 V and ground** (pins 14 and 7), inferred. | With board evidence. |
| A24 | **The modulation generator's short bench starts it with a 1 uA kick into its integrator** after 1.02 ms (10 us edges and plateau); a test condition like A18. | Before a reference: the note's own settling. |
| A25 | **The noise is a seeded source** (seed 19800120) of Gaussian knots at 192 kHz through a 63-tap Hann-windowed low-pass at 20 kHz, an uncalibrated 3.5 mV standard deviation in series with the breakdown junction, linearly interpolated (images kept). | At calibration: its spectrum and level against the noise recordings. |
| A26 | **KLM-129's IC2 is powered from +15 V and -15 V, IC4 from +15 V and ground**, inferred. | With board evidence. |
| A27 | **The wheel's centre-tapped 10kB track is two equal 5k halves**; its drawn rails and the manual's +/-5 V are not reconciled. | Against the wheel's measured output on a real unit. |
| A28 | **A knob drawn at a dial number on an "A" pot is a generic two-decade audio law**, electrical fraction (100^d - 1) / 99 for the dial d from 0 to 1 (0.0909 at dial 5); "B" pots are linear. The drawings state the letter, not the curve; every one of the owner's manual's fourteen patches depends on it, and each keeps its drawn dial number so the law can change. | Against recordings of real units at known dial settings. |
| A29 | **EG2 IC22 pin 14 is powered from +15 V**, inferred from the CMOS array's substrate/supply convention; that supply pin is not drawn on the early EG2 schematic. Pin 7 is ground in the transcription. | With board evidence or original-unit supply-pin confirmation; the independent CMOS review found no contradictory drawing. |
| A30 | **CD4007 channel-pad junction charge is assumed: CJO 2.5 pF per rail diode**, retained because it makes the EG2 fixture converge (D99), not derived from MC14007's 5 pF gate-input capacitance. NMOS-only pins 5 and 9 have a diffusion junction to VSS in the sheet's topology; their VDD diode is a modelling choice. MOS body effect remains absent (GAMMA 0), intrinsic geometry is generic 1 um with 100 nm oxide, and gate protection CJO stays zero because explicit Cin supplies its load. CD4011/CD4069 channel-pad charge is unchanged. | Measure terminal capacitance versus voltage at EG2's operating biases, especially pins 5 and 9 with channels off, before claiming real-device floating-node charge. |
