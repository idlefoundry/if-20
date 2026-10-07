The convergence study stopped at its first whole-voice gate, under the brief's scope rule.
Commit 71e61d5 joins the four typed KLM-128 sections, with seeded noise over the run's duration.
The modulation VCA loads EG1's J15 distribution branch directly; there is no normal contact.
The voice's default patch, trims, device models, Gear order 2 and 2 us step remain unchanged.

The 5 ms voice test fails at 21.914 us. A retained note-prefix run reproduces it on omarchy.
That run used 1.65539 CPU s, accepted 477 points, and had a 120 CPU s limit through the kit.
Its exact deck, log, machine, settings and partial coverage are in docs/work/convergence-start/.
All three power-domain errors name the modulation VCA's optical conductance source.
Its 0.7-power light law can round its smoothed positive input to zero for negative Newton iterates.
The resulting derivative requires zero to the power -0.3, matching the reported error.
Dynamic gmin stepping recovers the operating point; the transient later names keyboard JFET J23.
The relationship between those failures is not isolated. No model repair was attempted.

The full note, three-case ladder, measurements, reference choice, half-step proof and preview are unstarted.
There is no new pitch, envelope-time or complete-note cost comparison, and no convergence-approved constant.
docs/circuit/convergence.md states the failed gate, retained cost, outstanding targets and missing proof.
Formatting and workspace Clippy pass. Required debug workspace tests finish with 77 passing and one failing.
The failing test is typed_voice_joins_and_runs_five_ms; the full test log is retained with the evidence.
The isolated auxiliary and photocoupler tests pass, so their coverage does not establish joined-voice convergence.

The lead should review the optical model's value and derivative at negative and zero Newton iterates.
After that repair, rerun the unchanged whole-voice gate before beginning the convergence ladder.
No protected document, section part, device model, other branch, remote, or machine setting changed.
No tolerance was tightened, no download was made, and no audio was accepted from the partial run.
