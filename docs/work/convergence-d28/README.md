# D28 whole-voice gate

The worker merged local main at a986dfe in e2ca49a and implemented D28 in
1646b76. Key 24 is held from 0 to 20 ms, then released over 10 us.
Both envelope confirmations and both VCO ten-cycle windows are measured
after 20.010 ms. The note command schedules the next press after those
conditions, with the existing conditional VCO kicks and finite contact edges.
No typed part, device card, trim, rail or solver option was changed by the worker.

The named test `typed_voice_joins_and_runs_five_ms_after_previous_note_release`
requests 25.010 ms, covering the hold, release and five further milliseconds.
It ran in debug on the Linux workstation with ngspice 47 through plugin-kit-spice's four
slots and shared timing lock, at nice 19 under `ionice -c3`, with a 120 CPU s
limit. The default patch, provisional trims and seed 19800120 are unchanged.
The next note would be pressed at 70.010 ms, outside this gate.

| Requested duration | Result | Analysis CPU seconds | Accepted points | Rejected points | Last saved time | Smallest saved step |
|---|---|---|---|---|---|---|
| 25.010 ms | Failed at sample-and-hold F1. | 0.637594 | 111 | 42 | 22.309937626152 us | 0.206179444042 ps at 22.309630212599 us |
| 25.010 ms, workspace check | Same F1 failure. | 0.694780 | 111 | 42 | 22.309937626152 us | 0.206179444042 ps at 22.309630212599 us |

The log reports `Timestep too small`, with an attempted step of 2.5e-18 s,
at `j2sk30agr-instance j_sh_f1`. Dynamic gmin stepping completed and the
transient started. It stops while the contact source is still at 5 V, before
D28's release at 20 ms. The operating point and last saved C6 voltages are
4.193254589348 V and 4.193254589348 V. Its saved range is less than 3e-13 V.
The hold gate starts and ends at 4.193109290541 V. Thus the saved keyboard
hold does not show the earlier near-zero state or release collapse in this run.
The named F1 failure is bounded evidence, not a diagnosis of its root cause.

C6's voltage at 20 ms is unavailable: interpolation rejects coverage ending
at 22.310 us. Post-release settling, note pitch, envelope timings and full
note cost are unavailable. The worker stopped the study at this failure,
without starting a startup prefix, full note, tolerance ladder, half-step
proof, trapezoidal check or preview measurement.

The [exact deck](gate/circuit.cir), [log](gate/ngspice.log),
[settings and native-point diagnostics](gate/settings.json) and
[named-test output](gate-test.log) retain the run. The native rawfile and CPU
wrapper remain locally and are ignored. The settings were recovered from
this saved rawfile using the lab's existing rawfile reader, `note::statistics`,
`isolate::diagnostics` and `measurements::voltage_at`; no second study run
was needed. The 19 to 24 us diagnostics cover only the saved voltage nodes,
so they do not observe F1's internal terminals. The largest saved slope is
hp_out, 20.340953 MV/s, from a 4.193886 uV change across the smallest step;
such a tiny-step slope does not establish physical coupling or a cause.

Required checks and their logs are retained alongside this report. The
workspace check repeats the same gate as a test; it is not another setting
or a convergence experiment. Its deck is byte-identical to the retained
gate deck; its [simulator log](workspace-gate.log) records the repeated cost.
The [check record](checks.md) links all output. Formatting and Clippy pass;
the required debug workspace test finishes with 82 passes and the one gate
failure. No other test fails.
