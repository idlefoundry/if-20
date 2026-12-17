# Bounded smoothness localisation

This is a diagnostic of the existing thirteen-section plain voice, not a solver choice or a
model remedy. Production revision `ef6943dd` includes D30, D31 and D32. The production
parts, cards, trims and options were not edited. [Provenance](provenance.json) records the
machine and source hashes; [the generated production library](production-models.txt) is
retained verbatim. All simulations were made on the Linux workstation with ngspice 47, at nice 19 under
`ionice -c3`, through plugin-kit-spice's four shared slots and shared timing lock.

## Fixtures and bounds

Each run requests 50 ms under a 120 CPU-second limit. L6 is Gear order 2, `reltol=1e-6`,
`trtol=1`, maximum step 1 us. L3q is Gear order 2, `reltol=1e-4`, `trtol=1`, maximum
step 0.5 us. Native panel settings and provisional trims are the plain voice defaults;
[inventory.json](inventory.json) contains them and every typed section part. The rails are
ideal +15 V, -15 V and +18 V; temperature is 25 C. There is no UIC, initial condition,
activation law or added starting kick.

The boundary voltages use the retained D33 L3q plain voice at 19 ms as their anchors.
These sources exercise the section's input ports without retaining another active section.
They are representative fixtures, not electrical equivalents of the complete voice's loads.
All input source expressions are in the individual `input.cir` files and
[diagnostic.rs](diagnostic.rs). They are analytic, apart from the deliberately finite 10 us
PWL contact and gate ramps. There is no noise source or dense replay of sampled knots.

| Section | Boundary sources and loads |
| --- | --- |
| Keyboard | Its own key 24 divider supplies the held note. The ideal contact's command is 5 V from 0 to 20 ms, releases to 0 V by 20.010 ms, and closes from 35 to 35.010 ms. Pitch and trigger outputs have 1 Mohm fixture loads. |
| VCO1, VCO2 | Held CV 4.19296389072 V and exponential control -10.1016705828 uV. VCO2 retains J24's native normal. Each saw has a 50 kohm load and each pulse a 100 kohm load. |
| Ring | Two rounded pulse sources, `14*tanh(20*sin(2*pi*f*time+phase))`, at 551.54 and 551.20 Hz, second phase 0.3 radians. Native four NAND gates and their drawn output network remain. |
| Mixer | Two rounded 3 V saw-like sources at those frequencies; 20 kohm output load. Both native saw selections and panel levels remain. |
| Total modulation | Rounded 2.8 V, 10 Hz triangle and a smooth EG1 pitch-control transition near 35 ms; native depth pots remain. |
| High-pass | Rounded 6 V saw-like mixer input; EG2 VCF and total-modulation sources. Its drawn R108/R109 low-pass load and shared negative-rail parts remain. |
| Low-pass | Rounded 4 mV saw-like input at R108/R109's junction; EG2 VCF and total-modulation sources. The shared passive R110/C25 rail branch is retained without high-pass active parts. |
| Output VCA | Rounded 0.2 V audio source and a smooth 0.699646 V EG2 VCA envelope; native two 4.7 kohm phone loads remain. |
| EG1, EG2 | Native trigger port driven between held -0.216 V and released +13.856 V with the same 20 and 35 ms gate ramps. |
| Modulation generator | Its own oscillator, with no boundary drive or starting kick. |
| Modulation VCA | Unpatched signal input left open. EG1 control source falls smoothly from about 4.6484 V near 40 ms. |
| Joined pitch chain | Keyboard, VCO1, VCO2 and total modulation connected natively. No ideal pitch or exponential-control source replaces their shared nets. The external MG and EG1 feed sources and VCO output loads are as above. |

The saw-like source is `A*2/pi*atan(sin(2*pi*f*time)/(.03+1-cos(2*pi*f*time)))`.
Its positive denominator rounds the reset. The triangle is
`2.8*2/pi*asin(.999*sin(2*pi*10*time))`; envelope sources use millisecond-wide tanh
transitions. Their exact values and timing are preserved in the decks. The held key is
released and pressed again to exercise the contact and envelope changes, not just DC.

