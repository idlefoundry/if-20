# The 2SK30A switching cards

All files in this directory were made on omarchy with ngspice 47 on
2026-10-07. The task starts from merge 198ed59, incorporating convergence
commit 203d200. No source was downloaded. The Toshiba sheet is the cached
`~/.cache/ms20-sources/2SK30A.pdf`, a three-page 1997-04-10 2SK30ATM sheet.

## The original collapses

`prepare.py before` copies the exact historical decks and adds only saved
terminal voltages and JFET currents. All three reproduce their original
failure time and accepted-point count, so observing them does not move the
failure. The options, parts, key events, trims and analyses are unchanged.
Each directory retains the deck, source path, simulator log, `measures.json`
and the final 24 accepted samples of each observed JFET in CSV form.
Native binary rawfiles remain locally and are ignored.

| Deck | Last accepted time | Accepted points | Named device | Gate contact |
|---|---|---|---|---|
| L2 driven low-pass | 231.021561296756 ms | 302861 | Keyboard J23 | Released, 0 V. |
| D28 gate | 22.309937626152 us | 111 | Sample-and-hold F1 | Previous key held, 5 V. |
| D29 gate | 5.320112691679 ms | 2710 | VCO1 Q5 | Previous key held, 5 V. |

Every log reports an attempted step of 2.5e-18 s. Their last accepted
steps are respectively 0.156208380 ps, 0.824717783 ps and 278.411975 ps.
The L2 key begins release at 190.014 ms and completes it at 190.024 ms,
40.997561 ms before failure; there is no key event at 231 ms. Neither
early failure reaches the previous key's release at 20 ms.

Currents below are ngspice's signed currents entering each named terminal;
they include displacement current and its numerical minimum conductance.
The gate-to-source and gate-to-drain voltages are intrinsic device values.
Before the revision they also equal the external terminal differences.

| Named device | Drain / gate / source, V | VGS / VGD, V | Drain / gate / source current |
|---|---|---|---|
| J23 at L2 failure | -0.000037530 / -5.069749765 / 4.191845306 | -9.261595070 / -5.069712234 | 5.136556 / -14.408151 / 9.271595 pA. |
| F1 at D28 failure | 0.006600876 / 0.008614858 / 0.006600873 | 0.002013985 / 0.002013983 | 9.994369 pA / 3.686427 fA / -9.998056 pA. |
| Q5 at D29 failure | 8.993221559 / 0 / 0.853296590 | -0.853296590 / -8.993221559 | 20.567027 uA / -9.730723 pA / -20.567018 uA. |

Over the final microsecond, J23's gate changes by only 0.154330 nV;
the maximum adjacent-point gate slope is 0.011372 V/s, computed across
very small accepted steps. F1's gate changes by 0.064995 pV with a maximum
0.005057 V/s slope. Q5's gate is exactly grounded and its slope is zero.
J23 and Q5 are reverse biased at both gate junctions. F1 is only 2.014 mV
forward biased and has femtoampere gate current. The saved trajectories
show no strong forward-gate conduction or abrupt gate movement explaining
the collapse. A device named in the diagnostic is not proof of its cause.

## What the sheet can establish

Page 1 specifies gate-leakage magnitude at most 1 nA at VGS -30 V,
VDS 0 and TA 25 C. It gives no typical leakage or forward-gate curve.
IS 1e-14 A per junction therefore remains a GS assumption, now tested
against that independent DS ceiling and with a separate forward-law
assumption regression. The cached ngspice manual, section 7.4.4, lists
no adjustable emission coefficient for level 1; that law fixes it at one.
Adding `N` would not qualify or revise this model correctly.

Page 2 gives an unranked typical low-voltage drain-current family, at
25 C. The zero-gate curve reaches about 2.8 mA; at 0.4 and 0.8 V its
current is roughly 1.1 to 1.3 mA and 1.7 to 1.9 mA. Those are total
channel characteristics, not separate contact-resistance specifications.
The sample is neither the nominal O nor nominal GR card. Channel beta,
cutoff voltage, non-square-law shape and contact resistance all affect
the curves, so they cannot uniquely identify RD and RS for these cards.
The dashed RS 1, 2, 5 and 10 kOhm load lines in the adjacent ID versus
VGS graph are external source resistors, not the die's ohmic resistance.

The one revision uses GS RD 1 ohm and RS 1 ohm for both 2SK30A cards.
It represents finite contacts with a small change to the already qualified
channel anchors. It is not described as DS or DC and is not a fit to a
failed transient. Independent electrical tests measure each external-to-
intrinsic drop divided by terminal current against literal 1 ohm targets.
The sheet's IDSS, cutoff, admittance and capacitance checks are retained.
Other device cards, including 2SK94, are unchanged.

The sheet also supplies breakdown, noise and power/temperature limits;
these are not added to this bounded switching-card task and are not newly
claimed. A leakage ceiling does not establish avalanche or noise behaviour.

## Reproduction

Run `python3 docs/work/jfet/prepare.py before` to recreate the observed
original decks. From each run directory, use
`../../../../scripts/ngspice.sh -b -o ngspice.log circuit.cir` under
`ionice -c3`; the wrapper supplies nice 19, machine-wide slots and the
shared timing lock. Builds use this worktree's `target`, offline Cargo
and `CARGO_BUILD_JOBS=4`. Run `measure.py` with run-directory arguments
to regenerate finite-input summaries and CSV tails. Its full-coverage
field classifies short runs as failures; a zero simulator exit is insufficient.

For the revision, `prepare.py after` takes a generated device-test deck
as its second argument, copying exactly its two qualified model cards.
`revised-cards.cir` retains those cards. No historical deck is overwritten.
