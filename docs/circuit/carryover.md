# Audit of the archive's carryover

This source audit was made on the Linux workstation on 2026-10-06 against the read-only archive of earlier
work (`ms20-reference`, private) at commit
`2c6745690b1088bcb63b0e00da14bc12d3cd5aa3`. Document references below are relative
to its `docs/ms20/`; builder references are relative to
`crates/daw-ms20-lab/src/`. Line numbers refer to that commit. No archive file,
crate, simulation result or source byte was changed. No simulation was run.

The final handover trusts the early drawings' external connectivity, with explicit
source and model limits (`HANDOVER.md:5`). The latest source review found no
additional confirmed external wiring error (`review-transcription.md:1463`),
but the result review preserves the failed coupled runs (`review.md:2555`).
The archive has zero accepted references and thirteen trims needing loaded
calibration (`handoff.md:40`, `HANDOVER.md:3`). A carryover verdict accepts a
starting transcription, never those missing results or its experimental settings.

## What can be carried over

### Keyboard pitch voltage, trigger and portamento

The record is `transcription.md:400`; builders are `keyboard.rs:38` and
`keyboard.rs:75`, with normals in `panel.rs:61`. Review supports the visible
divider, hold circuit and jack chain (`review-transcription.md:1007`). Its later
clarification withdraws the claim that nineteen total 403 Ω resistors contradict
eighteen metal-film parts, but leaves the compressed interior and shunt positions
uncertified (`review-transcription.md:1085`, `verification.md:1029`).
**Carry over with these fixes:** retain the visible circuit, mark the expanded
ladder as a hypothesis, and preserve the seventeen-shunt alternatives without
claiming any one omission is original. The actual voice still chooses eighteen
shunts (`voice.rs:253`); fitting pitch cannot certify that choice.
The scan checks were R34 2.94 kΩ, VR10 2 MΩ marked A, and C6 0.22 µF on service
PDF page 4, in the keyboard and portamento region.

### VCO1

The record is `transcription.md:83` and `transcription.md:130`; builders are
`vco.rs:54` and `vco.rs:191`. The omitted R37 was restored and the changed
isolated benches were rechecked (`verification.md:1767`); R40's original 511 kΩ
misreading and the pull-up PNP reversal were corrected (`transcription.md:103`,
`transcription.md:115`). Review supports the resulting current loop and reset
connections, but retains the unprinted timing resistance (`review-transcription.md:993`,
`review-transcription.md:846`). **Carry over with these fixes:** keep the corrected
network and separate the added 10 Ω timing resistance and imposed ramp history
from the drawing; qualify or replace those assumptions for the new settled note.
The scan checks were C2 6200 pF, R17 427 Ω and R40 5.11 kΩ on service PDF page 4.

### VCO2

The record is `transcription.md:83`; builders are `vco.rs:54` and
`waveforms.rs:21`. The same review supports the matched pair, range ladder,
reset and PNP connections (`review-transcription.md:993`); the corrected bench
retains the physical shared exponential amplifier (`verification.md:1767`).
**Carry over with these fixes:** keep the corrected network, instantiate the
common amplifier once in the voice, and treat the timing resistance and startup
history as assumptions requiring qualification. The scan checks were C11 3000 pF,
R57 427 Ω and R55 75 kΩ on service PDF page 4.

### The ring modulator

The record is `transcription.md:249`; the builder is `ring.rs:7`. Review supports
the diode inputs, four NAND gates and output divider (`review-transcription.md:996`).
Static XOR evidence is narrower than moving-oscillator spectra
(`verification.md:1817`); the chip's supply pins and internal gate buffers remain
inferred. **Carry over:** the external network agrees with the drawing, while
its CMOS model retains the confidence limits listed below. The scan checks were
R65 47 kΩ, R66 100 kΩ and R67 4.7 kΩ on service PDF page 4.

### Waveform selectors and mixer

