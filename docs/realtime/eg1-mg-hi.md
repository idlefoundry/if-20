# EG1 and the MG in real time (HI)

The derivation behind `crates/ms20/src/hi/eg1.rs`, `hi/mg.rs` and `hi/mg_prep.rs` (worker brief
`docs/work/rt-voice-eg1-mg.md`; figures and cost in `docs/work/rt-voice-eg1-mg-report.md`). Every
resistor, capacitor, pot track, rail and device card comes from `ms20-circuit` through
`Calibration::parts`; the panel reaches the models as electrical fractions through the build's
laws (`Calibration::panel`). Nothing is fitted to ngspice.

## EG1

**The circuit** (`circuit::eg1`). The S-trigger (5 V idle, 0 V held in the bench) reaches Q20's
base through D24, D23, R157 and R156; with no key Q20 conducts, with a key it is off and R155 lifts
its collector. The collector charges C39 through VR27 (DELAY) and R194; D25 returns C39's charge
when Q20 turns on. The terminal between VR27 and R194 reaches IC19's first inverter through R167;
the second inverter's output, `control`, feeds back through R166 (a Schmitt trigger of two
unbuffered inverters). `control` drives IC19's third pair: high, its N-channel discharges C38
(`env`) through VR28 (ATTACK); low, its P-channel charges C38 towards R159 and R160's 10 V through
VR29 (RELEASE). IC18.a buffers `env`; IC18.b inverts it (R163, R162); the KLM-128 branches give
`eg1_vco` (R1, R2), EG1 OUT `eg1_j12` (R19, R18 to +15 V) and `eg1_mvca` (R20, R21). EG1's
contour is `env` falling from 10 V to 0 V; EG1 OUT rises from 0 to 5 V.

**Q20** is a one-port at its collector in each key state: the current the collector node takes
at each collector voltage, tabulated (10 mV, cubic Hermite) from the trigger network's DC solve
(`vco_prep::Net`: Gummel-Poon with its terminal resistances and ngspice's substrate GMIN, both
diodes) at the trigger's two levels. The key state changes where the trigger crosses the level
that puts the unloaded collector at half the rail (3.7227 V for the bench's levels), located
within the sample on the trigger's linear segment. Its charge (storage and the Miller capacitance
through R157) is left out: ngspice's collector rises about 3 us later at a key press and falls
over some 10 us at a release (the recorded shortfall below).

