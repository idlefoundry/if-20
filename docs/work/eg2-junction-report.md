# EG2's CMOS node: the CD4007's channel-pad junctions (D99)

Correction, 2026-11-09 (D121, A30): the source claim below is withdrawn. The
MC14007 input capacitance is a gate with protection and does not derive the
channel-pad junction charge. The retained 2.5 pF and the tested 1.25 to 3.75 pF
interval are assumptions, not a sheet typical or range. Pins 5 and 9 have an
NMOS diffusion junction to VSS; their VDD diode is a modelling choice. The runs
below remain historical convergence evidence. Terminal capacitance measured
at the EG2 operating voltages is needed to settle the value.


The owner, 2026-11-07: "finish EG2 chip issue before moving on to the real-time model."

## The problem

The joined control-and-oscillator fixture at L3 (D62) collapsed at 0.578052 ms. D68 traced the first
step loss to IC23.c's output charge and the first Newton failure to IC22's clamps and its pins 5 and 9
node; D72 measured that node, at the frozen bias, as 6 pS and exactly zero capacitance: when both
adjoining channels cut off, nothing in the CD4007 card holds charge there. D72's instruction: source a
junction or body charge before any change, never choose one to make convergence pass.

## The source

On a 4007 the drain and source pins are diffusions: n+ in the p-well (to VSS) and p+ in the substrate
(to VDD), each a junction with capacitance. The card already places two diodes on each of those pads
(`_PROTECT`, to vp and vn) but gives them CJO = 0. ON Semiconductor's MC14007UB/D (cached, page 3) gives
an input pin's capacitance as 5.0 pF typical, 7.5 pF maximum, for a pad of gate plus two junctions.
Taken as two equal junctions: **2.5 pF per junction**, the sheet's typical; its range, 1.25 to 3.75 pF,
is tested below. The input pins keep their protection diodes without charge: the card's `cin` (10 pF)
already holds their capacitance (a first version charged them too; `cd4007_15v_thresholds...`
caught it, measuring 13.1 pF).

The change: `Cmos::junction_c`, 2.5 pF on CD4007 only (CD4069 and CD4011 keep 0, so their decks keep
their bytes); a `CD4007_JUNCTION` diode card on the nine channel pads. It is the drawn circuit's device
model, not a departure from the drawing, so every build has it.

## What it does (Linux workstation, ngspice 47, `scripts/ngspice.sh`)

- **The retained failing deck** (`~/.cache/ms20-chain-joined/native/joined-L3`), unchanged, reproduces the
  collapse at 0.000578052 s. With the first version (every pad's diodes charged, inputs included) at
  1.25, 2.5 and 3.75 pF it runs the full 0.3 s (150 s of analysis); at the final placement (channel pads only), freshly prepared, it runs the full
  0.3 s at 1.25, 2.5 and 3.75 pF.
- **The fixture's own checks** (`examples/chain_joined.rs` prepare, validate and compare; run records
  by `record.py`): control-L3, joined-L3 and split-L3 all complete and pass readiness (start guards, the
  held key, steady periods). The joined-against-split comparison: the control group (EG1 and EG2
  envelopes) passes, timings within 0.04 % against 0.1 %; the oscillator group keeps harmonics within
  0.07 dB (0.1 dB) but misses on periods, 287 and 283 ppm against 58, and residual, -21 dB against -55.
  That is D58's oscillator period finding (106 and 349 ppm at L1), which D59 and D60 traced to the two
  runs' different start-up paths; it does not involve EG2.
- **EG2 against the hardware reference** (`eg2_times`, the takes' note patterns; `compare_eg2*.py`):
  unchanged. Diagnostic A, B and C (HOLD 0.155) give the same levels and times as before the change to
  the millisecond (B: 0, 0.46, 0.49, 0.14, 0.07, 0.95, 0.14 of the swing at each start; the reference 0,
  0.51, 0.54, 0.16, 0.09, 0.91, 0.14); the ENV takes' attack, decay and release likewise. EG1 at mark 0
  (the same chip): unchanged.
- **The whole voice at L1** (D58) already completed; it now carries the junctions too and was not
  rerun here.

## What is left

The fixture's oscillator period comparison (D58 to D60) is open and is not EG2's. The cure rests on the
sheet's typical capacitance, not a measurement of the original chips; it is the smallest sourced charge,
and the run completes across the sheet's range, so it does not hang on the value.

Evidence: `eg2-junction-evidence/` (fixtures, run records, validations, comparison, the EG comparisons,
the native files' hashes). The native decks, logs and rawfiles are in the Linux workstation's
`~/.cache/k2b-work/eg2fix/`.
