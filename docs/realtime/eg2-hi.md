# EG2's HI contour and hybrid event model

This derivation accompanies the dedicated candidate in `hi/eg2_hybrid.rs`. It does not
declare the complete envelope accepted. The accepted contour core is `RateTiming` in
`hi/eg2.rs`; fidelity and cost remain separately measured gates.

## Data and boundary

Every resistor, capacitor, rail, electrical control fraction and device card comes from
`ms20-circuit::circuit::parts_with` for EG2. The referenced CD4069 and CD4007 have identical
DC square-law parameters in the current cards; their capacitances differ. No part or trim
is changed. Shared MOS and Gummel-Poon *device equations* prepare the transfer data; no
shared network, operating-point engine, transient stepper or retry enters this model.

The S-trigger boundary is linear between supplied knots. Q22 changes state when it crosses
the prepared DC midpoint threshold. Both directions are located fractionally in the host
interval. The approximation discards Q22's saturation-storage transient; the fine bench
measures its event offset individually instead of hiding it in an aligned waveform.

## Pulse memory, C43

Write q = V(ac) - V(collector). With Q22's selected Thevenin source Vt and resistance Rt,
the algebraic diode/resistor network obeys:

```text
I28 = I_D28(Vac - Vpulse),  Vpulse = R192 I28
J = Vac/R191 + I28
q = Vac - Vt + Rt J
dq/dt = -J/C43
```

Q22's off source is the positive rail through R185. Its on voltage is derived from its
saturated DC bias through R193, D27, R187 and R186; its output resistance includes the
collector contact and the thermal-voltage/current slope. D31's small resting shunt and
nonlinear terminal-charge memory are approximations, not new fitted constants.

The prepared diode law retains IS, N and RS. Reverse current saturates at -IS where its
forward exponential is below floating-point resolution. The flow is sampled as a
piecewise-affine function of q. Within a cell, q(t) is exactly its affine RC exponential;
crossing a cell boundary is an analytic logarithm, not an integration substep or retry.

The pulse threshold includes D29 and the R189 load: at IC23.c's midpoint, the pulse
inverter must sink (VDD - VDD/2)/R189. Its corresponding output voltage is VDD/2 minus
D29's drop at that current. The CD4069 transfer then gives the pulse input at this load.
For the current data this is about 7.530 V, rather than an assumed 7.500 V.

## Hold charge, C42, and regeneration

At each prepared q and hold-capacitor voltage, the IC23.a output is found from its MOS
channels, VR34 and D30. This retains the voltage-dependent channel resistance at HOLD 0,
and the discharge diode at longer HOLD settings. R190/R188's load to the present latch
output is retained. The resulting C42 current is piecewise affine in H and q:

```text
dq/dt = aq q + bq
dH/dt = aH H + cH q + bH
```

Their triangular solution is a constant plus two exponentials. Each rectangular flow cell
is an approximation to the nonlinear DC current, while propagation inside it is exact.
Cell boundaries and latch crossings are located on that solution with bracketed roots.

Let T be the unloaded inverter transfer derived from the card, r = R190/R188 and
k = r/(1+r). The free latch's DC branch satisfies:

```text
H = (1+r) x - r T(T(x))
1 = k T'(T(x)) T'(x)       at its fold
```

This gives a rising static fold near 8.0524 V for these cards. Half-rail inverters with
infinite gain would instead give 8.25 V; that shortcut is not used. Falling thresholds
follow the symmetric complementary transfer.

The input RC poles are tau1 = ((R190 || R188) + Rprotection) Cin and
tau2 = (R189 + Rprotection) Cin. A prepared dominant-mode reduction retains the latch's
regenerative delay. Its local pole is the larger eigenvalue of the two-input-node
Jacobian; dividing the static branch slope by that pole gives its effective RC time.
For each prepared C42 slew, piecewise-affine transfer intervals with a ramp input are
propagated analytically until the latch midpoint. This prepares a dynamic switching
threshold. Runtime searches evaluate the closed-form H(t) against that threshold.
Eliminating the faster latch pole and approximating C42's local slew as a ramp are model
approximations, whose effect must be bounded by the fine-grid event comparison.

## Q21, C41 and the attack gate

Write E for C40's voltage, X for the C41/input storage voltage, and P for the
inverter's input behind R183. The unloaded inverter transfer T(P) is prepared from
the complementary MOS currents. It is divided into 0.25 V output commutation bands,
with a linear source in each band and finite output resistance from the channel
Jacobian at its centre. Outside commutation it uses the on conductance KP(VDD-VTO).
This retains finite commutation instead of making the feedback change infinitely
fast at half rail. It is a piecewise-linear approximation of the card, not a fitted
switch delay. Each band boundary is another closed-form event and restarts C40.
The C40 prediction uses that band's representative gate voltage; the comparator's
internal feedback uses its continuously varying source.

