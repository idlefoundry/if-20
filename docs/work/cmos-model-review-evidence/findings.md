# Detailed findings of the offline CMOS source/model review

Parent 74aeb60; Linux workstation; no simulator, build, download or model change. Labels:
SHEET (hash-pinned source page, rendered and read whole), VECTOR (coordinates read
from the same PDF's content stream by `pdf_paths.py` and `fig34_curves.py`), CODE
(repository or cached ngspice 47 source), CALC (`offline_constraints.py`, tested by
`test_offline.py`), RETAINED (committed D74 evidence). Provenance is in `provenance.md`.

## 1. Source-target semantics

Read whole: MC14007UB/D pages 1 to 5, MC14069UB/D pages 1 to 3, CD4007UB pages 1 and 2,
CD4069UB page 8. Pages 6 and 7 (MC14007) and 4 to 6 (MC14069) are package and legal pages;
MC14069 has no output-current figures.

Confirmed protocol readings (SHEET): VIL/VIH at VO 0.9/0.1 VDD; near-rail drive at 0.4,
0.5 and 1.5 V from the rail; extra source point at VDD 5 V, VOH 2.5 V; Cin at Vin 0 with no
frequency; IDD per package; switching for the device "connected as an inverter" (MC14007
note 5), CL 50 pF, 20 ns edges (MC14007 figure 5, MC14069 figure 3). The array topology
in `models.rs` matches MC14007 figure 2 pin for pin, bulks P to 14 and N to 7 (page 2 note).
No condition, polarity or topology error was found in the hard limits.

Kinds of number on these pages, kept apart:
- Hard limits (min/max at 25 C): manufacturer test limits. The protocol gates them unchanged.
- Typical table entries: note 2 says "not to be used for design purposes but ... an
  indication of the IC's potential performance"; the last page says typicals "can and do
  vary". They are one significant figure in places (1.0, 2.5, 10 mA) and VIL/VIH typicals are
  exact fractions 0.45/0.55 of VDD at all three supplies, an idealization (section 2).
- Typical curves (MC14007 figures 3 and 4): "not guarantees, but design aids".
- Switching typicals are rounded evaluations of the printed formulas: MC14069 5 V edge is
  1.35 x 50 + 33 = 100.5 ns, printed 100; MC14007 5 V tPLH is 110 ns by formula, 60 in the
  table (already recorded). The protocol's 0.5 ns interval sits exactly at formula rounding.
- Our reproduction intervals (half the last printed digit) are a choice of ours, as the lead
  review already says; nothing in the sheets supports reading typicals to that precision.

Omissions and mismatches in the frozen protocol (record only; protocol unchanged):
1. MC14007 page 4 figures 3 and 4 (typical source and sink curves at VGS 5, 10, 15 V and
   three temperatures) were not used. VECTOR, 25 C curves, at the table's conditions:
   sink 1.303 mA at 0.4 V (table 1.0), 3.104 at 0.5 V (2.5), 12.906 at 1.5 V (10);
   source 0.764 at 0.4 V (1.0), 2.345 at 0.5 V (2.5), 8.46 or 9.47 at 1.5 V (10; two
   coincident drawn curves, label ambiguous), 3.922 at 2.5 V (5.0). Figure/table ratios run
   0.76 to 1.30. Every drawn curve starts 0.06 to 0.43 mA off the grid origin, a drafting
   offset, so graph reading below about 0.5 mA is uncertain by that much.
2. The same figures show sink and source unequal (5 V saturation: sink 3.43, source 4.66 mA;
   near rail the sink is 1.7 times the source). The table's symmetric typicals, and the
   candidate's identical N and P, are therefore not a property the sheet supports throughout.
   The switching table agrees: MC14007 5 V rise 90 ns and fall 75 ns. A card with identical
   N and P gives rise equal to fall (RETAINED: 85.82 and 85.82 ns), so both 1 ns typical
   intervals can never pass together, whatever KP, Cin or load.
3. The typical VIL/VIH gates are implemented one-sided (output at the typical VIL input must be
   at least 0.9 VDD; RETAINED gate bounds [4.5, 5], [9, 10], [13.5, 15]), not as printed-
   precision intervals. That is a defensible reading; it is stated here because it decides
   the threshold constraint in section 2.
4. The dynamic-current formulas imply per-gate switched capacitance C = I/(V f) of 140,
   140 and 146.7 pF for MC14007 and 60 pF for MC14069 at CL 50 pF (CALC), i.e. 90 against
   10 pF beyond the load on the same process; note 4's k (0.003, 0.002) is 3 and 2 times a pure
   C V f. Crossover current dominates; no capacitance follows.

## 2. Channel law (CODE `models.rs` 139-147: NMOS/PMOS LEVEL 1, W = L = 1 um, VTO
1.5 V, KP, LAMBDA 0.01, TOX 100 nm, no GAMMA, RS, RD, CJ or overlap charge)

- The lead's bound is correct as stated (CALC): ratio of the 15 V to 5 V near-rail current
  is 21.375/1.92 = 11.1328125 at zero threshold and lambda, rises monotonically with
  threshold and with lambda; MC14007 allows at most 11.0526316, MC14069 10.1142857. My
  arithmetic reproduces the retained native candidate drive within 1e-4 relative and the
  baseline transfer output (8.52483 V at 4.5 V input, 10 V) within 2 mV.
