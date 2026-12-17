# D30 Norton photocoupler follow-up

The authorised HTV_PHOTO light-state change is committed in 63b054b.
A physical 0.02 ohm resistor connects light to ground beside the 1 F
capacitor. Blight supplies target / 0.02 instead of (target - light) / 0.02.
At full source strength the equation and 20 ms time constant are unchanged.
D30's smooth LED drive and optical law remain. No other card, part, trim,
control, rail or solver option changed.

The unchanged named test
`htv_photocoupler_retained_light_and_memory_assumptions` passes with its
original 2 percent bounds. The baseline is the retained smooth-only D30
pass, not another baseline simulation. Darkness uses zero LED current,
light uses 1 mA, and both measure conductance with 1 V across the cell.
The memory fixture ramps the LED current over 1 us starting at 1 ms;
its 20 ms value is interpolated at 21.0005 ms, after the ramp midpoint.

| Measured value | Before Norton form | After Norton form | Change |
|---|---|---|---|
| Dark conductance, S | 1.0000000000000000e-8 | 1.0000000000000000e-8 | 0 |
| Lit conductance, S | 3.3283651976101573e-4 | 3.3283651976101573e-4 | 0 |
| Conductance after 20 ms, S | 2.4129695403746315e-4 | 2.4129695403746290e-4 | -2.439454888092385e-19 |
| Light state after 20 ms | 0.6321204081865381 | 0.6321204081865371 | -9.992007221626409e-16 |
| Dark light state | 0 | 0 | 0 |
| Lit light state | 0.9999999950000001 | 0.9999999950000000 | -1.110223024625157e-16 |

The 20 ms conductance's relative change is -9.992007221626409e-14
percent. These changes are at numerical roundoff. The [before output](device-before.log),
[after output](device-after.log), [measurements](device-measures.json),
and fixtures in [device-before](device-before) and [device-after](device-after)
retain the decks and logs; rawfiles remain locally and are ignored.
The new test inherits a 120 CPU s limit and uses the kit's slots and lock.

B and C each run once for 25.010 ms, on the Linux workstation with ngspice 47, at nice
19 under ionice class 3. Each has a 120 CPU s limit through the kit's
four slots and shared timing lock. B uses D23's release from 10 to 20 us;
C uses D28's held key through 20 ms and the same 10 us release edge.
Both use the plain thirteen sections, Gear order 2, default tolerances,
and a 2 us maximum step, without initial conditions or kicks. Complete
deck comparison with HTV_PHOTO removed confirms no other deck change
from their preceding D30 runs.

Neither operating point converges directly, by gmin, or by source
stepping. Both use the successful transient operating-point fallback.
The exact startup sequence in both logs is:

```text
Note: Starting dynamic gmin stepping
Warning: Dynamic gmin stepping failed
Note: Starting true gmin stepping
Warning: True gmin stepping failed
Note: Starting source stepping
Warning: source stepping failed
Note: Transient op started
Note: Transient op finished successfully
```

The earlier singular-matrix warning at x_mvca_photo.light is absent.
There is no warning naming a replacement node or instance. Both traces
reach the requested duration without a timestep collapse or transient
abort, but fail the existing gate because the three warnings remain.
No warning acceptance rule was relaxed.

| Run | Gate | Reached time | Analysis CPU s | Accepted / rejected points | Smallest saved step | C6 at 20 ms |
|---|---|---|---|---|---|---|
| B, D23 | Fails startup warnings. | 25.010 ms | 3.661580 | 12631 / 91 | 15.979360 ns | -0.000093359036 V |
| C, D28 | Fails startup warnings. | 25.010 ms | 5.448840 | 13947 / 576 | 52.756376 ps | 4.193254367616 V |

The initial fallback states agree between B and C: C6 is
-0.000095234879 V and its gate is -5.821296817990 V. D28 still recovers
C6 to 4.193 V by 20 ms; its gate is then 4.192050655356 V. B leaves C6
near zero. These warning-rejected traces are diagnostic data.
The [B log](voice-gates/B/ngspice.log), [B settings](voice-gates/B/settings.json),
[C log](voice-gates/C/ngspice.log), [C settings](voice-gates/C/settings.json),
and exact decks retain the machine, options, costs and native data summaries.

The worker stopped at the remaining warnings, as instructed. No note,
settling confirmation, pitch, complete-note cost, ladder, half-step proof,
trapezoidal cross-check or preview was run. No reference setting is proved.
The [check record](checks.md) retains required debug checks and their outputs.
Formatting and workspace Clippy pass; all 25 device tests pass.
The required debug workspace tests finish with 84 passes and the same warning-rejected voice gate.