The record is `transcription.md:142`; builders are `waveforms.rs:21`,
`waveforms.rs:40` and `waveforms.rs:52`. Review supports both selectors, the
ganged VCO2 reference contacts and the loaded mixer (`review-transcription.md:995`,
`review-transcription.md:997`). The duplicated or blurred R72 designator is
qualified in the record rather than silently renumbered (`transcription.md:148`).
**Carry over:** retain every branch's load in all switch positions and the private
R72 alias; electrical pot fractions do not establish a mechanical taper. The
scan checks were VR14 100 kΩ marked B, R73 100 kΩ and R74 33 kΩ on service PDF page 4.

### Korg35 internals

The record is `transcription.md:20`; the builder is `devices.rs:25`. Q1's earlier
reversal and emitter connection were fixed (`transcription.md:35`); both source
reviews confirm its unused emitter and the Q2/Q3 cascade
(`review-transcription.md:991`, `review-transcription.md:1499`). The formerly
ignored whole-voice reverse-beta override now rejects unsupported settings,
as the follow-up and actual builder confirm (`review-transcription.md:612`,
`voice.rs:197`). **Carry over with these fixes:** keep Mori's topology but classify
the emitter anchor, reverse beta and generic transistor cards separately; the
baseline 2SK94 card misses recovered family figures and must not be described
as a data-sheet fit (`review-transcription.md:833`). The scan checks were internal
R4 10 kΩ, R5 820 Ω and R6 10 kΩ on Korg35 PDF page 3.

### The high-pass filter

The record is `transcription.md:39`; the builder is
`filters.rs:129`, selecting `Kind::HighPass`. The former inverting IC12 control
amplifier was corrected and its old results superseded (`verification.md:1682`).
Review confirms the distinct input, feedback and shared rail wiring
(`review-transcription.md:992`, `review-transcription.md:1501`). The supposed
manual quotation of a 12 dB slope was withdrawn (`review-transcription.md:872`).
**Carry over:** keep the corrected noninverting control amplifier, one shared
R110/C25 rail and the physical R108/R109 load into the low-pass filter. The
scan checks were R105 15 kΩ, R103 220 Ω and C16 10 µF on service PDF page 4.

### The low-pass filter

The record is `transcription.md:39`; the builder is
`filters.rs:129`, selecting `Kind::LowPass`. The same IC12 correction applies
(`verification.md:1682`); review confirms input at pin 3, capacitance at pin 5,
feedback and the shared rail (`review-transcription.md:992`). **Carry over:**
retain the corrected external network and its shared rail, with the Korg35
device limits recorded separately. The scan checks were R115 15 kΩ, C29 3.3 nF
and C31 10 µF on service PDF page 4.

### The VCA and main output

The record is `transcription.md:224` and `transcription.md:504`; the builder is
`vca.rs:28`, with the connected headphone inputs in `phones.rs`. The collector
and ground misreading was fixed (`verification.md:1813`). Review confirms Q19's
terminals and the mutually exclusive rank resistors (`review-transcription.md:1002`),
and a tentative TO PHONES concern was withdrawn after rereading its wiper
connection (`review.md:2590`). The 3.5 kΩ specification is still unexplained,
despite a scoped impedance diagnostic (`review.md:2648`, `verification.md:4850`).
**Carry over with these fixes:** retain the wiper wiring and rank alternatives,
mark the 10 kΩ volume value as an inventory inference, and have the lead define
the headphone input load retained under the new scope. Neither the generic Q19
card nor the volume taper is authenticated. The scan checks were R123 6.2 kΩ,
R118 180 kΩ and C33 1 µF on service PDF page 4.

### EG1

The record is `transcription.md:170`; builders are `envelopes.rs:24` and
`aux_vca.rs:40` for its three distribution branches. Review supports the trigger,
MOS-array connections, timing and separate polarities (`review-transcription.md:998`).
The early recovery measurement was corrected without changing the circuit
(`verification.md:1787`). **Carry over:** keep the external network and all
three output loads, with the MOS, amplifier and null assumptions disclosed;
the timing checks remain narrower than complete manual acceptance
(`handoff.md:172`). The scan checks were C39 6.8 µF, C38 3.3 µF and R163 20 kΩ
on service PDF page 4.

### EG2

