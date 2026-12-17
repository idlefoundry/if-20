# Bounded KLM-128 section isolation

The lead requested this follow-up after the photocoupler fix was merged in
6013890. The fixed model has no power-domain error, but the production 5 ms
test still stops at 21.914 us naming keyboard J23. No single section or pair
reproduces that failure in the prescribed 50 us experiment. There is therefore
no uniquely identified auxiliary section or proved electrical coupling to J23.

The lab command is `ms20-lab isolate <new-directory>`, implemented in 63d0cde.
It runs the twelve-section control, each of the four sections alone, all six
pairs when no single reproduces the keyboard failure, and the whole voice as
a negative control. These twelve transients are the entire experiment; no
further combination, tolerance, maximum step, card, part or initial condition
was tried. The diagnostic window was widened once from 21 to 22.5 us to 19 to
24 us because sparse passing traces did not provide two complete intervals.
The retained base and wheel traces were reanalysed, without another simulation.

Every run requested `tran 2u 50u 0 2u`, Gear order 2, default tolerances,
25 degrees Celsius, the unchanged default patch and D23 key source. Each ran
on the Linux workstation through plugin-kit-spice's slots and shared timing lock, at nice 19
under `ionice -c3`, with `ulimit -t 30`. Only the chosen section membership,
the original absent-white fixture when noise is absent, and `.save all` differ
from the production voice. No drawn normal was added. Each directory retains
its exact deck, log, settings, and `keyboard.csv` at native accepted points.
The native rawfiles and CPU-limit wrappers remain locally and are ignored.

## Coverage and cost

A pass requires a complete, finite trace and the runner's clean simulator
result. A 50 us trace with operating-point warnings is a failure, not a pass.
The wheel's original result metadata was lost when the first narrow measuring
window failed; its failed status was recovered from the retained warnings,
and its CPU statistics from the same log. All other results preserve the
runner's original outcome. The failed startup rows below all used ngspice's
fallback transient operating point after gmin and source stepping failed.

| Added sections | Result | CPU seconds | Accepted points | Reached us | Smallest saved step, seconds | At us |
|---|---|---|---|---|---|---|
| [Twelve sections](base/settings.json) | Passed. | 0.201059 | 97 | 50.000000000 | 5.000000000e-09 | 0.000000000 |
| [Plus wheel](wheel/settings.json) | Rejected startup warnings. | 0.636636 | 100 | 50.000000000 | 5.000000000e-09 | 0.000000000 |
| [Plus noise](noise/settings.json) | Rejected startup warnings. | 0.670792 | 134 | 50.000000000 | 5.000000000e-09 | 0.000000000 |
| [Plus sample-and-hold](sh/settings.json) | Rejected startup warnings. | 0.687058 | 102 | 50.000000000 | 5.000000000e-09 | 0.000000000 |
| [Plus modulation VCA](mvca/settings.json) | Rejected startup warnings. | 0.612951 | 98 | 50.000000000 | 5.000000000e-09 | 0.000000000 |
| [Plus wheel and noise](wheel-noise/settings.json) | Passed. | 0.338267 | 252 | 50.000000000 | 6.443778559e-11 | 15.323535691 |
| [Plus wheel and sample-and-hold](wheel-sh/settings.json) | Passed. | 0.378404 | 247 | 50.000000000 | 5.776663428e-11 | 20.101960680 |
| [Plus wheel and modulation VCA](wheel-mvca/settings.json) | Stopped at VCO1 Q5. | 0.604828 | 89 | 15.006980758 | 2.211383983e-14 | 15.006881356 |
| [Plus noise and sample-and-hold](noise-sh/settings.json) | Rejected startup warnings. | 0.728047 | 134 | 50.000000000 | 5.000000000e-09 | 0.000000000 |
| [Plus noise and modulation VCA](noise-mvca/settings.json) | Rejected startup warnings. | 0.639011 | 133 | 50.000000000 | 5.000000000e-09 | 0.000000000 |
| [Plus sample-and-hold and modulation VCA](sh-mvca/settings.json) | Stopped at sample-and-hold F1. | 0.811707 | 198 | 19.087412511 | 3.013248220e-14 | 19.087412059 |
| [All sixteen, production order](whole/settings.json) | Stopped at sample-and-hold F1. | 0.877228 | 205 | 15.476262355 | 9.150354628e-15 | 15.473847689 |

The total analysis cost is 7.185988 CPU s. No run reached its CPU cap.
The final workspace test separately reproduces the production 5 ms J23 failure,
with no power-domain error; it is a required check, not another ladder experiment.

## Fastest saved voltage changes

These are maxima of absolute delta voltage divided by delta time over 19 to
24 us. If a run ends before 19 us, the final 5 us is used instead and labelled.
The full ranked twenty nodes, their delta voltage, step, sign and excursion
are in each settings file; the native keyboard and auxiliary probes are in
its CSV. Extremely small failed steps can magnify numerical fluctuations:
these are saved-point diagnostics, not a physical bandwidth measurement.

