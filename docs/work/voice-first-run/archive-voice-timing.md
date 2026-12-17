# The voice's first measured attempt.

The 2026-10-06 attempt on the Linux workstation failed before its note began. It cannot size a
reference set or establish sustained CPU seconds per second of audio.
The evidence is in `../work/voice-first-run/`, made from commit `2c66ae6`.

The machine was an AMD Ryzen 7 7800X3D with ngspice 47, using SPARSE 1.3.
The voice ran from ideal +15 V and -15 V sources, and an ideal +18 V `raw` source
for the VCO buffer drains, retaining R110 470 ohm and C25 220 uF.
The output was the main VCA volume wiper without an external load or phones.
The archive's controls and trims were used, except for printed R169 43K and the
specified note timing: press at 20 ms, hold for 0.5 s, finish at 1.0 s.
The intended factory pitch at key 24 was 523.251131 Hz; no pitch was measurable.

The solver settings were `method=gear maxord=2 reltol=1e-5 trtol=0.1`, with a
2 us maximum step and ngspice defaults otherwise, at 25 degrees Celsius.
There was no `uic`. The VCO ramps had `.ic` at 14 V and the modulation generator
triangle drive had `.ic` at 1 mV. The transient computed its initial solution
using true gmin stepping after dynamic gmin stepping failed; these were ngspice's
default operating-point recovery procedures, not added solver settings.

The simulator reported 0.833278 analysis CPU seconds and 1.031 elapsed seconds.
The shared-runner call took 1.041644 wall seconds. The log reports 88 data rows
before “timestep too small” at 21.0747 ns, naming `j.xsample.jf1`.
Dividing this initialization failure's cost by its nanoseconds of progress would
not describe audio throughput; that metric remains unavailable.

Before: `22:47:58 up 6 days, 9:31, 5 users, load average: 15.28, 43.78, 45.39`.
After: `22:47:59 up 6 days, 9:31, 5 users, load average: 15.28, 43.78, 45.39`.
The first observed load average was 62.68. Simulation waited for it to fall below
24. All builds and runs inherited nice 19, with idle I/O priority and four build jobs.

## The authorized initial-condition trial.

The owner's follow-up on 2026-10-06 allowed one initial-condition remedy, with
the solver, parts and model parameters fixed. The modulation generator triangle
was changed from +1 mV to +4 V; both VCO ramps remained at +14 V. The three-block
noise, modulation and sample-and-hold pairing passed 5 ms with each setting.
The operating-point audit is `../work/voice-first-run/startup-operating-point.md`.

The 1.0 s whole-voice trial used commit `c9eb132`. It was manually stopped under
the owner's operating-point rule after an incompatible integrator macro state
was found: its internal output was -13.6385 V with the external output held at
+4 V. The completed three-block trace showed a jump to -13.424342 V at 20 ns.
The owner subsequently identified this forced external state and its release as
the cause of the original whole-voice timestep collapse. The unnormalled
sample-and-hold shares only ideal rails with the other blocks; its named JFET
was not evidence of a signal connection to the modulation generator.

The shared runner measured 1058.841319 wall seconds for the interrupted attempt.
At 23:20:08, `ps` reported 786 CPU seconds for its ngspice PID 63806 and 729 CPU
seconds for the short voice check's PID 68910. Those are lower bounds observed
before the interrupts at 23:22:19. The commands were read again before sending
SIGINT to these two exact PIDs. No final ngspice resource report or transient
plot was written, so there is no reached time, step count, pitch, WAV or measured
CPU seconds per second of audio for this trial.

Before: `23:04:40 up 6 days, 9:47, 5 users, load average: 14.01, 35.30, 34.79`.
After: `23:22:19 up 6 days, 10:05, 5 users, load average: 5.82, 12.10, 23.24`.
The intervening machine load reached 69.59. The two existing analyses continued
at nice 19 while the load rose.

## The authorized current-kick startup.

Commit `3728184` removes every `.ic` from the voice. Ngspice computes the free
operating point, without `uic`, before three ideal current sources inject into
the timing capacitors. These sources stand in for the instrument's noise and
power-on, rather than simulating its power supply.

`Istartup_mg` injects into `xmg.integration_sum`, the input side of C22 100 nF.
`Istartup_vco1` and `Istartup_vco2` inject into `xone.timing_terminal` and
`xtwo.timing_terminal`, respectively: the C2 6.2 nF and C11 3 nF terminals,
before their unchanged assumed 10 ohm ESRs. Each source supplies 10 uA from
ground into its node, starting at 10 us with 1 us rise and fall times and a
10 us plateau. The next pulse is at 2.00001 s, outside this run.
The operating-point current is zero. The key press remains at 20 ms.

