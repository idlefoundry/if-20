# Observe the first rejection, without changing its decision

The unchanged research baseline in commit 741ac4b matches all 680 stock rows,
29 voltage vectors, initialization, failure text and nine solver counters.
baseline-identity.json is the prerequisite for this final authorised transient.

Apply logging.patch to a second byte-identical source copy and build with the
same compiler, flags and feature choices. The only changed source is additive
marked logging blocks in 18 C files. The named scope test removes the blocks
and requires every original byte to return. It restricts added statements to
read-only conditionals and fprintf, allowing fabs/MAX only for observations.
No solver storage, equations, comparisons, ordering or return values change.
No matrix residual calculation or solver-array copy is added. Compile with
the same optimisation as the baseline, without STEPDEBUG or new feature flags.

Every line begins MS20OBS and carries time, delta, order and mode in hexadecimal
floating point where relevant. Chronological attempt-start and accepted records
give exact attempted and last accepted times. Attempt-coefficients records give
integration method, all seven existing Gear coefficients and three step histories.
Newton iteration-start/loaded/tested records give the iteration and nonconvergence
flags. The limit event and return code distinguish Newton failure from truncation
or an XSPICE temporary breakpoint. Every transient attempt is observed from the
first, without a time window selected after seeing the result.

Load-type and device-convergence-type records include nonconvergence counts,
errors and device type. Native JFET, BJT, diode, switch and behavioural-source
flag sites identify the first and subsequent instances; generic node convergence
reports the node/current variable, old/new values and its existing threshold.
JFET records capture unbounded, post-junction-limit and final voltages, limiter
flags, predicted/evaluated gate/drain currents and unchanged current thresholds,
derivatives, gate charges and integrated charge currents. Initialization paths
without defined predictions omit those fields rather than read uninitialised data.
BJT, diode and behavioural convergence records use their already computed values.

Every charge-truncation record gives the state index, existing proposed and
prior step limits, divided difference, factor, voltage/charge tolerances and
three existing charge states. Charge maps associate those indices with native
capacitor, BJT, diode and JFET instances. Device-type truncation and transient
truncation-result/reject records distinguish the controlling path and order.

Commit this protocol, the deterministic generator, patch and named scope tests
before building/running the twin. Use only scripts/ngspice.sh's local NGSPICE
override and existing machine-wide slots/shared lock, at nice 19 and idle I/O.
Keep the unchanged deck, full trace/log, raw, local model libraries, hashes and
CPU/wall timings. Exactly one logging attempt is allowed, including interruption.
Recheck baseline/stock identity before interpreting the observer. Any mismatch
stops work and makes causal interpretation unproved; no adjusted patch or rerun.

Distinguish ordinary startup rejections from the initiating sustained collapse.
Report the earliest observed controlling Newton/truncation path, its device or
state and thresholds, then later contractions and tiny-step cancellation.
If an earlier path or device remains invisible, state that limitation explicitly.
Any correction and falsifiable acceptance criterion remain proposals for the lead.