| Added sections | Observed interval, us | Fastest voltage node | Maximum absolute V/us | At us | Delta V | Delta time, seconds |
|---|---|---|---|---|---|---|
| Twelve sections | 19.011179 to 23.189932 | `v(x_keyboard_ic13_a.internal)` | 1.039351 | 19.011179 | 0.109111541 | 1.049805024e-07 |
| Plus wheel | 19.021366 to 23.933806 | `v(keyboard_key_edge_collector)` | 1.163209 | 19.021366 | 0.0981303545 | 8.436173417e-08 |
| Plus noise | 19.033542 to 23.899401 | `v(keyboard_key_edge_collector)` | 1.161745 | 19.033542 | 0.0826539341 | 7.114637079e-08 |
| Plus sample-and-hold | 19.002745 to 23.042812 | `v(keyboard_key_edge_collector)` | 1.164306 | 19.002745 | 0.0800945406 | 6.879166441e-08 |
| Plus modulation VCA | 19.044919 to 23.989468 | `v(keyboard_key_edge_collector)` | 1.163060 | 19.044919 | 0.0885759909 | 7.615773489e-08 |
| Plus wheel and noise | 19.109216 to 23.872774 | `v(x_ring_ic1_d.buffer)` | 315.324542 | 22.054807 | -14.7386509 | 4.674121073e-08 |
| Plus wheel and sample-and-hold | 19.081985 to 23.735132 | `v(vco2_pullup_base)` | 6176.698066 | 20.101468 | 1.6780668 | 2.716770000e-10 |
| Plus wheel and modulation VCA | 10.200000 to 15.006981 (final window) | `v(keyboard_key24)` | 13465.184683 | 14.998934 | -14.8320838 | 1.101513584e-09 |
| Plus noise and sample-and-hold | 19.033530 to 23.899211 | `v(keyboard_key_edge_collector)` | 1.161745 | 19.033530 | 0.0826462768 | 7.113974721e-08 |
| Plus noise and modulation VCA | 19.136797 to 23.966563 | `v(keyboard_key_edge_collector)` | 1.158719 | 19.136797 | 0.206952355 | 1.786044424e-07 |
| Plus sample-and-hold and modulation VCA | 19.014977 to 19.087413 | `v(vco2_pullup_base)` | 6389.059117 | 19.085492 | 0.0658910954 | 1.031311406e-11 |
| All sixteen, production order | 10.496875 to 15.476262 (final window) | `v(hp_gain_ground)` | 8444.052521 | 15.476262 | -7.9999776e-05 | 9.474097396e-15 |

## What is coupled

The typed-parts [intersection of shared nets](shared-nets.json) is exactly
`0`, `vp`, and `vn` for wheel, noise, and sample-and-hold. The modulation VCA
also shares `eg1_mvca`. All three rails are ideal sources. No supply impedance
or rail movement connects an auxiliary signal to the keyboard in this bench.
Noise is unselected by SW-1, which selects sawtooth. Neither the sample-and-hold
nor the wheel is patched into a voice signal. There is no noise-to-sample-and-hold
normal in the typed circuit.

The modulation VCA's R22 10k loads `eg1_mvca`, the J15 tip, through its transistor
base network. EG1's R20 10k connects that branch to `eg1_negative`, and R21 20k
pulls it toward +15 V. J15 has no normal contact. EG1's separate VCO branch
has a J6 normal into total modulation, and its trigger has a J20 normal to EG2;
EG2's J27 normal leads to `keyboard_normal_trigger`. Those existing signal
connections are present in every case. The modulation VCA is the only added
section with a signal net shared with the base voice; its single-section run
still does not reproduce the J23 timestep collapse.

The keyboard's own release event is sharp. The source ramps from 5 V at 10 us
to 0 V at 20 us, but its ideal SW contact has Vt = 2.5 V and Vh = 0, so it
opens near 15 us. The bus edge reaches C21 and Q16, then the Q15/Q14 diode
network and Q13 controlling J23's gate. In the wheel/modulation-VCA pair,
keyboard key 24 falls by 14.832 V across 1.102 ns near 15 us; the transient
then fails at VCO1 Q5. That is the keyboard's release edge, not a patch signal
from the wheel.

The noise's inline source has knots at 10.416667, 15.625000, 20.833333 and
26.041667 us, with voltages -2.066911, -1.895686, -1.989714 and -2.291152 mV.
They change slope and introduce simulator breakpoints near the key release.
At 21.914 us the source is between knots; there is no knot at that failure
time. The whole 50 us case stops before the 15.625 us knot. The knots can
change the shared time grid, but these runs do not prove that a particular
knot causes the original keyboard failure.

## The limit of the isolation result

The single-section warnings matter: their fallback operating points do not
hold D23's previous note. The control starts C6 at 4.193254589 V and J23's
gate at 4.193109291 V. Wheel, noise and sample-and-hold alone start C6 near
-95.235 uV and the gate near -5.821297 V; modulation VCA alone starts C6 near
-86.014 uV and the gate near -5.845786 V. Their full-duration traces therefore
cannot demonstrate convergence of the intended held-note state.

The base, wheel/noise, wheel/sample-and-hold, wheel/modulation-VCA,
sample-and-hold/modulation-VCA, and whole voice all start C6 at 4.193254589 V.
Some pass and others collapse at different JFETs. The whole 50 us trace's
first saved step is 5 ns; the original retained, pre-D26 5 ms trace begins
with 20 ns. The initial accepted time grids differ alongside the changed
transient horizon and saved-vector set. The required current 5 ms test still
names J23 at 21.914 us, whereas the
whole 50 us run names sample-and-hold F1 at 15.476262 us. This is a limit on
using the requested short transients to assign a unique electrical cause.

The supported inference is sensitivity to the common nonlinear solve,
operating-point selection and adaptive time grid. Wheel and sample-and-hold
have no added electrical route into the keyboard, yet they change solver
startup and failures; noise additionally supplies shared breakpoints.
The experiment does not distinguish those numerical mechanisms or prove
that the modulation VCA's drawn EG1 load causes the original failure.
The worker has stopped at the requested bound, with no proposed part,
card or solver-option change implemented.

Formatting and workspace Clippy pass. With ngspice required, the debug
workspace tests have 80 passes and one failure, the production 5 ms voice
check. The three new isolation tests pass and enforce exact whole-deck
preservation except saving, valid section selection, diagnostic NaN/short/
missing/time guards, known slopes, and a missing-tool rejection.
The [complete test log](workspace-tests.log) records the D26 gate failure.