- The bound is narrower than "retuning the channel": MOS1's own series resistance escapes
  it. With RS (or RD) added, a two-dimensional family meets all three MC14007 typical near-rail
  intervals: threshold 0 to 2.52 V with RS 13 to 93 ohm (RD: 0 to 2.74 V, 16 to 102 ohm);
  575 of those grid points also meet the 5 V mid-swing source point. MC14069 has a narrow
  family (1.52 to 1.78 V, 70 to 79 ohm) and none meeting its mid point with RS. Three anchors
  cannot identify three parameters with no check left: this is a fit, not identification.
- The TI CD4007UB typical-current ratio (6.8/1 = 6.8) also falls below 11.13. That
  supports a broader typical-model mismatch. The MC ratios of separately specified minima
  (6.67 at 25 C, 6.56 at -55 C, 6.67 at 125 C) are not measured ratios of one device: a
  model can exceed one minimum by more than another. They cannot establish a channel-law
  contradiction or rule out a misprint. The frozen candidate meets all hard limits.
- Typical transfer: for identical N and P with lambda 0, the output at 0.45 VDD reaches
  0.9 VDD only if the threshold is at least 1.043, 2.086 and 3.129 V at 5, 10 and 15 V
  (lambda 0.01: 1.082, 2.237, 3.456 V); exact 0.45/0.55 fractions need a threshold that scales
  with VDD. No pair of N and P members of the drive-fitting RS or RD families (lambda 0.01,
  grid 0.02 V by 1 ohm) meets the one-sided 10 and 15 V transfer gates (CALC: zero feasible
  pairs of 3349 and 3539 members). Each member uses the midpoint of its allowed beta
  interval, lambda is fixed at 0.01, thresholds/resistances are on a finite grid, and RS
  and RD families are evaluated separately. This excludes only the tested combinations,
  not all beta values, continuous parameters, mixed RS/RD or general MOS1 networks.
  TI CD4069UB figure 1 (min/max transfer) spans several volts of switching input at
  15 V, which is the scale of real spread around such typicals (proxy evidence).
- Independent N/P parameters: supported qualitatively by figures 3/4 and rise/fall, not
  identified (no separate N and P table entries). Body bias: every sheet test has the source on
  its rail, so GAMMA/PHI are completely unconstrained by the cached data. Loading: the protocol
  measures forced-output currents and unloaded transfer; loading cannot explain the near-rail
  ratio. Switching: rise/fall/delay depend on N/P strength, input edge and crossover; candidate
  asymmetric timing cannot be reproduced by the symmetric card alone. This does not
  attribute every timing miss or the joined collapse to a unique physical cause.
- Not concluded: that all MOS1 networks fail, that a higher-level model (MOS2/3 or BSIM) would
  be physical, or that vintage Motorola die behave like the 2014 sheet.

## 3. Terminal charge at IC22 pins 5/9

- CODE `eg2.rs` 160-180: pin 5 (decay N drain) and pin 9 (attack N source) form `shared`;
  pin 4 is `decay_source`, pin 11 (attack P source) `attack_terminal`, pin 12 `env`. At D72's
  frozen bias (RETAINED `eg2-node-qualification-evidence/fixture.json`: shared 3.331, decay
  source 4.928, attack terminal 7.843, env 0.531 V) the effective sources sit off their bulk
  rails by about 3.3 V (decay N, source at `shared`), 0.5 V (attack N, source at `env`) and
  7.2 V (attack P, below the 15 V bulk). The card's GAMMA 0 removes body effect exactly where
  IC22 operates; a real p-well device's nonzero, unquantified body effect raises those
  thresholds and would, if anything, deepen the cutoff the lead addendum classified with GAMMA 0.
- CODE cached ngspice 47 (`mos1load.c` 430-446; rehashed): reverse-biased MOS1 bulk junctions
  contribute exactly CKTgmin each; the four pad diodes likewise. The D72 conductance
  6.000033803e-12 S is six gmin terms (1e-12 S default) plus 3.4e-17 S: a simulator
  regularization, not a device leakage. The zero AC capacitance follows from CJ 0, CJO 0 and the
  cutoff Meyer partition; intrinsic oxide charge at W = L = 1 um, TOX 100 nm is 0.345 fF.
- What sources constrain: Cin (5.0 typical, 7.5 maximum pF) belongs to gate inputs at Vin 0,
  with pad, protection and package included; pins 5/9 are diffusion terminals with no stated
  capacitance or leakage beyond package IDD (0.25 to 1 uA maximum). TI CD4007UB figure 1 shows
  each such terminal carrying D1 (N+ to P-well) and, on TI's die, an R2 15 to 30 ohm / D2
  network, with no capacitance. MC14007 page 1 says two outputs lack ESD protection, unnamed.
  Switching intercept/slope ratios give 10 to 117 pF "equivalent" values varying with edge,
  direction and supply (CALC), which shows they are not a pad capacitor.
- Supported correction: none with a value. The sources support the existence of a junction to
  VSS on pins 5 and 9 and of body effect; neither magnitude nor protection topology on those two
  pins is identified. Adding a generic value would be an explicit assumption, not data.

## 4. Typical-anchor reproduction

Exact reproduction is not physically warranted: the sheet labels typicals as indications, its
own drawn figures differ from its table by -24 to +30 percent at the same conditions, and its
switching typicals are formula roundings with one 50 ns table/formula conflict. Vector extraction
measures the drawing exactly, not the underlying silicon; drafting offsets and ambiguous labels
limit its physical precision. The finite model search supplies no general impossibility proof.
D74's verdict under its frozen
protocol stands as recorded; this review does not re-score it.
