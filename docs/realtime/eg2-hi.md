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

Q21's base network is reduced to its Thevenin source. The attack inverter's finite on
conductance is derived from KP and its overdrive; its small output drop is retained in
the base-feedback resistance. Q21's RB, RE, RC, Early effect and high-injection charge
law are retained in the prepared DC transfer. At each storage voltage and C40 voltage,
the current through R200 is calculated. A piecewise-affine table supplies:

```text
dX/dt = aX X + cX E(t) + bX
```

The contour's prediction E(t) is cubic. Its RC convolution is therefore a cubic plus an
exponential, evaluated in closed form. The inverter input follows through R183 and its
input protection resistance/Cin: its solution adds the fast input-pole exponential.
Its crossing of the card's midpoint switches the attack state and restarts C40.
An extremum is located before bracketing a crossing, so a rise and fall inside one
contour interval cannot silently cancel each other.

The reduced C41 capacitance includes the inverter's Cin. Charge sharing at a decay-gate
step is retained. This is a low-frequency reduction of the coupled input capacitor,
not the exact two-capacitor network at all frequencies. The negative input-protection
clamp is a piecewise resistor law during reset. These and instantaneous output switching
are explicit approximations awaiting measured bounds; they are not changes to the cards.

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
