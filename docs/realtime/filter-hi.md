# HI: the REV 1 filters and the early VCA from their own equations

Written 2026-11-08 for `docs/work/rt-filter-hi-2.md` (D109). The code is `crates/ms20/src/hi/rev1.rs`
(the blocks, the devices, the solve, the path), `hi/lin.rs` (a block's linear network and its
reduction) and `hi/up.rs` (the interpolator). Every part value, trim, pot law and device card is
read from `ms20-circuit` at `Build::REFERENCE_2026_11_06` and `Trims::REFERENCE_2026_11_06`, the
brief's default; the topology is each part's own nodes. Figures are in [fidelity.md](fidelity.md)
and [cost.md](cost.md).

## The three blocks

The path is solved as three blocks in turn each step, each one the transcription's parts with a
role given by hand:

1. **The high-pass** (`hp.md`): R100 and R104 into C15 at pin 5; the Korg35 IC9 (Mori's R1 to R6
   and Q1 to Q5); C26 from pin 4 into the PEAK network (R107, R106 beside C27, R92 beside VR19's
   upper half, its lower half to ground); the buffer's output at pin 7 into IC8.b with R99 and
   D9 and D10 across its feedback, C16 and R101 to ground; C14 to `hp_out`, which R108 and R109
   load. Inputs: `mixed`, IC12.a's output `hp_fc` and the shared rail `filter_negative`.
2. **The low-pass** (`lp.md`): its input `lp_input` is R108 from `hp_out` with R109 to ground;
   C28 from pin 5 to ground; the same Korg35 and output stage around IC10 and IC11.a, D20 and
   D21; `lp_out` loaded by R123 and R121 (the VCA's input). Inputs: `hp_out`, `lp_fc`, the rail.
3. **The VCA** (`vca.md`): R123 and R121 into Q19's collector; the base from `eg2_vca` through
   R125, R122 and R124; the emitter's R120 and C35 into IC11.b's summing node, R118 and C34 across
   it, C33, R119, the VOLUME pot's halves and the phones amplifier's R42 and R47 on SIGNAL OUT.

The filters' control voltages at pin 1 are IC12's outputs as an exact DC sum (`fc`): the summing
network (R91 or R129, R76 or R128, the depth pots and their resistors, R96 or R95) and IC12 as its
macromodel's linear part, giving `fc = a + b eg2_vcf + c to_vcf` with the constants recomputed when
a knob moves. IC12's output resistance, divided by its loop gain of about 4500, moves `fc` under
R1's load by about 2 uV; it is left out. The shared rail (R110 from -15 V, C25 to ground) is a
state of its own: its voltage follows `vn + R110 (i_hp + i_lp)` with the factor
`exp(-step / (R110 C25))` a step, `i_hp` and `i_lp` the currents the filters' R105, R115 and R6
take from it at the step before. Its time constant is 0.1 s, so the step's lag is 5e-5 of it.

The high-pass sees its output loaded by R108 and R109 but not by the low-pass core's current
through `lp_input`; the low-pass sees its output loaded by R123 and R121 but not by Q19. Both are
loads on an output held by its op-amp's feedback, so the neglected currents move those nodes by
parts in a million (the AC comparison below includes them and agrees within 0.005 dB).

## The KLM-307's VCA: the low-pass and the VCA as one block

On a build with the KLM-307's VCA (`Vca::Klm307`, `REFERENCE_2026_11_23`, the real-time default
since 2026-11-24) the path is two blocks, not three: the high-pass, then the low-pass and the VCA
solved together (`Klm307Stage`, `Block<12, 10, 5, 3>`). LP OUT is not a buffered node: IC11.a
drives it through C32, and the PEAK network (R127, VR22) takes its feedback from it. The VCA's
input divider (R38 3.3 kohm, R39 220 ohm) ends at Q3's collector, so Q3 shunts LP OUT inside the
PEAK loop. Leaving Q3's current out, as the early VCA's model leaves Q19's, moved the low-pass's
self-oscillation by 0.64 cent and 0.027 dB on 2026-11-23 (three times the early VCA's 0.009 dB,
because the divider is 3.52 kohm against 6.42 kohm); with it solved in the block the figures are
those of 2026-11-06 or better (`docs/work/reference-2026-11-23-vca-report.md`).