## Production-card runs

Rejected fraction means `rejected/(accepted+rejected)`, not rejected/accepted. Minimum
accepted steps include startup and exact source breakpoints. The separate minimum after
100 us separates startup from later intervals, including contact changes and the endpoint.
The smallest ten accepted steps and their times, maximum
and median step, accepted and rejected counts, output activity, CPU and wall costs are in
each `record.json`. A collapse's attempted step is distinct from its smallest saved step.
CPU termination can prevent ngspice from writing a plot or final counters; such data are
reported unavailable and never treated as zero.

<!-- BASELINE RESULTS -->

| Section | Setting | Outcome and reached ms | Accepted / rejected | Rejected % | Minimum step s (at ms) | Minimum after 100 us, s (at ms) | CPU s |
| --- | --- | --- | --- | --- | --- | --- | --- |
| [keyboard](L6-keyboard-production/record.json) | L6 | Complete, 50.000 | 54,378 / 729 | 1.3229 | 2.534778e-14 (35.005000000) | 2.534778e-14 (35.005000000) | 1.507 |
| [keyboard](L3q-keyboard-production/record.json) | L3q | Complete, 50.000 | 100,730 / 354 | 0.3502 | 1.924530e-12 (35.005000001) | 1.924530e-12 (35.005000001) | 2.761 |
| [vco1](L6-vco1-production/record.json) | L6 | Complete, 50.000 | 82,812 / 2,498 | 2.9281 | 2.505149e-13 (28.322957092) | 2.505149e-13 (28.322957092) | 2.122 |
| [vco1](L3q-vco1-production/record.json) | L3q | Complete, 50.000 | 106,437 / 2,411 | 2.2150 | 3.653425e-12 (39.950634729) | 3.653425e-12 (39.950634729) | 2.394 |
| [vco2](L6-vco2-production/record.json) | L6 | Complete, 50.000 | 87,019 / 2,039 | 2.2895 | 9.164267e-13 (43.547302239) | 9.164267e-13 (43.547302239) | 1.518 |
| [vco2](L3q-vco2-production/record.json) | L3q | Complete, 50.000 | 107,130 / 2,375 | 2.1689 | 3.655229e-12 (25.409877610) | 3.655229e-12 (25.409877610) | 1.857 |
| [ring](L6-ring-production/record.json) | L6 | Complete, 50.000 | 343,598 / 21,864 | 5.9826 | 6.546513e-13 (0.000010000) | 2.504788e-12 (37.096344013) | 6.622 |
| [ring](L3q-ring-production/record.json) | L3q | Complete, 50.000 | 157,197 / 11,089 | 6.5894 | 1.265529e-11 (37.096344003) | 1.265529e-11 (37.096344003) | 3.249 |
| [mixer](L6-mixer-production/record.json) | L6 | Complete, 50.000 | 53,922 / 809 | 1.4781 | 3.647958e-13 (0.000010000) | 2.986317e-08 (1.813882081) | 0.450 |
| [mixer](L3q-mixer-production/record.json) | L3q | Complete, 50.000 | 100,049 / 30 | 0.0300 | 7.563670e-11 (0.000005000) | 3.011589e-07 (1.813783891) | 0.756 |
| [total](L6-total-production/record.json) | L6 | Complete, 50.000 | 50,032 / 2 | 0.0040 | 1.597520e-10 (0.000010000) | 5.805352e-07 (49.998838930) | 0.627 |
| [total](L3q-total-production/record.json) | L3q | Complete, 50.000 | 100,011 / 0 | 0.0000 | 5.000000e-09 (0.000000000) | 3.611169e-07 (49.999277766) | 1.279 |
| [hp](L6-hp-production/record.json) | L6 | Complete, 50.000 | 54,245 / 391 | 0.7156 | 6.461689e-11 (0.000010000) | 7.857525e-08 (19.947169244) | 0.884 |
| [hp](L3q-hp-production/record.json) | L3q | Complete, 50.000 | 100,065 / 80 | 0.0799 | 5.000000e-09 (0.000000000) | 2.947328e-07 (7.255874495) | 1.604 |
| [lp](L6-lp-production/record.json) | L6 | Complete, 50.000 | 51,786 / 84 | 0.1619 | 5.772070e-11 (0.000010000) | 2.598329e-07 (27.196351235) | 0.851 |
| [lp](L3q-lp-production/record.json) | L3q | Complete, 50.000 | 100,019 / 2 | 0.0020 | 5.000000e-09 (0.000000000) | 2.860923e-07 (49.999427815) | 1.570 |
| [vca](L6-vca-production/record.json) | L6 | Complete, 50.000 | 51,301 / 186 | 0.3613 | 8.780423e-09 (0.000010000) | 1.522092e-07 (1.819074552) | 0.464 |
| [vca](L3q-vca-production/record.json) | L3q | Complete, 50.000 | 100,008 / 0 | 0.0000 | 5.000000e-09 (0.000000000) | 4.300000e-07 (49.999140000) | 0.837 |
| [eg1](L6-eg1-production/record.json) | L6 | Complete, 50.000 | 52,323 / 163 | 0.3106 | 5.398373e-12 (20.000000000) | 5.398373e-12 (20.000000000) | 1.025 |
| [eg1](L3q-eg1-production/record.json) | L3q | Complete, 50.000 | 100,436 / 142 | 0.1412 | 2.003486e-10 (20.021406091) | 2.003486e-10 (20.021406091) | 1.971 |
| [eg2](L6-eg2-production/record.json) | L6 | Complete, 50.000 | 54,293 / 340 | 0.6223 | 5.328224e-12 (20.000000000) | 5.328224e-12 (20.000000000) | 1.827 |
| [eg2](L3q-eg2-production/record.json) | L3q | Complete, 50.000 | 100,797 / 259 | 0.2563 | 3.902487e-10 (20.000000000) | 3.902487e-10 (20.000000000) | 3.350 |
| [mg](L6-mg-production/record.json) | L6 | Complete, 50.000 | 51,163 / 238 | 0.4630 | 3.026068e-09 (24.803138562) | 3.026068e-09 (24.803138562) | 0.859 |
| [mg](L3q-mg-production/record.json) | L3q | Complete, 50.000 | 100,201 / 117 | 0.1166 | 5.000000e-09 (0.000000000) | 2.396589e-08 (24.731282404) | 1.684 |
| [mvca](L6-mvca-production/record.json) | L6 | Complete, 50.000 | 50,008 / 0 | 0.0000 | 1.000000e-08 (0.000000000) | 8.600000e-07 (49.999140000) | 0.795 |
| [mvca](L3q-mvca-production/record.json) | L3q | Complete, 50.000 | 100,008 / 0 | 0.0000 | 5.000000e-09 (0.000000000) | 4.300000e-07 (49.999140000) | 1.555 |
| [pitch-pair](L6-pitch-pair-production/record.json) | L6 | Complete, 50.000 | 136,002 / 6,231 | 4.3808 | 2.534778e-14 (35.005000000) | 2.534778e-14 (35.005000000) | 11.940 |

