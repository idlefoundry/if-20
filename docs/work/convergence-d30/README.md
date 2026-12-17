# D30 photocoupler and voice checks

D30's authorised change is implemented in f84ab6b. Only the HTV_PHOTO card
changed: the LED half-wave is smooth at 1e-11 A and subtracts its zero-current
value; the optical law uses v0 = 1e-4 and v1 = 1e-6 light units and subtracts
its zero-light conductance. The D26 floor is removed. The remaining cards,
section parts, controls, trims, rails and solver options are unchanged.
The optical power's base stays positive, and its slope is bounded by
0.7 v0^-0.3, approximately 11.0943, before division by the 3k lit resistance.

The unchanged named test
`htv_photocoupler_retained_light_and_memory_assumptions` passes before and
after the change, against the same 2 percent regression bounds. Its fixtures
use 1 V across the photocell, zero LED current for darkness, 1 mA for light,
and a 1 us current ramp starting at 1 ms for the memory check. The 20 ms
measurement is at 21.0005 ms, 20 ms after the LED ramp's midpoint.

| Measured value | Before D30 | After D30 | Change | Relative change |
|---|---|---|---|---|
| Dark conductance, S | 1.010298290853e-8 | 1.000000000000e-8 | -1.029829085330e-10 | -1.019332 percent |
| Lit conductance, S | 3.333433333336e-4 | 3.328365197610e-4 | -5.068135725510e-7 | -0.152040 percent |
| Conductance after 20 ms, S | 2.418003254894e-4 | 2.412969540375e-4 | -5.033714519379e-7 | -0.208176 percent |
| Native light state after 20 ms | 0.632120411347 | 0.632120408187 | -3.160648298639e-9 | Approximately -5e-7 percent |

The dark light state remains exactly zero. The fully lit state changes from
1 to 0.999999995000, a difference of -4.9999999e-9 light units. The
[before test output](device-before.log), [after output](device-after.log),
[complete measurements](device-measures.json), and the three exact fixtures
in [device-before](device-before) and [device-after](device-after) are retained.
Each simulator inherits a 120 CPU s limit from the test process and runs
through plugin-kit-spice's slots and shared timing lock.

Both requested voice runs reach their full 25.010 ms duration without a
power-domain error, timestep collapse or transient abort. Both nevertheless
fail the existing lab gate because operating-point startup emits warnings:
dynamic gmin, true gmin and source stepping fail, with a singular matrix
reported at x_mvca_photo.light. A transient operating-point fallback then
finishes successfully. This is not an accepted operating-point solve under
the existing voice gate; no warning rule or solver option was changed.

| Run | Start | Gate result | Reached time | Analysis CPU s | Accepted / rejected points | Smallest saved step | C6 at 20 ms |
|---|---|---|---|---|---|---|---|
| B | D23, release at 10 to 20 us. | Fails startup warnings. | 25.010 ms | 3.652650 | 12628 / 91 | 15.782483 ns | -0.000093358906 V |
| C | D28, held through 20 ms. | Fails startup warnings. | 25.010 ms | 5.768980 | 13948 / 586 | 45.555299 ps | 4.193254367615 V |

The two fallback operating points begin with C6 at -0.000095234750 V and
its gate at -5.821297208852 V. In C, the held note recovers C6 to 4.193 V
by 20 ms, before release; its gate is then 4.192050652846 V. B's original
early release leaves C6 near zero at 20 ms. Thus D28 matters on this
fallback path. These warning-rejected traces are diagnostic data, not
accepted notes or audio. Post-release settling confirmations, note pitch,
envelope times and complete-note cost were not measured.

The B and C decks differ from their earlier counterparts only in the
HTV_PHOTO card, verified by comparing the complete decks with that one
subcircuit removed. Both retain Gear order 2, default tolerances, 2 us
maximum step, identical probes, controls and trims, a 120 CPU s limit and
no kick, .ic or UIC. The runs were sequential on the Linux workstation with ngspice 47,
at nice 19 under `ionice -c3`, through the kit's four slots and timing lock.
The [B settings](voice-gates/B/settings.json), [B log](voice-gates/B/ngspice.log),
[C settings](voice-gates/C/settings.json), [C log](voice-gates/C/ngspice.log)
and both exact decks are retained; rawfiles and wrappers remain locally
and are ignored. B's measuring harness initially stopped when it rejected
the unrecovered stepping sequence. B was reanalysed from its existing files,
then C was run once; no second B transient was started.

The bounded evidence shows the earlier transient aborts are absent, but
the light-node startup warning remains. The worker stopped at C's failed
gate, without a further card change, note, tolerance ladder, half-step
proof, trapezoidal check or preview setting. Formatting and workspace
Clippy pass. All 25 device tests pass; the required debug workspace tests
finish with 84 passes and the same warning-rejected voice gate. The
[check record](checks.md) retains the commands and outputs. No convergence
setting is selected or proved.