- **Network.** The low-pass's Korg35 as its own block builds it, then the VCA's linear parts
  (`KLM307_LINEAR`): R40 and C8 at Q3's emitter, IC-5 (its macromodel's linear part) with R41,
  C9 and R42 across it, C10 and R43 to VOLUME, the bases' network from EG2 (R47, R44, R48) and
  SIGNAL OUT's load (R42, R47). D15 is left out (its anode is INITIAL GAIN's open jack tip, as the
  early VCA's D22). Inputs: the constant, `hp_out`, `lp_fc`, the rail and `eg2_vca`; reads LP OUT,
  the rail current and SIGNAL OUT.
- **Controls.** The low-pass's six, then Q3's and Q4's `[vbe, vbc]`, the full Gummel-Poon
  equations with their charges, as Q19's; their analytic Jacobian is checked against central
  differences with the rest (`hi::rev1::tests`, EG2 at 5 V and 1 V).
- **Companion factors.** The low-pass's capacitors and charges at its prewarped factor, found on
  the joined network's own linearisation from HP OUT to LP OUT (so Q3's load counts); the VCA's
  at `2 / step`. Prewarping the VCA's too changed no guarded figure (measured), and would move its
  low-frequency corners; its roll-off is the trapezoidal rule's above about 5 kHz.
- **The period start** tracks the low-pass's limiting diodes (control 5), not the block's last
  control.

## A block's equations

Each block's nodes balance their currents, `G v = Bu u + Bh h + N y`:

- `G`: the resistors (each pot or trimmer as its two halves, as the lab writes them), the
  linearised devices' conductances and transconductances, and the op-amps' linear parts;
- `u`: the inputs, the constant 1 first (rails, bias currents, the linearised devices' operating
  currents);
- `h`: each capacitor's trapezoidal history: the current from its first terminal to its second is
  `g v - h` with `g = c C`, and after the step `h' = 2 g v - h`;
- `y`: the nonlinear devices' terminal currents, each with its charges' companions.

The capacitors are C15 or C28, C26 or C29, C27 or C30, C14 or C32, C16 or C31, the op-amp's
internal capacitor, the JFET's gate seen from pin 5 and Q5's collector junction (eight a filter);
C35, C34, C33 and IC11.b's internal capacitor in the VCA. Every node except the devices'
controlling voltages is eliminated once, when the block is built (`Lin::reduce`): with
`M = G^-1`, the controls are `p = Ap h + Bp u + K y(p)`, the capacitors' voltages
`Ac h + Bc u + Kc y` and the outputs `Ao h + Bo u + Ko y`. The device's series resistances (RB,
RC and RE; the JFET's 1 ohm contacts) are resistors to the kit's internal nodes, so the controls
are the junctions' own voltages and the reduction carries the resistances exactly.