All 27 native runs complete; there is no collapse time, offending element or attempted collapse step. Only the ring exceeds 5 % at L6. The joined pitch chain completes with 4.3808 % rejected. The native grid costs 56.358 CPU seconds in total; its longest run costs 11.940 CPU seconds.

The keyboard and joined-chain minima, 25.35 fs at 35.005 ms, coincide with the ideal
contact crossing its 2.5 V threshold. The isolated VCO1 and VCO2 minima, 0.2505 and
0.9164 ps at 28.322957 and 43.547302 ms, occur at rapid resets: sampled ramp voltages
change from about 7.512 to 13.284 V and 7.513 to 13.304 V between the requested points
10 ns before and after those events. Their rejection fractions remain below the prescribed
5 % threshold, so no VCO card substitution was added. Small accepted steps alone are not
proof of a particular model kink or a failure.
<!-- END BASELINE RESULTS -->

## Card-family diagnostics

Only sections collapsing or rejecting more than 5 % at L6 qualify. A generated deck replaces
one family at a time at the same L6 options and with exactly the same fixture. It does not
modify `models.rs`, `devices.rs`, typed section parts, or the main study. The generated
stand-ins are experimental approximations, not qualified replacement cards.

[standins.py](standins.py) retains printed contacts where present. Junction stand-ins use
smooth exponentials capped smoothly near an argument of 40 and constant zero-bias
capacitances, omitting diffusion storage. The BJT stand-in is smooth Ebers-Moll with the
original IS, BF, BR and contacts, without Early and high-injection corrections. JFET and MOS
stand-ins use the difference of squared positive parts, each rounded with
`(x+sqrt(x*x+.02*.02))/2`, and smooth channel-length modulation. MOS package protection
diodes remain native in the MOS-only test. The MOS stand-in substitutes fixed oxide
capacitances and smooth body junctions. The op-amp test replaces only the clamp's
`max`/`abs` representation with the same rounded positive part, retaining poles, slew law,
input bias and output resistance. The contact test rounds the command threshold over 5 mV.

