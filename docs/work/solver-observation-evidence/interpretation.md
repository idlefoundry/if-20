# The first rejecting paths, and the remaining limit

Both research transients reproduce the retained stock failure exactly. All 680
accepted times and 29 voltage vectors match as double-precision bit patterns;
initialization, failure text and the nine checked counters also match. Both
processes return zero but remain incomplete at 0.0005780519028110536 s, against
the unchanged 0.3 s request. The approved source cache, circuit, models, solver
and installed simulator were not changed. No correction was applied.

The complete trace is the logging run's ngspice.log under
~/.cache/ms20-solver-observation/logging/one-run/. Its 1,323,562 lines include
ordinary transient-operating-point fallback before the main transient starts.
The main transient has 862 attempts, 679 successful advances plus the initial
accepted point, 166 truncation rejections and 17 Newton rejections. There is no
temporary-breakpoint rejection. The stock 863 timepoints include the initial
point; its 325 rejected points also include the operating-point fallback.
optran.c:805 increments that same rejected counter. All counters match stock.
observation.json retains the full rejection sequence and selected contexts;
the complete derived iteration history remains outside git at the indexed cache.
trace-excerpts.log prefixes selected original log lines with their line numbers.

The first main-transient rejection of any kind is ordinary startup truncation:
attempt 5 at 0.476403855 us, after accepting 0.320000000 us, reduces 156.403855 ns
to 128.384739 ns. Its controlling charge is the keyboard hold diode's capCharge.
This is distinct from the final loss of the maximum 2 us step.

The final departure from that maximum is attempt 660. After accepting
564.916318059995 us, it attempts 566.916318059995 us at Gear order 2. Newton
returns zero. The existing coefficients are approximately 750000, -1000000,
250000 per second. CKTterr reduces the step through state 712, the 3 pF Cout
of EG2 IC23.c, a CD4069 CMOS inverter driving hold_logic. It is not an op-amp.
Its divided difference is 249.483057822214, its factor is 0.2222222222, and its
charge-derived tolerance, 1.726491966085192e-10, dominates the current-derived
1.2673159142183894e-11. The existing square-root expression gives
1.764688309347695 us, below the 1.8 us acceptance boundary. The trace directly
establishes a truncation rejection here, not a failed Newton solve or Q17 event.
Further contraction passes through IC23.d/Cout, IC22/Cp6 and MOS1 charge states;
some MOS1 state indices have no individual instance map in this observation.

The first Newton rejection is attempt 824, at 578.052013323639 us, after
accepting 578.046439194340 us. Its step is 5.574129298611 ns and its order is 2.
Iteration 1 has ordinary predictor-current flags from the oscillator/keyboard
JFETs. At iteration 2, the first load flag is d.x_eg2_ic22.dp9lo, with limiter
1 and nonconvergence count previously zero; three other IC22 rail clamps follow.
The MOS1 type then adds two flags, leaving m.x_eg2_ic22.mn2 as its last identity.
At iteration 3, eg2_sustain_top changes by 0.243096095003 V against a threshold
of 0.000518071594 V. At iteration 4, eg2_shared changes by 0.028404697514 V
against 0.000064619553 V. The EG2 node/clamp failures recur through iteration
100. NIiter returns E_ITERLIM (103) on iteration 101. The transient loop cuts
the step by eight and resets the order. Subsequent rejected attempts repeat
the EG2 failures before the much smaller-step JFET cancellation tail.

Q17 has no flag in all 101 loads of this first failed Newton attempt. Its
largest gate-current prediction error is 0.0227751 times its existing threshold;
the drain-current ratio is 0.0153992. It remains in cutoff with limiter zero.
Thus neither its final trouble label nor its later charge-current quantisation
identifies this initiating Newton rejection. At the last attempted 2e-17 s
step, j_vco2_q8 is the first JFET flag in every iteration; Q17 is a later flag.

The rejection path is established: EG2 CMOS charge truncation, then an EG2
IC22 clamp/shared-node Newton failure, followed by the tiny-step JFET tail.
This does not establish an erroneous drawn part, model equation or solver
operation. The patch omitted individual MOS1 limiter/current/threshold logs and
MOS1 charge-to-instance maps. Its generic callbacks record type, counts and
last load identity, but cannot identify every internal MOS1 flag or current test.
No matrix residual was computed. A specific CMOS or numerical correction is
therefore unproved and none is proposed as justified. The lead should review
this existing evidence before commissioning any correction or further run.

Source paths below are relative to the approved ngspice-47/src, whose original
file hashes are in baseline-build.json. dctran.c:678-706 forms the attempted
time/coefficients and calls NIiter; :724-741 rejects Newton, :794-900 tests and
rejects truncation. maths/ni/niiter.c:269-290 implements the iteration-limit and
node-test dispatch. maths/ni/niconv.c:54-65 tests voltage convergence, and
spicelib/analysis/cktterr.c:37-77 computes the reported charge bound.
spicelib/devices/dio/dioload.c:710-725 raises the clamp limiter flags;
mos1/mos1load.c:717-723 raises its unobserved individual limiter flags;
jfet/jfetload.c:479-487 checks limiting and predicted/evaluated currents.
The first two dctran references above mean spicelib/analysis/dctran.c.
Repository models.rs:123-186 and circuit/eg2.rs:49-71,160-178 establish the
CMOS inverter, rail clamp, shared pin 5/9 wiring and output capacitor identity.

The first offline parse rejected positive infinity in previous-limit. Source
CKTtrunc initialises timetemp to HUGE, defined as HUGE_VAL in ngspice.h:233.
The parser now represents only that exact positive, field-specific sentinel
symbolically. It still rejects every NaN, negative infinity and nonfinite
electrical value or proposed step. The same retained trace was decoded; no
native run or patch was repeated. Missing and short histories also fail closed.