The record is `transcription.md:315`; the builder is `envelopes.rs:127`.
Review supports its separate hold, attack and decay networks and sustain-cancelled
outputs (`review-transcription.md:999`), but independently confirms R169 43 kΩ
against the stated 0 to 5 V sustain range (`review-r169.md:9`). Disclosure was
fixed, not the value conflict (`review-transcription.md:1041`): the builder still
defaults to 4300 Ω (`envelopes.rs:122`). **Carry over with these fixes:** use the
literal 43 kΩ as the source transcription and retain 4.3 kΩ only as a named
hypothesis pending the lead's erratum evidence or owner-approved deviation.
Keep distinct aliases for the duplicated VR31, and keep raw VCA and
sustain-cancelled filter signals separate. The scan checks were R169 43 kΩ,
R178 1 kΩ and C42 10 µF on service PDF page 4; the C40 correction to 6.8 µF was
also visible beside the crossed-out value.

### The modulation generator

The record is `transcription.md:198`; the builder is `modulation.rs:18`.
Review confirms the two JFETs and opposite gate drives
(`review-transcription.md:1000`). It also identifies the unprinted startup
history and requires valid-rail rate and shape qualification
(`review-transcription.md:67`); the latest coupled MG run failed
(`review.md:2555`, `verification.md:4833`). **Carry over with these fixes:**
keep the integrator and Schmitt network, declare the inferred O rank, and replace
the archive's imposed startup state with the new settled-note procedure.
The scan checks were C22 0.1 µF, R149 20 kΩ and R150 100 kΩ on service PDF page 4.

### The wheel and total modulation

The records are `transcription.md:142` and `transcription.md:494`; builders are
`panel.rs:180` and `waveforms.rs:98`. The fixed ground tap omitted earlier is now
retained (`verification.md:2016`); review supports the four-terminal wheel and
separate modulation normals (`review-transcription.md:1008`,
`review-transcription.md:1009`). Its rail-end output still conflicts with the
printed behaviour (`handoff.md:201`). **Carry over with these fixes:** retain
the grounded tap and common amplifier, declare the equal half-track inference,
and leave the ±5 V versus ±15 V travel question open. The scan checks were the
wheel's 10 kΩ B track on service PDF page 6, and total-modulation R71 10 kΩ,
R72 100 kΩ and R36 10 MΩ on service PDF page 4.

### Noise

The record is `transcription.md:361`; the builder is `noise.rs:15`.
R37's mistaken shunt connection was corrected to a series output resistor;
R31 was corrected to 100 kΩ (`verification.md:1891`, `verification.md:1897`).
Review confirms the resulting external network (`review-transcription.md:1001`).
Noise statistics and the avalanche model remain assumed, and the earlier
TRNOISE replay failed (`verification.md:1693`). **Carry over with these fixes:**
keep the corrected amplifier and avalanche connections, but replace filesource
with the brief's seeded inline piecewise-linear source and measure its gain
again. Preserve the actual single-pole pink output rather than impose ideal
pink-noise spectral behaviour. The scan checks were R34 4.7 kΩ, R35 6.8 kΩ and
C2 0.022 µF on service PDF page 6; a 300 dpi crop also read R31 as 100 kΩ.

### Sample-and-hold

The record is `transcription.md:262`; the builder is `sample_hold.rs:5`.
The reversed IC2b inputs were fixed: high clock acquires and low clock holds
(`verification.md:2039`). Review confirms its external switch/storage network,
but distinguishes the native builder from a generated smooth JFET replacement
(`review-transcription.md:958`, `review-transcription.md:1004`). **Carry over with
these fixes:** retain the corrected polarity and native source network, disclose
the CA3140 output-label discrepancy and null model, and keep the experimental
smooth card out of the source transcription. The scan checks were R4 4.7 kΩ,
R3 1 MΩ and C1 0.1 µF on service PDF page 6.

### The modulation VCA

The record is `transcription.md:296`; the builder is `aux_vca.rs:4`.
Review supports both amplifiers, the photocoupler and LED driver
(`review-transcription.md:1005`). Stable algebra fixed an implementation failure
without authenticating the optical law (`verification.md:1848`). **Carry over:**
the external network is supported; classify the light-state model as generic
because no historical optical curves were recovered. The scan checks were
R15 75 kΩ, R14 2.2 kΩ and R23 470 Ω on service PDF page 6.