These substitutions can change bias, charge storage, propagation and waveform. Completion
with meaningful output activity is evidence of family sensitivity; it does not identify a
particular coefficient or prove a fidelity-preserving remedy. A substitute that stalls,
collapses or silences the section cannot exclude or convict the native family.

<!-- DIAGNOSTIC RESULTS -->

| Ring card family | Outcome | Accepted / rejected | Rejected % | Minimum step s (at ms) | Minimum after 100 us, s (at ms) | CPU s | Output swing V / crossings after 10 ms |
| --- | --- | --- | --- | --- | --- | --- | --- |
| [production](L6-ring-production/record.json) | complete | 343,598 / 21,864 | 5.9826 | 6.546513e-13 (0.000010000) | 2.504788e-12 (37.096344013) | 6.622 | 1.302564806 / 44 |
| [mos](L6-ring-mos/record.json) | cpu-limit | Unavailable | Unavailable | Unavailable | Unavailable | 120.028 | Unavailable |
| [diode](L6-ring-diode/record.json) | complete | 342,350 / 21,397 | 5.8824 | 6.665650e-13 (0.000010000) | 2.508833e-12 (46.167461521) | 22.407 | 1.302564799 / 44 |
| [cmos-gate](L6-ring-cmos-gate/record.json) | complete | 232,045 / 61,766 | 21.0224 | 6.546693e-13 (0.000010000) | 9.363760e-13 (37.095622231) | 7.916 | 1.302554515 / 44 |

The primitive MOS stand-in hits its 120 CPU-second limit, exits 137, and produces no raw
plot or final step counters. Its last log is the completed initial solution, not a reported
collapse; neither the transient's reached time nor its offending element can be inferred.
This result is inconclusive for the native MOS family.

The diode-only substitute completes with 5.8824 % rejected, compared with 5.9826 % native.
It preserves 44 output midrange crossings after 10 ms and the 1.302565 V swing. Removing
native diode charge transitions does not remove this excess rejection in the tested fixture.
Its operating point uses source stepping; native ring and the gate proxy converge directly.

The final, broader `cmos-gate` diagnostic replaces CD4011's MOS NAND and two buffer stages
and internal storage with one smooth Norton NAND state. It retains the native input
resistors, capacitors, leakage and protection diodes. Its tanh width is 100 mV; the threshold
is half the supply. Output resistance is `1/(KP*(15-VTO)) = 205.7613 ohms` and capacitance
is the native Cout, 3 pF, for a 0.617284 ns pole. This is a functional gate approximation,
not a matched propagation model. It completes and preserves the 44 crossings and a
1.302555 V swing, but rejects 21.0224 %. Completion alone is therefore not a successful
smoothness diagnostic. Different numerical dynamics introduced by a stand-in cannot be
attributed to the removed native family.