The preliminary 5 ms run used the same controls, trims and solver settings as
the planned 1.0 s run. The lead stopped its systemd unit after about nine CPU
minutes. At 23:41:14, ngspice PID 307004 had used 539 CPU seconds, with an
elapsed time of 9 minutes 2 seconds, nice 19 and RSS 53624 KiB. The parent
lab PID was 306827. Both were absent at the follow-up inspection at 23:42:20.
There was no numerical error, final resource report or raw time vector, so
the reached time, step count and audio throughput are unknown. The exact deck,
initial-solution log and process observation are in `voice-kicks-5ms/`.
The 50 ms and 1.0 s runs were withheld pending a timestep diagnosis.

Before: `23:32:11 up 6 days, 10:15, 5 users, load average: 7.70, 4.86, 13.82`.
After the stop: `23:42:20 up 6 days, 10:25, 5 users, load average: 2.45, 4.46, 9.54`.
The free MG internal and external outputs were 1.60017 mV and 1.59144 mV;
the held keyboard CV was -3.09021 V. No solver settings, part values or model
parameters were changed for startup.

The identical kicked deck's 0.2 ms prefix (`5e39c17`) was also stopped by the
lead, at about 3000 CPU seconds. The last observation, at 00:34:11, was
3002 CPU seconds, elapsed 50 minutes 18 seconds, nice 19 and RSS 241776 KiB
for ngspice PID 349883, parent 349692. Neither remained at 00:35:34.
There is no transient plot, reached time, final CPU report or accepted-step
count. The 1 ms prefix was not started. The pre-control deck is byte-identical
to the stopped 5 ms deck, SHA-256
`b697e619e311ddae50edfaff1efb914814a67c9a03d56593e47b2b91075ce02a`.
Evidence is in `voice-kicks-0p2ms/`. This cost precedes the 20 ms key event;
it does not yet identify a node or a minimum timestep.

Before: `23:43:50 up 6 days, 10:26, 5 users, load average: 2.80, 3.98, 8.89`.
After the stop: `00:35:34 up 6 days, 11:18, 5 users, load average: 3.39, 3.87, 4.23`.

## Bounded startup diagnosis, 2026-10-07.

The owner's latest instruction replaced unbounded waits with a 120 CPU-second
limit for every simulator child. The lab still uses `plugin-kit-spice`, its four
shared slots and the shared timing lock; all runs use nice 19 and idle I/O.
`examples/bounded.rs` applies `ulimit -t 120` inside the simulator wrapper as
well as the outer lab command. Bash records user plus system CPU time even
when the kernel kills ngspice. Slight overshoots reflect kernel accounting.
All runs were on the Linux workstation, AMD Ryzen 7 7800X3D, ngspice 47, SPARSE 1.3.
The parts, models, controls, free operating point, named kicks and solver
options above remain unchanged. The prefixes keep the original 5 ms noise
knots. `.save all` adds internal probes; `rusage all` prints statistics.

The full-voice prefixes all returned numerical errors, rather than reaching
the requested end. Partial plots were written and inspected; their reported
minimum steps are accepted time-vector differences, not the rejected
2.5e-18 s timestep quoted in the errors. Accepted timepoints include the
initial row; each saved vector has one fewer time interval.

| Requested span | Process CPU s | ngspice analysis CPU s | Accepted timepoints | Error time, ns | Minimum accepted step, fs | Minimum interval start, ns | Named element |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| 2 us | 0.378 | 0.365678 | 30 | 0.345825195 | 24.414062500 | 0.345751953 | `j.xsample.jf1` |
| 10 us | 0.362 | 0.351724 | 21 | 0.377960205 | 30.517578125 | 0.377929688 | `j.xsample.jf1` |
| 50 us | 1.715 | 1.705560 | 292 | 8.898277283 | 38.146972656 | 3.322143555 | `j.xkeyboard.j23` |

Each message says “Timestep too small”, with the element's model instance
`ms_jgr_assumed`. These failures occur before the 10 us kicks, the first
nonzero noise knot at 5.208333 us, and the 20 ms key press. The noise PWL
source does have a continuous slope starting at zero; it is not constant
before its first knot. Ngspice chooses its default initial step using the
requested stop time, so these prefixes need not follow identical trajectories.