### The external signal processor

The record is `transcription.md:380` and the detailed `esp.md:6`; builders are
`esp.rs:31`, `esp.rs:134` and `esp.rs:204`. Review supports the complete external
network, including the detector before R55, the separate R17 crossing and
12 nF storage (`review-transcription.md:1006`). The last comparator's output
label and hidden package supply pins remain inferred (`esp.md:45`, `esp.md:56`).
**Carry over with these fixes:** preserve the supported connections, document
those pin and supply inferences, and keep the module separate from the voice.
Do not infer a numerical C taper from the gang labels. The scan checks were
R51 2.2 kΩ, C12 0.033 µF and C2 12000 pF on service PDF page 6, spanning the
preamp, filter and frequency-to-voltage sections.

### The power supply

The record is `transcription.md:454`; builders are `power.rs:41` and
`power.rs:52`. Review supports the rectifiers and regulator connections, while
correcting the transformer disclosure to match the actual controlled-winding
proxy (`review-transcription.md:951`, `review-transcription.md:1010`). The C23
conflict and unknown transformer remain open (`review-transcription.md:980`);
the phase-only powered-operating-point proposal was rejected before execution
(`verification.md:4866`). **Carry over with these fixes:** retain the external
supply as its own block, rewrite the model's `gnd` subcircuit ports (`power.rs:46`)
under the new brief's explicit naming rule, and state transformer, load and
regulator assumptions rather than copy the mains-powered voice or warm history.
The scan checks were C23 1000 µF, C24 470 µF and C37 10 µF on service PDF page 4.

## Parts-list cross-check of these spot checks

Service PDF page 11 expressly omits carbon resistors and Mylar capacitors.
It gives aggregate counts by type, not a bill of materials by designator.
Consequently the carbon values above were read from the drawings; an omitted
class cannot independently confirm them. The metal-film list includes R34's
2.94 kΩ, the 427 Ω ladder/reset class, and R40's 5.11 kΩ. It lists seventeen
61.9 kΩ shunts, eighteen 403 Ω and twenty-two 427 Ω parts. These counts leave
the compressed keyboard interior unresolved.

The list confirms one 6200 pF and one 3000 pF polystyrene capacitor, one
12000 pF styrol capacitor, the 3.3 µF and 6.8 µF tantalum classes, and the
10 µF, 33 µF, 1 µF, 470 µF and 220 µF electrolytic classes used above.
Its sole 10000 µF reservoir entry conflicts with C23's 1000 µF drawing.
The rotary inventory includes 2 MΩ A controls, a 100 kΩ B printed control and
a centre-stop 10 kΩ B wheel. The apparently sole printed 10 kΩ A entry only
supports an inference for the unlabelled main volume pot. Korg35's internal
resistors are not individually listed there; Mori's own page 3 supplies their
values. This is a spot-check audit, not a complete per-section inventory count.

## Open transcription questions and evidence on both sides

1. **R169 remains unresolved.** Both early scans read 43 kΩ; the manual gives
   sustain from 0 to 5 V. The loaded passive endpoint is about 0.700 V at 43 kΩ
   and 4.928 V at 4.3 kΩ (`transcription.md:336`, `review-r169.md:24`). Carbon
   resistors are omitted from the inventory, and no installed part or Korg
   erratum is authenticated. Simulation cannot select an original value.
2. **The keyboard interior remains compressed.** Two end shunts and four
   contacts are visible; the expansion has eighteen shunts while the inventory
   has seventeen. The terminal reads 403 Ω, but its resistor class is unknown.
   The later review's class-specific clarification supersedes the earlier
   assertion of a proven extra 403 Ω part (`review-transcription.md:1085`).
3. **C23 has conflicting primary readings.** The schematic says 1000 µF at
   25 V; the parts list says 10000 µF at 25 V. C37 is 10 µF at 16 V in both,
   closing that earlier voltage-label uncertainty (`review-transcription.md:980`).