No single card family is proved responsible by these three tests. The native ring is the
only section selected by the requested threshold, but its excess rejection survives both
completed family substitutions. The native 50 ms fixtures do not reproduce a collapse in
the thirteen sections or the joined pitch chain. This does not certify the cards for the
longer full-voice plain, bright or driven-filter cases: the isolated sources omit mutual
loading, and the plain filter fixture does not exercise the driven case's resonant setting.

In the voice, ring D1 loads VCO1's `pulse_drive` and D8 loads VCO2's `vco2_comparator`;
this connection remains electrically present when the mixer selects saws. Ideal ring input
sources remove that reciprocal loading; the prescribed joined pitch chain omits the ring.
Thus neither completion of the pitch chain nor these ring substitutions settles the loaded
VCO/ring interaction. No additional coupled run or production remedy was attempted.

The bounded experiments end here: the three family diagnostics have not identified a
necessary faulty family, meeting the brief's three-experiment stop rule. In particular,
this is not evidence sufficient to choose solver tolerances or prescribe a model change.

<!-- END DIAGNOSTIC RESULTS -->

## Audit of instantiated expressions and cards

[reachable-cards.json](reachable-cards.json) enumerates every reachable model card, its
instances, every behavioural expression and every nested subcircuit, including the fixture
sources. Unused library definitions are excluded: the ideal rails do not instantiate the
regulator cards, and the plain thirteen contain no UPC339 comparator, noise or sample-and-hold.

