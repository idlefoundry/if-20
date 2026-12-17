# What the single observation establishes

Protocol and runner commit 8ba4ae8 preceded the only new diagnostic transient.
It collapsed at the same final native time, 0.0005780519028110536 s. The 680
accepted times and all 29 original voltage vectors are bit identical, as are
the iteration, accepted/rejected-point and circuit-equation counters. The only
deck addition is the exact save line specified in protocol.md. The raw contains
431 finite columns; it remains an incomplete failure, despite process status 0.
The immutable allowance is ~/.cache/ms20-joined-startup/one-diagnostic/allowance.json.
The diagnostic used the Linux workstation, ngspice 47, SPARSE 1.3 as reported by the log,
nice 19, idle I/O, scripts/ngspice.sh and the shared slots/timing lock. Its child
CPU was 0.995314 s, wall time 1.006337 s, analysis counter 0.975675 s.

## The proposed switching explanations are unsupported at the collapse

Q17 is D=mg_shape_top, G=mg_gate17, S=mg_rate_feed; Q18 is
D=mg_rate_feed, G=mg_gate18, S=mg_shape_bottom. The primary service drawing
page 4 agrees with the typed wiring of IC14/C22, IC15.a/R149/R150, IC15.b and
the R151/R153 gate feeds. Physical channel orientation and rank remain inferred.
The observed Q17 starts in inverse saturation and reaches inverse cutoff between
2.277228 and 2.411447 us, about 576 us before collapse. In the final 50 us it
has vgd near -13.996726 V, vgs near -19.553756 V, and zero channel gm and gds.
Q18 stays in normal linear operation, its junctions near +0.447 and +0.451 V.
J23 stays in normal cutoff, with final vgs -5.544317 V and vgd -10.120841 V.
There is no channel-region or zero/1 V junction crossing in these devices near
the collapse. The Schmitt input stays positive, from 2.245571 to 2.241023 V
in the last 50 us; its two output polarities do not reverse. The key source
stays at 5 V; its first scheduled edge is at 20 ms. The detector, edge collector
and hold gate show no abrupt accepted-state edge in the final 50 us. C6 remains
near -0.382743 V, still isolated by J23. The held-key preparation is incomplete.

## Numerical cancellation is visible, but its initiating cause is missing

In the last 32 accepted states Q17's gate-drain integrated charge current moves
from approximately -5.8 fA to quantised values including -1.818989 pA and zero.
Its final gate-drain charge is -46.571247 pC. At the penultimate saved state,
ggd is 478.620628 S despite zero channel gds; this includes the capacitor's
companion conductance, rather than a physically conducting channel. The saved
step is 4.705004 fs. From ggd = gate_diode_derivative + a0*Cgd and the unchanged
card, a0*Qgd is approximately -9898.3 A, whose double-precision spacing is
1.818989 pA, the same scale as the observed charge-current quantum and ngspice's
default 1 pA abstol. The final charge current is zero while the corresponding
charge-product magnitude is approximately 8248.6 A. Q18 and J23 also acquire
large companion conductances and quantised currents as the shared step shrinks.

The source explains the observation: jfetload.c:400-471 integrates the two gate
charges and adds their currents/conductances; maths/ni/niinteg.c:42-78 directly
sums Gear charge-history products. The state names cqgs/cqgd hold integrated
charge currents here, despite the raw writer labelling them capacitance. The
inferred product ULP is a precision scale, not a bound on the total error.
This establishes a roundoff-sensitive terminal regime. It does not establish
that Q17 initiated contraction, that cancellation was the first failing test,
or that a different model, timestep or tolerance would be the right correction.

The final accepted trace does not contain failed Newton iterates. In ngspice 47,
spicelib/analysis/dctran.c:374-418 dumps accepted states; :724-741 reduces a
nonconverged step by eight and resets order, while :794-900 also rejects steps
for truncation. The final minimum-step abort alone does not distinguish those
paths. jfetload.c:479-487 flags limiting or predicted-versus-evaluated current
failure and stores a trouble element; ckttroub.c:89-95 prints that stored name.
The log gives 325 rejected points and 505 iterations for its last timepoint,
not the order, rejection reasons, limiter flags, cghat/cg or cdhat/cd sequence.
Thus the initiating device and reason for the first contracting steps remain
unestablished. No runtime flag found in the approved source/manual provides
this native JFET iteration history. STEPDEBUG is a compile-time facility;
no source build, binary inspection or configuration change was performed.

## Existing starts constrain the inference

retained-audit.json rehashes and validates every raw value of the successful
control-L1 and whole-L1 caches, through 1.570014 s. Control L1 uses dynamic
gmin stepping and starts C6 at 4.194541 V. Its modulation generator remains
near its computed static state at 0.578 ms. Whole L1 uses transient fallback,
starts C6 at -0.382742 V, and reaches approximately the same modulation outputs
and stored-CV state as this collapse at 0.578 ms, then settles C6 to 4.194541 V
by 20 ms. Fallback and the low initial CV alone are therefore insufficient
explanations. Neither successful case is a matched L3 joined fixture: control
has substituted pitch loads; whole voice includes the filter/output and other
sections; both use reltol 1e-3, trtol 7 and a 2 us maximum step rather than L3's
1e-4 and 1. Their requested durations and later gate release also differ.

The earlier pitch-actual record failed at 0.578063 ms naming J23. It uses L3
and the same key timing, but pre-D55 trims and only the native first pitch-input
stages, rather than both complete oscillators/ring/mixer. Its retained record
and log show transient fallback and tiny final accepted steps. This checkout
lacks its recorded cache/dc4368c783118e43a1082a3aa6b5fe556c4a151a629f5eb3ac8d80841c57c9e8
raw/deck. This audit uses the compact record/log without reverifying its native
terminal histories or exact executable-deck identity. Nearby
failure times and a different trouble label cannot establish a common cause.

## Proposed next action, requiring a separate brief

Do not change a circuit value, startup or solver setting on this evidence.
The smallest decisive follow-up would observe the rejected-iteration history
before the first step contraction in this same retained deck: each rejection's
Newton-versus-truncation reason, timestep/order/Gear coefficients, first and
subsequent nonconvergence flags, JFET limiter flags, cghat/cg and cdhat/cd, and
matrix residuals. That would distinguish an earlier nonlinear or truncation
trigger from the later cancellation feedback. It requires separately authorised
solver instrumentation; another accepted-state save cannot supply those facts.
No follow-up was launched and no correction is proposed as established.
D62 remains failed; readiness, cuts, matched comparison, full note and audio
acceptance remain open. No new audio or listening-page change was made.

The frozen pre-run protocol's manual section 13.5.85 citation is a numbering
error: Save is section 13.5.70 in the cached manual, alongside .save in 11.6.1.
Its save syntax and observation plan remain unchanged. The first offline parser
attempt rejected ngspice's v(@device[voltage])/i(@device[current]) spelling;
the parser now canonicalises those wrappers and requires all 42 device fields.
The same rawfile was analysed; no transient was repeated for that parser repair.