At the 2 us prefix's minimum interval, `xlp.gain_ground` and `xlp.negative`
each fall 17.0604 uV in 24.4141 fs, about -6.988e8 V/s. `lp_out` and
`xlp.raw` fall 17.0543 uV; `xone.saw` and `xone.buffer` fall 9.95637 uV.
At the 10 us prefix's minimum, the VCO 1 pair falls 13.2814 uV in
30.5176 fs, about -4.352e8 V/s. At the 50 us prefix's minimum at
3.322144 ns, `xhp.gain_ground` and `xhp.negative` rise 24.3058 uV in
38.1470 fs, about +6.372e8 V/s; `hp_out` and `xhp.raw` rise 24.2792 uV.
These are matched movements on both sides of the filters' feedback and
output capacitors and VCO 1's C1 10 uF output coupling capacitor. They locate
the largest observed voltage slopes; they do not prove which device caused
the solver collapse. The JFET named in an error is not that proof either.

The prefix load before all three was `1.10, 1.99, 3.26`; it was unchanged
after them. Shared-runner wall times were 0.381144, 0.366265 and 1.724179 s
for 2, 10 and 50 us respectively. No prefix completed, so sustained CPU
seconds per second of audio, pitch and WAVs remain unavailable.

No prefix was slow and successful. The shortest failing request, 2 us,
was therefore used for the owner's leave-one-out localization. Only the
selected top-level instance was removed; all definitions, top-level wiring,
ideal rails and the other blocks were retained. The wheel/button group is
the sixteenth omission. Eight runs reached the CPU cap without a final
plot or statistics: their reached time and accepted count are unavailable.
This is not a zero count. Numerical errors preserve partial plots.

| Removed block | Result | Process CPU s | Accepted timepoints | Minimum accepted step, ps |
| --- | --- | ---: | ---: | ---: |
| eg1 | Timestep too small | 0.464 | 58 | 0.00152588 |
| eg1dist | Did not reach 2 us in 120 CPU s | 120.059 | Unavailable | Unavailable |
| eg2 | Did not reach 2 us in 120 CPU s | 120.081 | Unavailable | Unavailable |
| hp | Did not reach 2 us in 120 CPU s | 120.049 | Unavailable | Unavailable |
| keyboard | Reached 2 us | 0.208 | 89 | 25 |
| lp | Did not reach 2 us in 120 CPU s | 120.048 | Unavailable | Unavailable |
| manual | Did not reach 2 us in 120 CPU s | 120.034 | Unavailable | Unavailable |
| mg | Timestep too small | 0.484 | 29 | 0.00305176 |
| mixer | Reached 2 us | 1.156 | 303 | 0.409319 |
| mvca | Did not reach 2 us in 120 CPU s | 120.040 | Unavailable | Unavailable |
| noise | Reached 2 us | 0.278 | 16 | 200 |
| VCO 1 | Reached 2 us | 0.337 | 75 | 200 |
| pitch | Did not reach 2 us in 120 CPU s | 120.031 | Unavailable | Unavailable |
| sample | Reached 2 us | 0.274 | 78 | 25 |
| VCO 2 | Reached 2 us | 0.484 | 78 | 200 |
| vca | Did not reach 2 us in 120 CPU s | 120.014 | Unavailable | Unavailable |

Removing MG failed at 0.927407837 ns, naming `j.xkeyboard.j23`;
its smallest interval was 3.05176 fs at 0.927404785 ns, with HP feedback
and output nodes falling about 223.087 uV, about -7.310e10 V/s.
Removing EG1 failed at 1.264405823 ns, naming `j.xsample.jf1`;
its smallest interval was 1.52588 fs at 1.264404297 ns, with LP feedback
and output nodes falling about 385.380 uV, about -2.526e11 V/s.
Even the completed mixer omission has a 0.409319 ps minimum at
233.737034 ns, led by LP feedback/output nodes changing about 1.71221 uV.

The six removals that make the voice finish are keyboard, noise, VCO 1,
VCO 2, mixer and sample-and-hold. This does not isolate a unique physical
block or pair. The sample-and-hold's jacks are unnormalled, and the default
saw selection does not connect the noise output into VCO 1, so both blocks
share only ideal rails with the rest in this setting. Removing either still
changes the numerical system. Omissions also change operating points and
loads; for example, without the keyboard, R207 pulls VCO CV toward +15 V.