4. **SIGNAL OUT's specification has unknown conditions.** Service PDF page 3
   says 3.5 kΩ, while the source-wired, inferred-volume nominal diagnostic
   reaches only 1875.7 Ω in its forty sampled cases. Frequency, volume and
   original device conditions are unspecified (`review.md:2639`); that result
   neither rejects the specification nor licenses a value change.
5. **The wheel's endpoints are unresolved.** Its 10 kΩ B track is connected to
   ±15 V with a fixed ground tap, while the specifications label ±5 V. Equal
   half-tracks and full electrical travel are assumptions; no divider or
   alternate track value is drawn (`transcription.md:494`).
6. **Pin and suffix readings need explicit qualification.** The sample buffer's
   output glyph resembles 1 although CA3140 output is 6; the ESP's final
   comparator labels output 3 although uPC339 output is 13. Hidden comparator,
   inverter and ring-package supplies are inferred. Keyboard A564A(S) differs
   from the non-A inventory and VCO labels (`review-transcription.md:1014`).
7. **The keyboard adjustment paragraph conflicts with itself.** Section 7-3b
   measures C2 and C1 but asks for C2 to be half C4; 7-3c asks successive
   octave doubling. The archive follows the latter, marking the former as an
   inferred text erratum (`transcription.md:449`). It is not a factory correction.
8. **The raw +18 V feed needs a new assumption.** VCO buffer drains use the
   drawn unregulated +18 V node. Isolated archive benches supply it ideally
   (`vco.rs:42`, `handoff.md:159`), while the old voice derives it from the
   mains supply (`voice.rs:210`). The lead should declare its ideal source or
   other treatment alongside the new ±15 V rails; the archive's assumed
   secondary RMS voltage is not the drawn reservoir DC voltage.

## Device model provenance and review disposition

This table describes the actual baseline builders, not every private diagnostic
variant. Topology can be documented while numerical behaviour remains generic
or inferred. The shared baseline cards are in `devices.rs:7`, CMOS in
`logic.rs`, and custom optical, avalanche and supply laws in their block builders.
The archive's own declarations are `components.md:255`. No model has been
qualified anew by this task, and no vendor SPICE model is a carryover candidate.