**The delay network.** C39 (`y`) by Heun's rule: its time constants are 22 ms and more. The
terminal depends on the network only through the drive `z = k_y y + k_t control + k_g gate`
(R194, R167, R166 and the gate's protection resistor eliminated); its map `x(z)` through VR27,
D25 (junction law with RS and GMIN) and Q20's one-port is solved by a two-unknown Newton (D25's
junction voltage and the collector) with SPICE-like junction limiting, and read on its tangent
while the drive stays within a span set by the map's curvature (error under 0.1 uV; nearly
straight with D25 reversed and Q20 off). The first inverter's gate sits behind the protection
resistor (1 kohm) on the input capacitance (10 pF): `Cin dg/dt = (pin - g)/Rprot - g/Rleak`,
9.1 us with R167 and R166, solved by backward Euler over whole samples (where it follows its
quasi-static value, whose lag backward Euler gives exactly on a ramp) and by the trapezoidal rule
over 16 sub-steps where the gate moves more than 20 mV or `control` more than 50 mV in a sample
(the events). `control` is the two inverters' DC transfer from their square-law channels
(level-1, KP 0.36 mA/V2, VTO 1.5 V, LAMBDA 0.01; the kit's `MosP` equations, checked equal),
tabulated at 1 mV with exact slopes. The transfer is soft: `control` is 0.2 V at a gate of 7.0 V
and 1.24 V at the rising fold (7.43 V, where its slope reaches R166/R167 + 1 = 11), so the
Schmitt trigger's fold and its slow passage come from the transfer and the gate's time constant,
not from a threshold. An event is the gate crossing half the rail (where `control` does).

**The envelope.** C38 by fourth-order Runge-Kutta, or Heun's rule where a step is under 0.3 % of
env's local time constant (local error under 5e-9 of the swing), sub-stepped at a sixteenth of
the fastest time constant (the channel's on-resistance with the shorter series track). Each
evaluation solves each conducting channel's current with its series resistance by Newton
(started on its slopes from the last solve): the N-channel through VR28, the P-channel from the
reference's Thevenin source (10 V, 667 ohm) through VR29. The leakages ngspice adds stay in:
IC18.a's input bias (65 pA) and GMIN across the four junctions on `env`. `control` goes linearly
within a sample, or steps at the event.

**The outputs** are affine in `env`, from the output network's DC solve (both TL082 macromodels,
every branch), checked affine to 1 nV. IC18.a and IC18.b lag `env` by their closed-loop time
constants (the macromodel's pole: 53 ns, and 93 ns with IC18.b's noise gain), applied at env's
slope: at ATTACK 0 that is 1.1 mV on `eg1_negative`. Each jack node's source resistance comes from
the same solve (`Node::r`, `Node::loaded`).

## The MG

**The circuit** (`circuit::mg`). IC14 integrates the current that the square (IC15.a) drives
through R147, VR25 (FREQ) and R154 to the JFET node, then through Q17 or Q18 and one side of VR26
(WAVE) into C22. IC15.b inverts the square; each JFET's gate follows the square or its inverse
through 10 Mohm. IC15.a compares the triangle (through R149) with the square (R150). `mg_pulse`
is the square through D14, R145 and R146; LED1 loads IC15.b.

**Between switchings** every node but the triangle stands still, so the triangle ramps at
`s0 + s1 tri` (`s1` from IC14's finite gain and the Schmitt input's load, a few hundredths per
second), integrated exactly each sample (`expm1`). The slope comes from the reduced network's DC
solve (IC14 and C22 replaced by the triangle and the virtual earth held): the current into the
summing node through both sides of VR26, less IC14's bias current, over C22 (1 + 1/a0). The
square, inverse and pulse are affine in the triangle along the ramp, and follow a branch table
over the last 0.3 V before the switch (24 points, quartic in distance, the last a microvolt from
the start) where the Schmitt input's approach to zero lets IC15.a's output sag.

**Each switching** is an event, timed within the sample where the ramp reaches the transition's
start: 20 us (at the ramp's slope) before the static branch's fold, found by continuing the DC
solve along the branch (`Net::dc_continue`, `Net::dc_try` probing the fold with a 40-iteration
cap). From the start the device-level transient (`vco_prep::Transient`, Gear 2, the full network:
both JFETs with their junction charges and gate conduction, all three op-amp macromodels, D14,
LED1) runs 512 us; its triangle (as a residual from the new ramp's line), square, inverse and
pulse are tabulated (0.5 us to 96 us, then 4 us), and the new ramp starts at the line's
`start + offset`. The transition's effect on the triangle runs from 0.4 mV (triangle wave, slow)
to 0.73 V (the sawtooth's reset at FREQ 10), so it cannot be a jump.

**The grid.** Preparing one panel takes about 40 ms (both states); a panel change on the audio
thread cannot. So the MG is prepared once a process (`Grid::shared`, keyed by the build's FREQ law
and the MG's parts) at FREQ's eleven marks (the build's law: on 2026-11-23 the measured fractions,
on 2026-11-06 tenths) by 21 WAVE positions (tenths, with 0.005, 0.01, 0.02, 0.035, 0.05 and their
mirrors towards the sawtooth ends), on up to eight threads (about 1 to 3 s on the Linux workstation, loaded).
A panel interpolates bilinearly: the slope as the rate chain's and VR26's exact resistances
`-q share / (C (Rth + R154 + Ron + Rpath))` with a prepared correction `vx` (the gate currents' and
the JFET's share, as a voltage, smooth across the grid), the rest directly, the transitions'
offsets and residuals scaled by the two slopes' magnitudes. The marks the tests check are grid
points; between them the interpolation is measured (report).

**The reference** is the lab's MG deck with `reltol=1e-6` and a maximum step of a
ten-thousandth of the period (2 to 100 us). At FREQ 0 WAVE 0 the cap is 20 us so the solver
resolves the Schmitt knee on the short falling ramp. At the default tolerances the turning
levels wander by 0.6 mV from cycle to cycle. At a two-thousandth of the period FREQ 5 WAVE 5
came out 0.08 % long (with 10 us it agrees with finer runs to 0.0002 %).
