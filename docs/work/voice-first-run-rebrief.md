# Re-brief: voice-first-run, 2026-10-06 22:57

Given to the worker by `codex exec resume`, after it stopped under the stop rule and its process
was then ended by a restart of the lead's session (not by anything it did).

Your stop was right. The whole voice fails at 21 ns ("timestep too small" at the sample-and-hold's
JFET `j.xsample.jf1`), every block alone passes, and the four pairings pass. Here is one narrower
step.

1. **First, the report.** Write `docs/work/voice-first-run-report.md` with what you have, and
   commit everything that is uncommitted (the coupling test, the isolation folders).
2. **The pairing not yet run:** the sample-and-hold with the blocks its normals join it to in the
   voice (its clock from the modulation generator's pulse, its input from the noise): the
   sample-and-hold, the modulation generator and the noise, from ideal rails, 5 ms. If it fails
   as the voice does, the cause is in that coupling.
3. **The operating point of that deck:** list every op-amp or comparator output that sits between
   its rails where it should be switched, and every node given an `.ic` within 10 mV of a
   comparator's threshold. The modulation generator starts from `.ic v(xmg.triangle_drive)=.001`:
   1 mV may sit on its comparator's threshold, so that at the operating point its pulse is half
   way and at t = 0 it slews volts in nanoseconds into the sample-and-hold's clock comparator and
   JFET gate. Check the VCOs' `.ic` of 14 V on their ramps the same way.
4. **The one remedy allowed:** give each oscillator a starting `.ic` that puts its comparator
   firmly on one side of its threshold, as the TR-808 did for its metal bank
   (`~/Code/808-circuit/docs/decisions.md` D13), and record each value and why in your report.
   Not allowed: changing tolerances, the time step, gmin, any part value or any model parameter.
   If the remedy works in the three-block deck, run the whole voice for 1.0 s as your brief says
   and finish its "Done when".
5. If it does not, or the operating point shows something else, stop and report. That is enough
   for today.

Also record in the report that `raw` is an ideal +18 V source (the archive's name for the
drawing's +18 V rail), as an assumption for the lead to carry into `assumptions.md`.