The six suspects were then run alone and with their native neighbours,
without added jack cables or input sources. Isolation keeps all block
parts, retained connections and rail-connected wiring. Disconnected
jack-normal resistor islands must be omitted from these fixtures. The
first fixtures left those islands, yielding singular-matrix warnings;
their logs are retained in `neighbours-2us/` and are not clean isolation
results. The corrected fixtures and measurements are in `isolations-2us/`.
A VCO alone consequently has the native R207 pull-up instead of the
keyboard's -3.09021 V held CV; its pass does not reproduce the full-voice
operating point. The sample-and-hold has no signal neighbour in this voice.

Here `one` and `two` mean VCO 1 and VCO 2, and `pitch` is their shared
pitch amplifier. The direct-neighbour sets preserve native jack normals.

| Kept blocks | Process CPU s | ngspice analysis CPU s | Accepted timepoints | Minimum accepted step, ps |
| --- | ---: | ---: | ---: | ---: |
| keyboard | 0.010 | 0.00121582 | 16 | 200 |
| keyboard,one,two,eg1,eg2 | 0.080 | 0.0711484 | 46 | 3.125 |
| mixer | 0.008 | 0.00033705 | 16 | 200 |
| one,two,mixer,hp | 0.030 | 0.0222505 | 16 | 200 |
| noise | 0.011 | 0.00139679 | 75 | 200 |
| noise,one | 0.014 | 0.00552909 | 75 | 200 |
| sample | 0.009 | 0.00141179 | 16 | 200 |
| keyboard,pitch,one,two,noise,mixer | 61.361 | 61.2593 | 40639 | 0.195312 |
| one | 0.010 | 0.00255435 | 16 | 200 |
| two | 0.009 | 0.00129248 | 16 | 200 |

Every corrected isolation reached 2 us. The VCO neighbour group (keyboard,
pitch, both VCOs, noise and mixer) took 61.361 process CPU s and
61.2593 analysis CPU s, with 40639 accepted and 13545 rejected timepoints.
Its median accepted step was 50 ps. Its smallest step was 0.1953125 ps
at 136.9828125 ns, when `xone.saw` and `xone.buffer` rose together by
0.620202 uV, about +3.175e6 V/s; VCO 1's rectifier nodes and mixer input
followed. This reproduces expensive progress in the VCO signal group,
before any kick, without the filters or sample-and-hold.
In that group, the VCO ramps vary by only 111.878 nV and 96.1297 nV over
2 us, and the reset collectors by 23.2184 nV and 20.4152 nV. The keyboard
storage node varies by 0.9286 pV. Thus its expensive trace shows neither a
VCO reset event nor a keyboard storage jump in that interval.
It does not establish which pair is necessary: keyboard with both VCOs
and envelopes finished in 0.080 CPU s, and the VCOs with mixer and HP
finished in 0.030 CPU s. Boundary operating points differ between groups.
The slow group's load was `1.85, 2.21, 2.94` before and `2.26, 2.26, 2.91`
after. Its simulator wall time was 61.574 s; shared-runner time was
62.412814 s. Wall times in other settings can include waiting for a slot.

The owner's reviewers identified the VCO cascode JFET gates Q5 and Q8 as
belonging at ground; this transcription's `Jcascode` uses `sum` instead.
Both VCO omissions clear the short failure, and VCO 1's buffer/saw nodes
lead the slow native group. The gate wiring is therefore a candidate for
the lead's transcription review, not a demonstrated cause or a change
made here. No circuit, model or solver remedy was applied.

Commit `e396598` records the prefixes and sixteen omissions; `94f4e96`
corrects isolation fixtures without changing block definitions; `f21e81f`
records their costs and plots. `bounded-results.json` consolidates the
measurements; per-run settings retain exact decks, hashes, machine, loads,
statistics and CPU accounting. `step-analysis.json` records the ten smallest
intervals and their voltage slopes. The slow group's raw plot is losslessly
compressed as `plot0.raw.gz`; `inspect-steps.py` reads it directly.

Formatting, workspace Clippy with warnings denied, five named validation
tests and the bounded example's definition/rail preservation test pass in
debug. `bounded-checks.json` records the commands. The full ngspice suite
was not rerun: its 5 ms voice test is outside the latest bounded scope.
The 1 ms, 5 ms, 50 ms and 1.0 s voice runs were withheld. The requested
bounded diagnosis ends here; a unique causal block or pair remains unproven.