Q21's base network is reduced to its Thevenin source through R181, R176 and
R182 plus that inverter resistance. Its collector sees R184 || R200. At preparation,
the two intrinsic junction voltages z = (Vbe,Vbc) solve:

```text
Fb = Vbe + RE (Ic+Ib) + (RB+RbTh) Ib - VbTh = 0
Fc = Vbe-Vbc + RE (Ic+Ib) + (RC+RcTh) Ic - VcTh = 0
```

Ic, Ib, Qbe, Qbc and their derivatives are the card's Gummel-Poon equations,
including Early effect and high injection. The nonlinear solve is preparation only;
it counts iterations and returns an error at its 96-iteration cap. Terminal-charge
currents add a matrix C zdot to those equations. With qbe and qbc denoting their
row-vector derivatives, its rows are:

```text
Cb = RE qbe + (RB+RbTh) (qbe+qbc)
Cc = RE qbe - (RC+RcTh) qbc
```

Let J = d(Fb,Fc)/dz. For each unit Thevenin-source perturbation, the DC response is
zdc = J^-1 u and its first charge correction is -J^-1 C zdc. The external collector
voltage also contains RE Qbedot - RC Qbcdot. Applying that voltage expression to the
DC response and its first correction gives collector charge moments Le and Lx for
E and X. The larger real eigenvalue of J^-1 C supplies a retained charge-relaxation
time tauQ; for a complex pair the low-frequency relaxation 2 det/trace is used.
Retaining only this mode discards the other intrinsic charge mode. This is an
approximation; the full nonlinear transistor transient has not been made exact.

An equivalent-E coordinate analytically eliminates the changed base-feedback
resistance and source inside a commutation band. The resulting local model is:

```text
Xdot = A X + B P + C E(t) + D + Y
Pdot = (X-P)/tauP
tauQ Ydot = -Y + le Edot + lx Xdot + lp Pdot
tauP = (R183+Rprotection) Cin
```

Here le, lx and lp are the transformed collector moments divided by
R200 (C41+Cin). Runtime retains Y across boundaries. The contour prediction E(t)
is cubic, so this constant-coefficient three-state system has an exact local
solution: three exponential modes convolved with cubic forcing. Analytic cubic
eigenvalues and spectral projectors evaluate it, including conjugate modes.
Brent roots are bracketed on that closed form, capped at 64, counted, and fatal at
the cap. The root never retries a smaller integration step. Extrema are located
before bracketing a logical crossing, so a rise and fall within one contour interval
cannot cancel unseen. The midpoint event includes the loaded inverter's transfer.

The reduced C41 capacitance includes Cin; a decay-gate step shares charge by
C41/(C41+Cin). This is a low-frequency reduction of the coupled input capacitor,
not the exact two-capacitor network at every frequency. The negative input clamp
is a resistor branch with its card's protection resistance; its diode knee is
approximated at -0.6 V. These, the finite transfer cells, representative C40 gate
voltage, discarded Q21 mode and dominant latch mode are explicit approximations.
Their combined measured effect on the short fine bench is 3.987231 mV VCA and
3.783681 mV reverse after segment alignment: the candidate fails 1 mV. The largest
individual event offset is 8.193254 us, within one sample. The voltage miss has not
been isolated to one approximation. Its complete cost also fails; see cost.md.

## Edge bench and comparison contract

`ms20_lab::eg2_hi` first runs the unchanged EG2 pattern continuously at the original
100 us maximum step. It finds all attack, decay and hold gate crossings and adds 1 ms
windows around them and around the source edges. The second continuous run adds an
electrically isolated alternating PWL source with breakpoints every 1 us in those windows.
This constrains the transient time grid locally without modifying an EG2 component.
The returned vectors must have no step above 1 us in a window, and every gate crossing
in the refined run must fall in a verified window. The smoke bench's nine windows pass.

Corresponding event types and counts must match. Every event offset is gated individually
at one 48 kHz sample; a global mean or fitted shift cannot hide accumulation. Between
events, corresponding segment starts are aligned by translation only. There is no level
normalisation or stretching of segment duration. The transition neighbourhood, one host
sample at either end, is excluded from the between-event voltage comparison and is
covered by the separate event-time gate. The largest unaligned absolute-time voltage
difference is also reported without gating, as the lead explicitly requested.
