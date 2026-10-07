# Re-brief 2: voice-first-run, 2026-10-06

Your finding is the cause: an `.ic` on a node an op-amp macro drives forces only the external node,
so the macro's internal state disagrees with it and the node jumps when the constraint releases
(the triangle from +4 V to -13.4 V in 20 ns). Every `.ic` in the voice is of that kind or near it.
Since the sample-and-hold's jacks are unnormalled, it touches the rest of the voice only through
the ideal rails: the 21 ns failure was the whole circuit's time step collapsing at the modulation
generator's release, and the JFET was only the element ngspice named. Your stop was right again.

1. **No `.ic` anywhere in the voice.** Let ngspice compute the operating point of the whole
   circuit as it is. An oscillator may sit at its unstable equilibrium there; that is a valid
   operating point.
2. **Start each oscillator with a kick after t = 0:** a current pulse from an ideal source into
   its timing capacitor's node (the modulation generator's integrator input, each VCO's ramp
   capacitor), small and brief (for example 10 uA for 10 us starting at 10 us, with 1 us
   edges), enough to push it off its equilibrium. Write each kick as a named source in the
   netlist and as an assumption in your report (the instrument is started by its own noise and
   power-on; this stands in for both). Keep the key press at 20 ms, after the oscillators have
   started; if 20 ms is too short for any of them to reach its steady swing, say so and move the
   key press later rather than strengthening a kick.
3. **Measure before the long run.** Run the voice's short convergence test (5 ms) and a 50 ms
   run of the voice, and record each one's CPU time and ngspice's step counts (`rusage` or the
   log's statistics). A 5 ms test that takes minutes means the time step is collapsing
   somewhere: find where from the step sizes in the plot's time vector before going on.
4. **Then the whole voice for 1.0 s,** with the brief's solver options, through
   `plugin-kit-spice`. Let it finish however long it takes; check `uptime` and keep going.
5. **Finish your brief's "Done when"**: `docs/circuit/timing.md` with the measured cost (CPU
   seconds per second of audio, the machine, the load before and after), the WAVs, the pitch,
   and the report updated (40 lines at most).
6. If the voice fails, give the time, the message and the element, and stop. No other remedies.