| Device or model | Provenance and confidence | What the reviewers established or left open |
|---|---|---|
| Korg35's 2SC1623 NPNs and 2SA812 PNP. | Mori documents topology and identities; Gummel-Poon parameters are generic. | The corrected terminals match, but reverse gain, charge and original die parameters remain unknown (`review-transcription.md:833`). |
| Korg35's 2SK94 JFET. | Mori documents identity; the mirrored family sheet adds data-sheet bounds with unverified maker imprint and unknown selected rank. | The baseline transconductance and capacitances miss recovered anchors; the separate family-fit candidate was not adopted (`review-transcription.md:969`, `components.md:258`). |
| Thirteen 2SC1685 S transistors. | The Korg inventory documents assignment and rank; a historical sheet constrains gain, with absent maker imprint. Remaining parameters are generic. | Rank constraints do not prove saturation, switching, reverse gain or original die identity (`components.md:260`, `review-transcription.md:1024`). |
| Four 2SA564 or 2SA564A S transistors. | The inventory and historical sheet constrain family gain; the A suffix and breakdown behaviour remain inferred. | The keyboard suffix differs from the inventory, and selected cards do not model that distinction (`components.md:261`, `review-transcription.md:1018`). |
| Main VCA's selected 2SC945. | The service rank table documents the exclusive 680 kΩ or 1 MΩ branch; its transistor card is generic. | Both rank cases use the same assumed Q19 card, so the impedance diagnostic does not authenticate either rank (`review.md:2648`). |
| VCO matched 2SC1583 G pairs. | The historical Mitsubishi sheet documents pinout and matching limits; identical cards are an inference. | Perfect matching, low-current gain, capacitance and thermal behaviour are unqualified (`components.md:174`, `components.md:263`). |
| 2SK30A O and GR JFETs. | Toshiba's later sheet supplies rank and capacitance bounds; channel and charge parameters are inferred. | Capacitance anchors have unequal bias conditions, and do not identify the full charge law or original die (`review-transcription.md:851`). |
| The modulation generator's two JFETs. | The drawing documents JFET symbols; O rank is inferred from aggregate counts. | Connectivity is supported, while rate, shape, charge and startup still need qualification (`review-transcription.md:67`, `components.md:265`). |
| Sample-and-hold's generated smooth GR card. | Two data-sheet capacitance anchors and a smoothed engineering law supply a fitted diagnostic. | The native builder remains distinct; finite off-state contribution and held-charge fidelity are unproved (`review-transcription.md:958`). It is not adopted here. |
| NEC uPC4558 amplifier. | Original service identity is documented; NEC's 2004 family sheet and TI RC4558 sheet supply later comparison bounds. The baseline macro is generic. | Its inward 80 nA and 1.7 V/µs assumptions differ from NEC's outward 60 nA and 1 V/µs anchors; ideal output sources and aggregate loads omit realistic rail/current accounting (`review-transcription.md:838`). |
| Classic TL081 and TL082 halves. | The service identity and TI classic sections supply data-sheet context; the baseline and shared half-chip model are generic. | Assumed 30 pA and 13 V/µs are not the pinned classic 65 pA and 20 V/µs figures; original grade, coupling and overload are unknown (`review-transcription.md:838`, `components.md:269`). |
| CA3140 and amplifier null wrappers. | Renesas supplies pinout and bounds; internal 5 kΩ legs, reference and offset coupling are inferred. | Output resistance, current and rail swing differ from the sheet; common null-port laws do not prove equivalent dies (`review-transcription.md:845`, `components.md:270`). |
| MC14007 MOS array. | TI CD4007UB documents the six-device pin diagram; Level 1 MOS parameters are generic. | External pin topology matches, but protection is omitted and input capacitance, geometry and dynamic charge are unqualified (`review-transcription.md:975`). |
| uPD4011C NAND and MC14069B inverter packages. | TI CD4011B and CD4069UB provide later logic proxies; internal buffers and MOS parameters are generic. | Truth tables and source pin correspondence do not establish the original charge, leakage, protection or power domains (`review-transcription.md:855`, `components.md:272`). |
| NEC uPC339 comparator. | The original identity is documented; TI LM339 supplies proxy context. The open-collector law is generic. | Delay, common-mode, recovery and hidden supply connections remain unqualified (`components.md:274`, `esp.md:56`). |
| Signal diodes and LEDs. | Korg documents the 1S1555 and GD4-203RD identities; the cards are generic. | Original junction charge, limits, noise and optical output are unfit (`components.md:266`, `components.md:267`). |
| HTV-P873-G35-201B photocoupler. | The service identity and external connections are documented; the light law and 20 ms state are generic. | No historical curves support speed, hysteresis, asymmetry or distortion (`review-transcription.md:1029`, `components.md:273`). |
| 2SC644R avalanche noise. | Korg documents the external transistor connections; a breakdown diode and seeded Gaussian current are generic. | Replay of chosen input bytes does not fit original noise statistics, spectrum or temperature (`review-transcription.md:1029`, `components.md:280`). |
| Regulators, transformer, rectifiers and fuse. | Korg documents external connections; modern LM340 and LM79 sheets provide context. Turns, losses, regulators and rectifier cards are generic. | The transformer disclosure was corrected, but reservoir headroom, historical device limits, dynamic loads and protection remain unqualified (`review-transcription.md:951`, `components.md:275`). |
| Added timing loss and numerical anchors. | These are inferred or generic simulation devices, absent from the source drawing. The modern Panasonic sheet supplies only loss context. | The 10 Ω VCO timing element and open-terminal anchors are disclosed, not source-authenticated parts; affected reset and storage behaviour needs checking (`review-transcription.md:846`, `review-transcription.md:1032`). |

The new builders should retain the corrected source connections and replace the
archive's experiment machinery with this project's typed parts, model checks and
runner. The old mains-powered assembly, solver tolerances, fixed chunks,
filesource noise, fitted diagnostics and calibration constants are not accepted
by this audit. The HP helper's direct complex-input finding was closed separately
(`review.md:2632`); that software fix does not clear the physical, calibration or
whole-voice failures preserved in the handover.