The native level-1 MOS channel has region boundaries and its TOX parameter enables Meyer
voltage-dependent capacitances. Native diode, BJT and JFET junction charges have forward
continuation joins controlled by FC. These are audit candidates, not proof of a discontinuous
first derivative. In particular, the manual's diode continuation formula joins capacitance
and its first derivative; higher derivatives change at that join. This continuity observation
is an inference from the equations in the [ngspice 47 manual, sections 7.2, 7.3, 7.4 and 7.6](https://ngspice.sourceforge.io/docs/ngspice-47-manual.pdf).

The op-amp clamp's `max(z,0)+.01*ln(1+exp(-abs(z)/.01))` is algebraically a smooth
softplus. Its branch representation is worth testing, but calling the whole expression a
mathematical kink would be incorrect. Its width is 10 mV; input slew tanh widths in the
reachable op-amps are at least 55 mV, with no sub-millivolt tanh. Null-port expressions are
linear. D30's photocoupler light and conductance expressions are smooth and bounded through
darkness. Native diode clamps and rail protection are identified individually in the audit;
they are not zero-resistance ideal clamps. The keyboard's ideal SW contact does have a hard
threshold at 2.5 V.

<!-- QUALIFYING AUDIT -->

The ring is the only qualifying section. Its instantiated card inventory is exhaustive:

| Card | Every live instance | Points audited |
| --- | --- | --- |
| D1S1555 | D1 and D8. | Native exponential and charge evaluation; CJO 4 pF, TT 5 ns, depletion continuation at FC times VJ. Finite RS 1 ohm. |
| CD4011_PROTECT | Ahi, Alo, Bhi and Blo in each of IC1.a, IC1.b, IC1.c and IC1.d: 16 diodes. | Native rail clamp currents, RS 10 ohms. CJO 0 and no transit-time parameter: a depletion-capacitance FC join contributes no charge here. |
| CD4011_P | Mp1, Mp2, Mpbuf1 and Mpbuf2 in each of the four gates: 16 MOS devices. | Level-1 cutoff, linear and saturation regions; TOX 100 nm enables Meyer capacitances. VTO -1.5 V. Native body-junction evaluation. |
| CD4011_N2 | Mn1 and Mn2 in each of the four gates: eight MOS devices. | Same level-1 and capacitance boundaries; VTO +1.5 V, twice the ordinary N-channel KP. |
| CD4011_N | Mnbuf1 and Mnbuf2 in each of the four gates: eight MOS devices. | Same level-1 and capacitance boundaries; VTO +1.5 V. |

The exact `.model` statements and fully expanded instance paths are in
[reachable-cards.json](reachable-cards.json). The native ring contains no behavioural
source inside a device card. Its only behavioural expressions are the two input fixtures:

```spice
b_fixture_pulse1 pulse_drive 0 V={14*tanh(20*sin(2*pi*551.54*time))}
b_fixture_pulse2 vco2_comparator 0 V={14*tanh(20*sin(2*pi*551.20*time+.3))}
```

Both expressions are analytic functions of time; neither has min, max, abs, if, a
voltage-domain threshold, or a knot. No sub-millivolt tanh, hard ideal clamp, op-amp,
comparator, BJT, JFET, ideal contact or photocoupler is instantiated in the ring. Its physical
rail-protection diodes and its native MOS stages are the two tested families. The final
NAND proxy is the third and last diagnostic, added because the primitive MOS substitution
could not complete within its declared CPU bound. The audit lists possible non-smooth
joins and numerical branch representations without asserting that a particular join was
traversed or caused the full voice's collapse.

<!-- END QUALIFYING AUDIT -->

## Future measurements without the uncalibrated beat

Measure attack, decay, sustain and release directly at EG2's `eg2_vca` and `eg2_vcf`, and
the relevant EG1 distribution nodes. Use the documented gate times and normalized envelope
crossings, independently of the mixed audio's peaks. Preserve the pre-key D28 guards.
Keep each VCO's own period and jitter as separate measures.

For audio harmonics and aligned residual, use a plain measurement case with VCO1 saw at
its documented level and VCO2 mixer level 0. Keep VCO2 electrically connected and running,
so its loading and solver events remain. Measure the first ten harmonics over a steady
window at VCO1's measured fundamental; compare raw periods separately before aligning phase
and period for the residual. The original two-VCO plain note can remain a separate musical
case, but its uncalibrated beat must not be counted as an EG timing error or used as a single
period waveform convergence target. This is a proposal only; no panel setting was changed
in the study or production defaults.

## Reproduction and validation

From this worktree at nice 19, build with `ionice -c3 python3 docs/work/smoothness/build.py`.
The standalone Rust harness uses the current debug lab and plugin-kit libraries, rather than
calling ngspice directly. Running `target/convergence/smoothness-runner` produces the bounded
native grid; matching retained records are reused. `decks` writes/verifies the native inputs
without simulating. A diagnostic is generated with `standins.py SECTION FAMILY` and run
through `smoothness-runner one SECTION FAMILY DECK`. `verify` validates saved complete plots,
finite vectors, exact ideal rails, full duration, monotonic and bounded steps, exit status,
kit result and accepted counters. A CPU-limited record remains a failed simulation with no
invented transient data. `audit.py` regenerates reachable model and expression inventories.

The diagnostic tests enforce missing-tool, NaN, short-input, wrong-rail, absent-output and
invalid-step-count rejection, native fixture membership, single-family replacement and
unchanged options. Raw plots are retained locally and ignored by git; text decks, logs,
statistics, CPU accounting, activity and smallest-step records are committed.

<!-- CHECK RESULTS -->

Workspace formatting and Clippy pass. `REQUIRE_NGSPICE=1 cargo test --workspace --offline`
passes all 107 tests. The standalone diagnostic passes four Rust tests and five Python tests;
its Rust formatting check passes. Saved-plot verification passes for all 29 complete runs,
including accepted-counter agreement. The one CPU-terminated MOS diagnostic remains a
failed simulation with no plot or final counters, not a convergence pass. Production-source
hashes are unchanged. Exact commands and outcomes are in [checks.txt](checks.txt).
<!-- END CHECK RESULTS -->