**The nonlinear controls** (Newton's unknowns) are six in each Korg35 and two in the VCA:

| Device | Controls | Model |
|---|---|---|
| Q2, Q3 | `vbe`, `vbc` each | Gummel-Poon with its junction and transit charges, as ngspice (the kit's `BjtP`) |
| Q1 | its collector junction's voltage | the open-emitter transistor (`OpenEmitter`), below |
| D9 and D10 (D20 and D21) | the voltage across them | the pair (`DiodePair`), below |
| Q19 | `vbe`, `vbc` | Gummel-Poon with its charges (`BjtP`) |

Each charge `q(p)` becomes a current `c q - hq` with `hq' = 2 c q - hq`, inside `y`, so the
Jacobian `dy/dp` is the devices' conductances plus `c` times their capacitances. Newton's
equation is `F(p) = p - Ap h - Bp u - K y(p) = 0`, its Jacobian `I - K dy/dp`, which is dense
6 by 6 with each device's own 2 by 2 or 1 by 1 block (`Devices::BLOCKS`).

**Q1, the open emitter.** Mori's Q1 has its emitter open, so its emitter current is zero:
`(cbe - cbc) / qb + cbe / bf + gmin vbe = 0`, so `cbe = cbc bf / (bf + qb)` and the base current,
which leaves by the collector, is `is (e^(v / vt) - 1) (1 / br + 1 / (bf + qb)) + gmin v (2 - qb /
(bf + qb))` at the collector junction's voltage `v`, with `qb` the Early factor and the high
injection term from that `cbe`. Its emitter junction sits at `v + vt ln(bf / (bf + qb))`, so both
junctions' depletion and transit charges ride on `v`. Exact to the transistor
(`open_emitter_is_the_transistor_with_no_emitter_current`): the current within 1e-6, the charge
within 1e-5 (GMIN's microvolt shift of the emitter junction is left out of the charge).

**The limiting diodes.** D9 and D10 are one control: ngspice's diode at `v` less the same at
`-v` (with its cubic below `-3 n vt` and GMIN), and its depletion charge at the default
`m = 1/2` through one square root (`pair_matches_two_kit_diodes`, within 1e-12). Their 1 ohm
series resistance is left out: they carry about 10 uA, so it drops 10 uV beside the junction's
0.3 to 0.5 V.

## What is linearised, and why it is safe

- **The buffer, Q4 and Q5,** at the circuit's operating point (the kit's, found once from the
  same parts): each output `y0 + J (v - v0)` as transconductances and a constant current. Pin 5
  carries millivolts (the drive reaches it through R100 and R104, 1 in 426, and the PEAK loop
  through R106 and R107, 1 in 26), around a follower whose loop gain is about 3000, so its
  operating point does not move. The JFET's gate charges are a capacitance from pin 5 to ground,
  each at its operating point's value times one less how far its other terminal follows the gate
  at DC through the buffer (`Cgs (1 - 0.9997) + Cgd (1 + 0.002)`, about 2.1 pF): their terminals'
  nodes are low impedance, and as capacitors there they would add modes the trapezoidal rule
  rings at. Q5's collector junction charge (4.2 pF) is kept as a capacitor between its base and
  collector: ngspice moves HP 8 PEAK 7's resonance by 0.54 cent without it. Its emitter
  junction's (50 pF on a node held by 3.3 kohm, a pole near 1 MHz) moves nothing in the band
  (0.00 cent in the same ngspice test) and is left out. The AC comparison holds the whole
  small-signal result.
- **The op-amps** (IC8.b, IC11.a, IC11.b, IC12): the lab's macromodel's linear part, its input
  stage `imax tanh(gm vd / imax)` taken as `gm vd`, its internal pole, its 75 ohm output and its
  bias currents exact; its clamps, which are exactly zero more than 0.2 V inside the rails, left
  out. At the drives tested the input difference is millivolts against the `tanh`'s 55 mV scale.
- **D22,** whose anode is J22's open tip: it carries no current and its charge has no path; left
  out.

## The solve

- **Discretisation:** the trapezoidal rule (the bilinear map), as ngspice's trapezoidal method
  (the lab's benches use Gear order 2 at microsecond steps; at those steps either is the circuit).
  It preserves the resonance's energy, where Gear's damping would lower its peak.
- **Prewarping,** as the CA-72's filter: the rule maps the circuit's frequency `w` to
  `(2 / step) atan(w step / 2)`; each filter's companion factor is `w0 / tan(w0 step / 2)` instead
  of `2 / step`, so `w0` maps to itself. `w0` is the filter's small-signal feature at its
  operating point between 20 Hz and 20 kHz (its resonance where the peak stands 3 dB over the
  passband, otherwise its -3 dB corner, `rev1::feature`), found on the block's own linearisation
  and mapped back through the bilinear map, which is exact for the rule. Where PEAK makes the
  filter oscillate by itself (a pole pair of its linearisation growing, in the band), `w0` is
  that pair's frequency instead, as the oscillation is what is heard. It is recomputed when a
  knob moves (`Rev1::set_panel`), not under EG2's or the MG's modulation, which see the rule's
  warping about the knob's `w0`. The VCA keeps `2 / step`.
- **Newton:** the analytic Jacobian (`analytic_jacobians_match_central_differences`: 2.8e-10 of
  each row's largest entry, at the operating point and every control moved 20 mV, PEAK 10); a step
  starts from the line through the last two solutions, from the last solution, or from one
  oscillation period back (the period from the limiting diodes' control crossing its mean, steady
  within 5 %, the history interpolated by a cubic through four steps), whichever guessed best at
  the step before: a filter oscillating near 33 kHz, under six samples a period, then solves in
  1.17 iterations instead of 6 (cost.md, the optimisation round); each update at
  most 0.1 V; converged when the update is under 1e-5 V, then the outputs and charges taken to
  first order from the last evaluation (the remaining error is about the update's square over
  `2 n vt`, 2e-9 V). The tolerance study (`newton_tolerance_changes_nothing_measurable`) holds the
  outputs within 3e-7 of a solve converged to 1e-12 V. The cap is 40 iterations; every test
  requires that no solve reaches it.
- **Rate:** four times the host's (192 kHz at 48 kHz). At eight times the warping that
  prewarping does not remove (away from `w0`, and under modulation) falls about four times; the
  cost doubles ([cost.md](cost.md)).
- **The production path** (`rev1::Path`): the host's samples upsampled by two stages of
  `hi::up::Up2` (zero stuffing and the kit decimator's own specification: pass band to 0.21 of
  the higher rate, stop band from 0.29, 100 dB), the blocks at the high rate, SIGNAL OUT decimated
  by two of the kit's `over::Half`. The kit has no interpolator at the pinned revision.

## Changing the panel

`Rev1::set_panel` rebuilds the blocks from the new parts (a PEAK or VOLUME pot changes `G`; a
CUTOFF pot or trim changes `fc`'s constants and the prewarping) and keeps the states: each
capacitor's and charge's history becomes the same voltage and current at the new companion
factor (from its last two histories, `h_n = 2 g v_n - h_(n-1)`). It finds the operating point
again and allocates, so it is not yet for the audio thread.

## Twice the rate: the exponential integrator (rt-filter-disc, measured and not adopted)

`hi::exp::ExpBlock` (`Options { disc: Disc::Exponential }`). Each junction's output is split
about the operating point `p0`: `y(p) = y0 + G (p - p0) + T C dp/dt + r(p)`, `G` its static
conductance and `C` each charge's own capacitance there, `T` how a charge's current enters the
outputs. `G` (as transconductances) and `C` (as capacitors across each control) join the linear
network, which becomes a state space in all its capacitors' voltages (`Lin::continuous`: each
capacitor a voltage source for the node equations; parallel capacitors one state):
`x' = A x + Bu u + E r`, `p = Cp x + Dp u + Fp r`. Over a step `h`, with the signal input a cubic
`L_k` through the samples at -1, 0, 1 and 2 steps and the remainder a line between the step's
ends, `x(h) = e^(A h) x(0) + sum_k G_k u_k + h (phi_1 - phi_2) E r(0) + h phi_2 E r(h)`, where
`G_k = h sum_m c_km m! phi_(m+1)(A h)` for `L_k = sum_m c_km s^m`, the held inputs take
`h phi_1`, and `e^(A h)` and `phi_1` to `phi_4` come from one exponential of an augmented matrix
(`hi::expm`, a Taylor series with scaling and squaring). Newton solves
`p = Cp x(h) + Dp u + Fp r(h)` for `p` as before, its Jacobian `I - (Cp h phi_2 E + Fp) dr/dp`.
The remainder's charge part keeps the devices' trapezoidal companions less the capacitance moved
into the network (its own history `hl`). Without that capacitance in the network the block was
unstable at LP 7 PEAK 7 (the linearised step's spectral radius 1.023). Its measured figures and
why it is not adopted are in [cost.md](cost.md#hi-rev-1-discretisations-for-twice-the-rate-rt-filter-disc-d112).
