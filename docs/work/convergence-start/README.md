# The whole voice's blocked first gate

The convergence worker added the four typed KLM-128 sections to the unpatched
voice, without changing parts, device models, solver tolerances or key timing.
The seeded noise source covers the requested simulation duration. The modulation
VCA's R22 loads `eg1_mvca` directly, as drawn; J15 has no normal contact.

The named test `typed_voice_joins_and_runs_five_ms` failed. The retained run was
made with `ms20-lab note-prefix docs/work/convergence-start` on the Linux workstation, using
ngspice 47 through the kit, at nice 19 and under `ionice -c3`, with a 120 CPU s
limit. It reproduced the test's failure at the same simulated time. The command
stopped at its first, 5 ms run and did not start its 50 ms run.

`5ms/circuit.cir` is the exact executable deck. `5ms/settings.json` records the
machine, CPU limit, options, run cost and incomplete coverage. `5ms/ngspice.log`
names `b.x_mvca_photo.bphoto` for all three power-domain errors. The partial
`5ms/plot0.raw` remains locally and is ignored by Git. Its data are not audio.
The settings record the base commit before the integration was committed;
the integration and exact deck are now retained together in commit 71e61d5.

The optical conductance contains `((v(light)+sqrt(v(light)^2+1e-18))/2)^0.7`.
The derivative requires a power of -0.3. For a negative Newton iterate, the
smoothed positive expression can cancel to zero in floating-point arithmetic.
That explains the reported power-domain error. The later transient failure
names the keyboard JFET; its causal relationship to the earlier optical errors
has not been isolated. Dynamic gmin stepping completed despite those errors,
and the runner correctly rejected the whole result.

The worker stopped because repairing the optical model exceeds the brief's
permission to join the sections without changing device cards. The lead should
review that model's value and derivative at negative and zero Newton iterates,
then recheck the unchanged whole-voice deck. No tighter solver setting was tried.
